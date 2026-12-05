//! Docker and Podman share a CLI, so both are driven through the same commands.
use crate::cmd::{ApiResult, check_name, run};
use crate::store::Store;
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;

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

// ---------- Crash emails ----------

/// What the Docker events seen so far say about this one: the container that died with nobody stopping it.
fn died_alone(stopping: &mut HashSet<String>, ev: &Value) -> Option<(String, String, String)> {
    let (id, a) = (ev["Actor"]["ID"].as_str()?, &ev["Actor"]["Attributes"]);
    match ev["Action"].as_str()? {
        // docker stop, restart, kill and rm -f signal the container first; HUP, USR1, USR2 and WINCH do not stop it
        "kill" if !matches!(a["signal"].as_str(), Some("1" | "10" | "12" | "28")) => { stopping.insert(id.into()); None }
        "start" => { stopping.remove(id); None }
        "die" if !stopping.remove(id) => Some((id.into(), a["name"].as_str()?.into(), a["exitCode"].as_str().unwrap_or("?").into())),
        _ => None,
    }
}

/// One email per container per hour, so a crash loop does not flood the mailbox. Returns how many were held back.
fn crash_mail_due(sent: &mut HashMap<String, (Instant, u32)>, name: &str, now: Instant) -> Option<u32> {
    let held = match sent.get_mut(name) {
        Some((at, n)) if now.duration_since(*at) < Duration::from_secs(3600) => { *n += 1; return None; }
        Some((_, n)) => *n,
        None => 0,
    };
    sent.insert(name.into(), (now, 0));
    Some(held)
}

type Sent = Arc<Mutex<HashMap<String, (Instant, u32)>>>;

async fn report_death(store: Store, sent: Sent, id: String, name: String, code: String) {
    // time for the restart policy to act, and for a throwaway `run --rm` container to disappear
    tokio::time::sleep(Duration::from_secs(10)).await;
    let format = "{{.State.Status}}\t{{index .Config.Labels \"techomato.deploy\"}}\t{{index .Config.Labels \"techomato.app\"}}\t{{index .Config.Labels \"com.docker.compose.project\"}}\t{{.RestartCount}}\t{{.Config.Image}}";
    let Ok(found) = run("docker", &["inspect", "-f", format, &id]).await else { return };
    let mut f = found.trim_end_matches(['\r', '\n']).split('\t').map(String::from);
    let mut next = || f.next().unwrap_or_default();
    let (state, deploy, app, project, restarts, image) = (next(), next(), next(), next(), next(), next());
    // a deploy that is still being checked, or has failed, sends its own result
    if store.lock().await.apps.values().flat_map(|a| &a.deploys).any(|d| d.id == deploy && d.status != "live") { return; }
    let back = matches!(state.as_str(), "running" | "restarting");
    // exit 0 and staying down is a job that finished
    if code == "0" && !back { return; }
    let Some(held) = crash_mail_due(&mut *sent.lock().await, &name, Instant::now()) else { return };
    let what = if code == "0" { "restarted by itself" } else { "crashed" };
    let now = match state.as_str() { "running" => "running again", "restarting" => "being restarted by Docker", _ => "stopped" };
    let fields = [
        ("App name", if app.is_empty() { project } else { app }), ("Container name", name.clone()), ("Image", image),
        ("Exit code", format!("{code}{}", if code == "137" { " (killed, often out of memory)" } else { "" })),
        ("Current state", now.to_string()), ("Restarts so far", restarts),
        ("Repeats", if held > 0 { format!("went down {held} more times since the last email") } else { String::new() }),
    ];
    let blocks = crate::report::section("Summary", &format!("Container {name} {what}. At most one email an hour is sent per container.")) + &crate::report::container(&name).await;
    let (subject, body) = crate::report::mail(&store, "FAILED", &format!("Container {name} {what}"), &fields, &blocks).await;
    crate::ops::tell(&store, "", subject, body).await;
}

/// Emails when a container goes down or restarts without being told to (with "Email me about everything" on).
// shortcut: Docker only, and what happens while Core is not running is missed; compare restart counts at start if that matters
pub async fn watch_crashes(store: Store) {
    let sent = Sent::default();
    loop {
        let child = crate::cmd::command("docker", &["events", "--filter", "type=container", "--filter", "event=kill", "--filter", "event=die", "--filter", "event=start", "--format", "{{json .}}"])
            .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).kill_on_drop(true).spawn();
        if let Ok(mut child) = child && let Some(out) = child.stdout.take() {
            let (mut lines, mut stopping) = (BufReader::new(out).lines(), HashSet::new());
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(ev) = serde_json::from_str::<Value>(&line) else { continue };
                if let Some((id, name, code)) = died_alone(&mut stopping, &ev) && crate::ops::tells_everything(&store).await {
                    tokio::spawn(report_death(store.clone(), sent.clone(), id, name, code));
                }
            }
        }
        // Docker is not installed, or it restarted
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn crash_emails() {
        use super::*;
        let ev = |action: &str, signal: &str| json!({ "Action": action, "Actor": { "ID": "a1", "Attributes": { "name": "web", "exitCode": "1", "signal": signal } } });
        let mut stopping = HashSet::new();
        assert_eq!(died_alone(&mut stopping, &ev("die", "")), Some(("a1".into(), "web".into(), "1".into())));
        // stopped on purpose
        assert!(died_alone(&mut stopping, &ev("kill", "15")).is_none());
        assert!(died_alone(&mut stopping, &ev("die", "")).is_none());
        // a reload signal is not a stop, and the mark of a signal survived is cleared by the next start
        died_alone(&mut stopping, &ev("kill", "1"));
        assert!(died_alone(&mut stopping, &ev("die", "")).is_some());
        died_alone(&mut stopping, &ev("kill", "3"));
        died_alone(&mut stopping, &ev("start", ""));
        assert!(died_alone(&mut stopping, &ev("die", "")).is_some());

        let (mut sent, t) = (HashMap::new(), Instant::now());
        assert_eq!(crash_mail_due(&mut sent, "web", t), Some(0));
        assert_eq!(crash_mail_due(&mut sent, "web", t + Duration::from_secs(60)), None);
        assert_eq!(crash_mail_due(&mut sent, "db", t + Duration::from_secs(60)), Some(0));
        assert_eq!(crash_mail_due(&mut sent, "web", t + Duration::from_secs(3601)), Some(1));
    }

    #[test]
    fn port_family() {
        assert_eq!(super::port_arg("ipv4", "8080:80"), "0.0.0.0:8080:80");
        assert_eq!(super::port_arg("ipv6", "80"), "[::]::80");
        assert_eq!(super::port_arg("ipv6", "127.0.0.1:8080:80"), "127.0.0.1:8080:80");
        assert_eq!(super::port_arg("", "8080:80/udp"), "8080:80/udp");
    }
}
