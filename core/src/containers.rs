//! Docker and Podman share a CLI, so both are driven through the same commands.
use crate::cmd::{ApiResult, check_name, run};
use crate::store::Store;
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct EngineQ {
    engine: Option<String>,
    tail: Option<u32>,
}

fn engine(q: &EngineQ) -> ApiResult<&'static str> {
    match q.engine.as_deref().unwrap_or("docker") {
        "docker" => Ok("docker"),
        "podman" => Ok("podman"),
        e => Err((StatusCode::BAD_REQUEST, format!("unknown engine: {e}"))),
    }
}

/// `--format '{{json .}}'` prints one JSON object per line.
fn json_lines(s: &str) -> Vec<Value> {
    s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub async fn engines() -> Json<Value> {
    let docker = run("docker", &["version", "--format", "{{.Server.Version}}"]).await.ok();
    let podman = run("podman", &["version", "--format", "{{.Version}}"]).await.ok();
    Json(json!({
        "docker": docker.map(|v| v.trim().to_string()),
        "podman": podman.map(|v| v.trim().to_string()),
    }))
}

pub async fn list(Query(q): Query<EngineQ>, axum::Extension(who): axum::Extension<crate::auth::Identity>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    let out = run(e, &["ps", "-a", "--no-trunc", "--format", "{{json .}}"]).await?;
    let stats = run(e, &["stats", "--no-stream", "--format", "{{json .}}"]).await.unwrap_or_default();
    let mut containers = json_lines(&out);
    // command lines can carry passwords (redis --requirepass)
    if who.role == "viewer" { for c in &mut containers { if let Some(o) = c.as_object_mut() { o.remove("Command"); } } }
    Ok(Json(json!({ "containers": containers, "stats": json_lines(&stats) })))
}

pub async fn action(Path((id, act)): Path<(String, String)>, Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    check_name(&id)?;
    let args: &[&str] = match act.as_str() {
        "start" | "stop" | "restart" | "pause" | "unpause" | "kill" => &[act.as_str(), id.as_str()],
        "remove" => &["rm", "-f", id.as_str()],
        _ => return Err((StatusCode::BAD_REQUEST, format!("unknown action: {act}"))),
    };
    run(e, args).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn logs(Path(id): Path<String>, Query(q): Query<EngineQ>) -> ApiResult<String> {
    let e = engine(&q)?;
    check_name(&id)?;
    let tail = q.tail.unwrap_or(500).to_string();
    // container output goes to both streams; merge them
    let out = tokio::process::Command::new(e)
        .args(["logs", "--timestamps", "--tail", &tail, &id])
        .output()
        .await
        .map_err(|err| (StatusCode::SERVICE_UNAVAILABLE, err.to_string()))?;
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(s)
}

pub async fn inspect(Path(id): Path<String>, Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    check_name(&id)?;
    let out = run(e, &["inspect", &id]).await?;
    Ok(Json(serde_json::from_str(&out).unwrap_or(Value::Null)))
}

pub async fn images(Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    Ok(Json(json!(json_lines(&run(e, &["images", "--format", "{{json .}}"]).await?))))
}

pub async fn pull(Query(q): Query<EngineQ>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    let image = b["image"].as_str().unwrap_or_default();
    check_name(image)?;
    run(e, &["pull", image]).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn remove_image(Path(id): Path<String>, Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    check_name(&id)?;
    run(e, &["rmi", &id]).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct RunReq {
    image: String,
    /// "ipv4", "ipv6", or "both" / "": applied to port mappings that name no address
    #[serde(default)]
    reach: String,
    name: Option<String>,
    #[serde(default)]
    ports: Vec<String>,
    #[serde(default)]
    env: Vec<String>,
    #[serde(default)]
    volumes: Vec<String>,
    restart: Option<String>,
    cpus: Option<String>,
    memory: Option<String>,
}

/// `8080:80` or `80` limited to the chosen family. A mapping that already names an address is left as written.
fn port_arg(reach: &str, spec: &str) -> String {
    if spec.contains(['.', '[']) || spec.matches(':').count() > 1 || ["", "both"].contains(&reach) { return spec.to_string(); }
    // a lone container port keeps its random host port: the empty field between the colons
    crate::ipv6::publish(reach, &if spec.contains(':') { spec.to_string() } else { format!(":{spec}") })
}

/// Values like `8080:80`, `/data:/data`, `2g` — checked so they can never become flags.
fn check_arg(s: &str) -> ApiResult<()> {
    if s.is_empty() || s.starts_with('-') || s.contains('\n') {
        Err((StatusCode::BAD_REQUEST, format!("invalid value: {s}")))
    } else {
        Ok(())
    }
}

pub async fn create(Query(q): Query<EngineQ>, axum::Extension(id): axum::Extension<crate::auth::Identity>, Json(r): Json<RunReq>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    // a host folder mount (/:/host) is root on the server; operators get named volumes only
    if id.role != "admin" && r.volumes.iter().any(|v| v.starts_with('/') || v.starts_with('.') || v.starts_with('~')) {
        return Err((StatusCode::FORBIDDEN, "Only administrators can mount host folders; use a named volume".into()));
    }
    check_name(&r.image)?;
    if !crate::ipv6::valid_reach(&r.reach) { return Err((StatusCode::BAD_REQUEST, "Choose IPv4, IPv6 or both".into())); }
    let mut args: Vec<String> = vec!["run".into(), "-d".into()];
    if let Some(n) = r.name.as_deref().filter(|n| !n.is_empty()) {
        check_name(n)?;
        args.extend(["--name".into(), n.into()]);
    }
    for (flag, vals) in [("-p", &r.ports), ("-e", &r.env), ("-v", &r.volumes)] {
        for v in vals.iter().filter(|v| !v.is_empty()) {
            check_arg(v)?;
            args.extend([flag.into(), if flag == "-p" { port_arg(&r.reach, v) } else { v.clone() }]);
        }
    }
    for (flag, val) in [("--restart", &r.restart), ("--cpus", &r.cpus), ("--memory", &r.memory)] {
        if let Some(v) = val.as_deref().filter(|v| !v.is_empty()) {
            check_arg(v)?;
            args.extend([flag.into(), v.into()]);
        }
    }
    args.push(r.image);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let id = run(e, &refs).await?;
    Ok(Json(json!({ "id": id.trim() })))
}

pub async fn volumes(Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    Ok(Json(json!(json_lines(&run(e, &["volume", "ls", "--format", "{{json .}}"]).await?))))
}

pub async fn networks(Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    Ok(Json(json!(json_lines(&run(e, &["network", "ls", "--format", "{{json .}}"]).await?))))
}

// ---------- Compose projects ----------

pub(crate) fn compose_dir(name: &str) -> std::path::PathBuf { crate::store::data_dir().join("compose").join(name) }

fn compose_args<'a>(name: &'a str, file: &'a str) -> Vec<&'a str> { vec!["compose", "-p", name, "-f", file] }

fn ise(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

pub async fn compose_list() -> ApiResult<Json<Value>> {
    let out = run("docker", &["compose", "ls", "--all", "--format", "json"]).await?;
    let running: Value = serde_json::from_str(&out).unwrap_or(json!([]));
    let managed: Vec<String> = std::fs::read_dir(crate::store::data_dir().join("compose"))
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    Ok(Json(json!({ "projects": running, "managed": managed })))
}

pub async fn compose_get(Path(name): Path<String>) -> ApiResult<String> {
    check_name(&name)?;
    std::fs::read_to_string(compose_dir(&name).join("compose.yaml")).map_err(|_| (StatusCode::NOT_FOUND, "no such project".into()))
}

/// Saves the compose file (and optional .env) and brings the project up.
pub async fn compose_save(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let name = b["name"].as_str().unwrap_or_default();
    if !crate::apps::valid_app_name(name) { return Err((StatusCode::BAD_REQUEST, "Name: lowercase letters, digits and dashes".into())); }
    let dir = compose_dir(name);
    std::fs::create_dir_all(&dir).map_err(ise)?;
    let file = dir.join("compose.yaml");
    std::fs::write(&file, b["content"].as_str().unwrap_or_default()).map_err(ise)?;
    if let Some(env) = b["env"].as_str() { crate::store::write_private(&dir.join(".env"), env.as_bytes()).map_err(ise)?; }
    let f = file.to_string_lossy().into_owned();
    let mut args = compose_args(name, &f);
    args.extend(["up", "-d", "--remove-orphans"]);
    run("docker", &args).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn compose_action(Path((name, act)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    let dir = compose_dir(&name);
    let f = dir.join("compose.yaml").to_string_lossy().into_owned();
    let mut args = compose_args(&name, &f);
    match act.as_str() {
        "up" => args.extend(["up", "-d", "--remove-orphans"]),
        "down" | "delete" => args.push("down"),
        "restart" | "stop" | "start" => args.push(act.as_str()),
        "update" => {
            let mut pull = args.clone();
            pull.push("pull");
            run("docker", &pull).await?;
            args.extend(["up", "-d", "--remove-orphans"]);
        }
        _ => return Err((StatusCode::BAD_REQUEST, format!("unknown action: {act}"))),
    }
    run("docker", &args).await?;
    if act == "delete" {
        crate::catalog::removed(&name).await?;
        let _ = std::fs::remove_dir_all(&dir);
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn compose_logs(Path(name): Path<String>) -> ApiResult<String> {
    check_name(&name)?;
    let f = compose_dir(&name).join("compose.yaml").to_string_lossy().into_owned();
    let mut args = compose_args(&name, &f);
    args.extend(["logs", "--no-color", "--timestamps", "--tail", "300"]);
    run("docker", &args).await
}

// ---------- Private registries ----------

pub async fn registries(State(s): State<Store>) -> Json<Value> {
    Json(json!(s.lock().await.registries))
}

/// docker login with the password on stdin so it never appears in the process list.
pub async fn registry_login(State(s): State<Store>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let (server, user, pass) = (b["server"].as_str().unwrap_or_default(), b["username"].as_str().unwrap_or_default(), b["password"].as_str().unwrap_or_default());
    check_name(server)?;
    check_name(user)?;
    use tokio::io::AsyncWriteExt;
    let mut child = tokio::process::Command::new("docker").args(["login", server, "-u", user, "--password-stdin"])
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .spawn().map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
    if let Some(mut i) = child.stdin.take() { let _ = i.write_all(pass.as_bytes()).await; }
    let out = child.wait_with_output().await.map_err(ise)?;
    if !out.status.success() { return Err((StatusCode::BAD_REQUEST, String::from_utf8_lossy(&out.stderr).into_owned())); }
    let server = server.to_string();
    s.update(|d| if !d.registries.contains(&server) { d.registries.push(server) }).await.map_err(ise)?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn registry_logout(State(s): State<Store>, Path(server): Path<String>) -> ApiResult<Json<Value>> {
    check_name(&server)?;
    let _ = run("docker", &["logout", &server]).await;
    s.update(|d| d.registries.retain(|r| r != &server)).await.map_err(ise)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Image updates ----------

/// Pulls the image of every running container and reports which ones run an older image.
pub async fn check_updates() -> ApiResult<Json<Value>> {
    let out = run("docker", &["ps", "--format", "{{.Names}}\t{{.Image}}"]).await?;
    let mut res = vec![];
    for line in out.lines() {
        let Some((name, image)) = line.split_once('\t') else { continue };
        // app replicas are rebuilt by deploys, not pulled
        if image.starts_with("tc-app-") || image.starts_with("sha256:") { continue; }
        let _ = run("docker", &["pull", "-q", image]).await;
        let running = run("docker", &["inspect", "-f", "{{.Image}}", name]).await.unwrap_or_default();
        let latest = run("docker", &["image", "inspect", "-f", "{{.Id}}", image]).await.unwrap_or_default();
        res.push(json!({ "container": name, "image": image, "update": !latest.trim().is_empty() && running.trim() != latest.trim() }));
    }
    Ok(Json(json!(res)))
}

/// Recreates a container on its newest image with the same settings: compose projects are re-upped,
/// anything else goes through a one-shot Watchtower run, which copies the container's full config.
pub async fn update_container(Path(id): Path<String>) -> ApiResult<Json<Value>> {
    check_name(&id)?;
    let project = run("docker", &["inspect", "-f", "{{index .Config.Labels \"com.docker.compose.project\"}}", &id]).await.unwrap_or_default();
    let project = project.trim().to_string();
    if !project.is_empty() && compose_dir(&project).exists() {
        return compose_action(Path((project, "update".into()))).await;
    }
    // shortcut: Watchtower is archived and speaks an old API unless told otherwise (Docker 29 needs 1.44); replace it when this stops working
    run("docker", &["run", "--rm", "-v", "/var/run/docker.sock:/var/run/docker.sock", "-e", "DOCKER_API_VERSION=1.44", "containrrr/watchtower", "--run-once", "--cleanup", &id]).await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Container backups ----------

fn backup_dir() -> std::path::PathBuf { crate::store::data_dir().join("container-backups") }

/// Snapshot of a container: its filesystem as an image archive plus each named volume as a tarball.
pub async fn backup_container(Path(id): Path<String>) -> ApiResult<Json<Value>> {
    check_name(&id)?;
    let name = run("docker", &["inspect", "-f", "{{.Name}}", &id]).await?.trim().trim_start_matches('/').to_string();
    let ts = crate::store::now();
    let dir = backup_dir().join(format!("{name}-{ts}"));
    crate::store::private_dir(&dir).map_err(ise)?;
    let d = dir.to_string_lossy().into_owned();
    let tag = format!("tc-backup/{name}:{ts}");
    let result: ApiResult<()> = async {
        run("docker", &["commit", "--pause=false", &id, &tag]).await?;
        run("docker", &["save", "-o", &format!("{d}/image.tar"), &tag]).await?;
        std::fs::write(dir.join("inspect.json"), run("docker", &["inspect", &id]).await?).map_err(ise)?;
        let vols = run("docker", &["inspect", "-f", "{{range .Mounts}}{{if eq .Type \"volume\"}}{{.Name}} {{end}}{{end}}", &id]).await?;
        for v in vols.split_whitespace() {
            run("docker", &["run", "--rm", "-v", &format!("{v}:/v:ro"), "-v", &format!("{d}:/b"), "alpine", "tar", "czf", &format!("/b/volume-{v}.tgz"), "-C", "/v", "."]).await?;
        }
        Ok(())
    }.await;
    let _ = run("docker", &["rmi", &tag]).await;
    // half a backup must not be offered for restoring
    if result.is_err() { let _ = std::fs::remove_dir_all(&dir); }
    result?;
    Ok(Json(json!({ "ok": true, "path": d })))
}

pub async fn container_backups() -> Json<Value> {
    let mut out = vec![];
    for e in std::fs::read_dir(backup_dir()).map(|r| r.filter_map(|e| e.ok()).collect::<Vec<_>>()).unwrap_or_default() {
        let files: Vec<_> = std::fs::read_dir(e.path()).map(|r| r.filter_map(|f| f.ok()).collect()).unwrap_or_default();
        let size: u64 = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
        let names: Vec<String> = files.iter().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        out.push(json!({ "name": e.file_name().to_string_lossy(), "size": size, "files": names }));
    }
    Json(json!(out))
}

/// Loads the backed-up image and restores its volumes; start a container from the image in Containers.
pub async fn restore_container(Path(backup): Path<String>) -> ApiResult<Json<Value>> {
    check_name(&backup)?;
    if backup.contains('/') || backup.contains("..") { return Err((StatusCode::BAD_REQUEST, "invalid backup".into())); }
    let dir = backup_dir().join(&backup);
    let d = dir.to_string_lossy().into_owned();
    let files: Vec<String> = std::fs::read_dir(&dir).map_err(ise)?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let archives: Vec<(&str, &str)> = files.iter().filter_map(|n| Some((n.as_str(), n.strip_prefix("volume-")?.strip_suffix(".tgz")?))).collect();
    // checked for all of them before anything is changed
    for (_, v) in &archives {
        let users = run("docker", &["ps", "--filter", &format!("volume={v}"), "--format", "{{.Names}}"]).await?;
        if !users.trim().is_empty() {
            return Err((StatusCode::CONFLICT, format!("Volume {v} is in use by {}. Stop those containers, then restore.", users.split_whitespace().collect::<Vec<_>>().join(", "))));
        }
    }
    let loaded = run("docker", &["load", "-i", &format!("{d}/image.tar")]).await?;
    let image = loaded.lines().find_map(|l| l.strip_prefix("Loaded image: ")).unwrap_or_default().trim().to_string();
    let mut volumes = vec![];
    for (n, v) in archives {
        run("docker", &["volume", "create", v]).await?;
        run("docker", &["run", "--rm", "-v", &format!("{v}:/v"), "-v", &format!("{d}:/b:ro"), "alpine", "tar", "xzf", &format!("/b/{n}"), "-C", "/v"]).await?;
        volumes.push(v.to_string());
    }
    Ok(Json(json!({ "image": image, "volumes": volumes })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn port_family() {
        assert_eq!(super::port_arg("ipv4", "8080:80"), "0.0.0.0:8080:80");
        assert_eq!(super::port_arg("ipv6", "80"), "[::]::80");
        assert_eq!(super::port_arg("ipv6", "127.0.0.1:8080:80"), "127.0.0.1:8080:80");
        assert_eq!(super::port_arg("", "8080:80/udp"), "8080:80/udp");
    }
}
