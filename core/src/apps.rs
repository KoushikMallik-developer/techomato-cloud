//! Render-style app hosting: Git/image source → build → N replicas behind Traefik with automatic HTTPS.
use crate::cmd::{ApiResult, run};
use crate::store::{Store, data_dir, now};
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tokio::io::AsyncWriteExt;

pub const NET: &str = "techomato";
const PROXY: &str = "techomato-traefik";
const BUILDER: &str = "paketobuildpacks/builder-jammy-full";
const KEEP_DEPLOYS: usize = 20;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct App {
    pub name: String,
    pub environment: String,
    /// "git" or "image"
    pub source: String,
    pub repo: String,
    pub branch: String,
    /// Build from a sub-folder of the repo (monorepos).
    pub root_dir: String,
    pub image: String,
    pub port: u16,
    pub domains: Vec<String>,
    pub https: bool,
    pub env: BTreeMap<String, String>,
    pub replicas: u32,
    pub cpus: String,
    pub memory: String,
    pub health_path: String,
    pub auto_deploy: bool,
    pub stopped: bool,
    pub deploys: Vec<Deploy>,
    pub created: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Deploy {
    pub id: String,
    pub ts: u64,
    pub commit: Option<String>,
    pub image: String,
    /// building | live | failed | superseded
    pub status: String,
    pub reason: String,
}

/// App names become container names, Traefik router names and hostnames: keep them DNS-safe.
pub fn valid_app_name(s: &str) -> bool {
    (1..=40).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !s.starts_with('-') && !s.ends_with('-')
}

fn valid_domain(s: &str) -> bool {
    s.len() <= 253 && s.contains('.') && s.split('.').all(|l| !l.is_empty() && l.len() <= 63
        && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !l.starts_with('-'))
}

fn bad(msg: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, msg.into())
}

fn validate(a: &App) -> ApiResult<()> {
    if !valid_app_name(&a.name) { return Err(bad("Name: lowercase letters, digits and dashes, up to 40 characters")); }
    match a.source.as_str() {
        "git" => {
            if a.repo.is_empty() || a.repo.starts_with('-') { return Err(bad("Repository URL is required")); }
            if a.branch.starts_with('-') || a.branch.contains("..") { return Err(bad("Invalid branch")); }
            if a.root_dir.contains("..") || a.root_dir.starts_with('/') { return Err(bad("Root directory must be inside the repo")); }
        }
        "image" => if !crate::cmd::valid_name(&a.image) { return Err(bad("Invalid image")) },
        _ => return Err(bad("Source must be git or image")),
    }
    if let Some(d) = a.domains.iter().find(|d| !valid_domain(d)) { return Err(bad(format!("Invalid domain: {d}"))); }
    if a.replicas > 20 { return Err(bad("At most 20 replicas")); }
    for v in [&a.cpus, &a.memory, &a.health_path] {
        if v.starts_with('-') || v.contains(char::is_whitespace) { return Err(bad(format!("Invalid value: {v}"))); }
    }
    if a.env.keys().any(|k| k.is_empty() || k.contains('=') || k.contains(char::is_whitespace)) {
        return Err(bad("Invalid environment variable name"));
    }
    Ok(())
}

fn container(app: &str, deploy: &str, i: u32) -> String {
    format!("tc-app-{app}-{deploy}-{i}")
}

/// Ensures the shared network and the Traefik reverse proxy exist.
pub async fn ensure_proxy(acme_email: &str, recreate: bool) -> ApiResult<()> {
    let _ = run("docker", &["network", "create", NET]).await; // already exists is fine
    let running = run("docker", &["inspect", "-f", "{{.State.Running}}", PROXY]).await.map(|s| s.trim() == "true").unwrap_or(false);
    if running && !recreate { return Ok(()); }
    let _ = run("docker", &["rm", "-f", PROXY]).await;
    let email = format!("--certificatesresolvers.le.acme.email={acme_email}");
    let mut args = vec![
        "run", "-d", "--name", PROXY, "--restart", "unless-stopped", "--network", NET,
        "-p", "80:80", "-p", "443:443",
        "-v", "/var/run/docker.sock:/var/run/docker.sock:ro", "-v", "techomato-acme:/acme",
        "--label", "traefik.enable=true",
        "--label", "traefik.http.middlewares.tc-https.redirectscheme.scheme=https",
        "--label", "traefik.http.middlewares.tc-https.redirectscheme.permanent=true",
        "traefik:v3",
        "--providers.docker=true", "--providers.docker.exposedbydefault=false", "--providers.docker.network=techomato",
        "--entrypoints.web.address=:80", "--entrypoints.websecure.address=:443",
        "--certificatesresolvers.le.acme.storage=/acme/acme.json",
        "--certificatesresolvers.le.acme.httpchallenge.entrypoint=web",
        "--ping=true", "--metrics.prometheus=true",
    ];
    if !acme_email.is_empty() { args.push(&email); }
    run("docker", &args).await.map(|_| ())
}

/// Traefik labels: HTTP router (redirecting when HTTPS is on), HTTPS router, load-balanced service.
fn labels(a: &App) -> Vec<String> {
    let n = &a.name;
    let hosts: Vec<String> = if a.domains.is_empty() { vec![format!("{n}.localhost")] } else { a.domains.clone() };
    let rule = hosts.iter().map(|h| format!("Host(`{h}`)")).collect::<Vec<_>>().join(" || ");
    let mut l = vec![
        "traefik.enable=true".into(),
        format!("techomato.app={n}"),
        format!("traefik.http.services.{n}.loadbalancer.server.port={}", a.port),
        format!("traefik.http.routers.{n}.rule={rule}"),
        format!("traefik.http.routers.{n}.entrypoints=web"),
        format!("traefik.http.routers.{n}.service={n}"),
    ];
    if a.https && !a.domains.is_empty() {
        l.extend([
            format!("traefik.http.routers.{n}.middlewares=tc-https@docker"),
            format!("traefik.http.routers.{n}-tls.rule={rule}"),
            format!("traefik.http.routers.{n}-tls.entrypoints=websecure"),
            format!("traefik.http.routers.{n}-tls.service={n}"),
            format!("traefik.http.routers.{n}-tls.tls.certresolver=le"),
        ]);
    }
    if !a.health_path.is_empty() {
        l.extend([
            format!("traefik.http.services.{n}.loadbalancer.healthcheck.path={}", a.health_path),
            format!("traefik.http.services.{n}.loadbalancer.healthcheck.interval=10s"),
        ]);
    }
    l
}

struct Log(tokio::fs::File);
impl Log {
    async fn line(&mut self, s: &str) {
        let _ = self.0.write_all(format!("{s}\n").as_bytes()).await;
    }
    /// Runs a command, streaming its output into the deploy log.
    async fn run(&mut self, program: &str, args: &[&str]) -> Result<String, String> {
        let shown: Vec<String> = args.iter().map(|a| redact(a)).collect();
        self.line(&format!("$ {program} {}", shown.join(" "))).await;
        let out = tokio::process::Command::new(program).args(args).output().await.map_err(|e| format!("{program}: {e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let _ = self.0.write_all(&out.stdout).await;
        let _ = self.0.write_all(&out.stderr).await;
        if out.status.success() { Ok(stdout) } else { Err(format!("{program} exited with {}", out.status)) }
    }
}

/// Hides credentials in URLs like https://user:token@github.com/x.git.
fn redact(s: &str) -> String {
    match (s.find("://"), s.rfind('@')) {
        (Some(i), Some(j)) if j > i => format!("{}://***{}", &s[..i], &s[j..]),
        _ => s.to_string(),
    }
}

fn log_path(app: &str, id: &str) -> std::path::PathBuf {
    data_dir().join("deploys").join(app).join(format!("{id}.log"))
}

/// Builds (unless rolling back to an existing image) and swaps the running replicas.
async fn deploy(store: Store, name: String, id: String, rollback_image: Option<String>) {
    let app = match store.lock().await.apps.get(&name).cloned() { Some(a) => a, None => return };
    let path = log_path(&name, &id);
    let _ = tokio::fs::create_dir_all(path.parent().unwrap()).await;
    let Ok(file) = tokio::fs::File::create(&path).await else { return };
    let mut log = Log(file);
    let image = format!("tc-app-{name}:{id}");
    let mut commit = None;

    let result: Result<(), String> = async {
        let acme = store.lock().await.settings.acme_email.clone();
        ensure_proxy(&acme, false).await.map_err(|e| e.1)?;
        if let Some(img) = &rollback_image {
            log.line(&format!("Rolling back to {img}")).await;
            log.run("docker", &["tag", img, &image]).await?;
        } else if app.source == "image" {
            log.run("docker", &["pull", &app.image]).await?;
            log.run("docker", &["tag", &app.image, &image]).await?;
        } else {
            let dir = data_dir().join("builds").join(&name);
            let _ = tokio::fs::remove_dir_all(&dir).await;
            let d = dir.to_string_lossy().into_owned();
            let mut clone = vec!["clone", "--depth", "1"];
            if !app.branch.is_empty() { clone.extend(["--branch", app.branch.as_str()]); }
            clone.extend(["--", app.repo.as_str(), d.as_str()]);
            log.run("git", &clone).await?;
            commit = log.run("git", &["-C", &d, "rev-parse", "--short", "HEAD"]).await.ok().map(|s| s.trim().to_string());
            let src = dir.join(&app.root_dir);
            let s = src.to_string_lossy().into_owned();
            if src.join("Dockerfile").exists() {
                log.line("Dockerfile found — building with Docker").await;
                log.run("docker", &["build", "-t", &image, &s]).await?;
            } else {
                log.line("No Dockerfile — detecting language with Cloud Native Buildpacks").await;
                log.run("pack", &["build", &image, "--path", &s, "--builder", BUILDER, "--trust-builder", "--pull-policy", "if-not-present"]).await?;
            }
        }

        let replicas = app.replicas.max(1);
        let mut env = app.env.clone();
        env.entry("PORT".into()).or_insert(app.port.to_string());
        for i in 1..=replicas {
            let cname = container(&name, &id, i);
            let mut args: Vec<String> = vec![
                "run".into(), "-d".into(), "--name".into(), cname.clone(), "--restart".into(), "unless-stopped".into(),
                "--network".into(), NET.into(), "--network-alias".into(), name.clone(),
                "--label".into(), format!("techomato.deploy={id}"),
            ];
            for l in labels(&app) { args.extend(["--label".into(), l]); }
            for (k, v) in &env { args.extend(["-e".into(), format!("{k}={v}")]); }
            if !app.cpus.is_empty() { args.extend(["--cpus".into(), app.cpus.clone()]); }
            if !app.memory.is_empty() { args.extend(["--memory".into(), app.memory.clone()]); }
            args.push(image.clone());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            log.line(&format!("Starting replica {i}/{replicas}")).await;
            // don't echo args: they contain secrets
            let out = tokio::process::Command::new("docker").args(&refs).output().await.map_err(|e| e.to_string())?;
            if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).into_owned()); }
        }
        // give new replicas a moment, then fail the deploy if any crashed
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        for i in 1..=replicas {
            let state = run("docker", &["inspect", "-f", "{{.State.Running}}", &container(&name, &id, i)]).await.unwrap_or_default();
            if state.trim() != "true" {
                let _ = log.run("docker", &["logs", "--tail", "50", &container(&name, &id, i)]).await;
                return Err(format!("replica {i} exited right after starting — see its output above"));
            }
        }
        log.line("New replicas are up — removing the previous deployment").await;
        remove_containers(&name, Some(&id)).await;
        Ok(())
    }.await;

    match &result {
        Ok(()) => log.line(&format!("✔ Deployed {name} ({id})")).await,
        Err(e) => {
            log.line(&format!("✘ Deploy failed: {e}")).await;
            remove_only_deploy(&name, &id).await;
        }
    }
    let _ = store.update(|d| {
        if let Some(a) = d.apps.get_mut(&name) {
            for dep in a.deploys.iter_mut() {
                if dep.id == id {
                    dep.status = if result.is_ok() { "live" } else { "failed" }.into();
                    dep.commit = commit.clone();
                } else if result.is_ok() && dep.status == "live" {
                    dep.status = "superseded".into();
                }
            }
            if result.is_ok() { a.stopped = false; }
        }
    }).await;
}

/// Removes this app's containers, except those belonging to `keep`.
async fn remove_containers(app: &str, keep: Option<&str>) {
    let ids = run("docker", &["ps", "-a", "--filter", &format!("label=techomato.app={app}"), "--format", "{{.Names}} {{.Label \"techomato.deploy\"}}"]).await.unwrap_or_default();
    for line in ids.lines() {
        let mut p = line.split_whitespace();
        let (Some(cname), dep) = (p.next(), p.next()) else { continue };
        if keep.is_some() && dep == keep { continue; }
        let _ = run("docker", &["rm", "-f", cname]).await;
    }
}

async fn remove_only_deploy(app: &str, id: &str) {
    let names = run("docker", &["ps", "-a", "--filter", &format!("label=techomato.deploy={id}"), "--filter", &format!("label=techomato.app={app}"), "--format", "{{.Names}}"]).await.unwrap_or_default();
    for n in names.lines() { let _ = run("docker", &["rm", "-f", n]).await; }
}

/// Queues a deploy and returns its id immediately; progress is in the deploy log.
pub async fn start_deploy(store: &Store, name: &str, rollback_image: Option<String>, reason: &str) -> ApiResult<String> {
    let id = format!("{}", now());
    let image = format!("tc-app-{name}:{id}");
    store.update(|d| {
        let a = d.apps.get_mut(name).ok_or((StatusCode::NOT_FOUND, "no such app".to_string()))?;
        if a.deploys.iter().any(|x| x.status == "building") {
            return Err((StatusCode::CONFLICT, "a deploy is already running".to_string()));
        }
        a.deploys.push(Deploy { id: id.clone(), ts: now(), commit: None, image, status: "building".into(), reason: reason.into() });
        let excess = a.deploys.len().saturating_sub(KEEP_DEPLOYS);
        a.deploys.drain(..excess);
        Ok(())
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    tokio::spawn(deploy(store.clone(), name.to_string(), id.clone(), rollback_image));
    Ok(id)
}

// ---- HTTP handlers ----

pub async fn list(State(s): State<Store>) -> Json<Value> {
    let d = s.lock().await;
    Json(json!(d.apps.values().map(|a| {
        let mut v = json!(a);
        v["env"] = json!(a.env.keys().collect::<Vec<_>>()); // never send secret values in listings
        v
    }).collect::<Vec<_>>()))
}

pub async fn get(State(s): State<Store>, Path(name): Path<String>, axum::Extension(id): axum::Extension<crate::auth::Identity>) -> ApiResult<Json<App>> {
    let mut a = s.lock().await.apps.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such app".to_string()))?;
    if id.role == "viewer" { a.env.values_mut().for_each(|v| *v = "••••••".into()); }
    Ok(Json(a))
}

/// Create or update. Changing config takes effect on the next deploy.
pub async fn save(State(s): State<Store>, Json(mut a): Json<App>) -> ApiResult<Json<Value>> {
    if a.port == 0 { a.port = 8080; }
    if a.replicas == 0 { a.replicas = 1; }
    if a.environment.is_empty() { a.environment = "production".into(); }
    a.domains.retain(|d| !d.is_empty());
    validate(&a)?;
    let created = s.update(|d| {
        let prev = d.apps.get(&a.name);
        a.deploys = prev.map(|p| p.deploys.clone()).unwrap_or_default();
        a.created = prev.map(|p| p.created).unwrap_or_else(now);
        let new = prev.is_none();
        d.apps.insert(a.name.clone(), a.clone());
        new
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let deploy = if created { Some(start_deploy(&s, &a.name, None, "first deploy").await?) } else { None };
    Ok(Json(json!({ "ok": true, "deploy": deploy })))
}

pub async fn action(State(s): State<Store>, Path((name, act)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    if !valid_app_name(&name) { return Err(bad("invalid app")); }
    let filter = format!("label=techomato.app={name}");
    let containers = || async { run("docker", &["ps", "-aq", "--filter", &filter]).await.unwrap_or_default() };
    match act.as_str() {
        "deploy" => return Ok(Json(json!({ "deploy": start_deploy(&s, &name, None, "manual").await? }))),
        "restart" | "stop" | "start" => {
            let ids = containers().await;
            let mut args = vec![act.as_str()];
            args.extend(ids.split_whitespace());
            if args.len() > 1 { run("docker", &args).await?; }
            let stopped = act == "stop";
            let _ = s.update(|d| if let Some(a) = d.apps.get_mut(&name) { a.stopped = stopped }).await;
        }
        "delete" => {
            remove_containers(&name, None).await;
            let imgs = run("docker", &["images", "-q", &format!("tc-app-{name}")]).await.unwrap_or_default();
            for i in imgs.split_whitespace() { let _ = run("docker", &["rmi", "-f", i]).await; }
            let _ = tokio::fs::remove_dir_all(data_dir().join("builds").join(&name)).await;
            let _ = tokio::fs::remove_dir_all(data_dir().join("deploys").join(&name)).await;
            s.update(|d| d.apps.remove(&name)).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        }
        _ => return Err(bad(format!("unknown action: {act}"))),
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn rollback(State(s): State<Store>, Path((name, id)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let image = s.lock().await.apps.get(&name)
        .and_then(|a| a.deploys.iter().find(|d| d.id == id && d.status != "failed").map(|d| d.image.clone()))
        .ok_or((StatusCode::NOT_FOUND, "no such successful deploy".to_string()))?;
    Ok(Json(json!({ "deploy": start_deploy(&s, &name, Some(image), &format!("rollback to {id}")).await? })))
}

#[derive(Deserialize)]
pub struct LogQ { deploy: Option<String> }

/// Build/deploy log for one deploy, or runtime logs of the running replicas.
pub async fn logs(Path(name): Path<String>, Query(q): Query<LogQ>) -> ApiResult<String> {
    if !valid_app_name(&name) { return Err(bad("invalid app")); }
    if let Some(id) = q.deploy {
        if !id.chars().all(|c| c.is_ascii_digit()) { return Err(bad("invalid deploy")); }
        return Ok(tokio::fs::read_to_string(log_path(&name, &id)).await.unwrap_or_else(|_| "Waiting for output…".into()));
    }
    let names = run("docker", &["ps", "--filter", &format!("label=techomato.app={name}"), "--format", "{{.Names}}"]).await?;
    let mut out = String::new();
    for n in names.lines() {
        let o = tokio::process::Command::new("docker").args(["logs", "--timestamps", "--tail", "300", n]).output().await
            .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
        out.push_str(&format!("── {n} ──\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)));
    }
    Ok(if out.is_empty() { "No running replicas.".into() } else { out })
}

/// Running replica status per app, from Docker.
pub async fn status() -> Json<Value> {
    let out = run("docker", &["ps", "-a", "--filter", "label=techomato.app", "--format", "{{.Label \"techomato.app\"}}\t{{.State}}"]).await.unwrap_or_default();
    let mut m: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for l in out.lines() {
        if let Some((app, state)) = l.split_once('\t') {
            let e = m.entry(app.to_string()).or_default();
            e.1 += 1;
            if state == "running" { e.0 += 1; }
        }
    }
    Json(json!(m.into_iter().map(|(k, (up, total))| (k, json!({ "running": up, "total": total }))).collect::<serde_json::Map<_, _>>()))
}

/// Polls each auto-deploy Git app's branch head and deploys new commits (push-to-deploy without a public webhook).
pub async fn watch_git(store: Store) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        let apps: Vec<App> = store.lock().await.apps.values().filter(|a| a.auto_deploy && a.source == "git" && !a.stopped).cloned().collect();
        for a in apps {
            let head = if a.branch.is_empty() { "HEAD".to_string() } else { format!("refs/heads/{}", a.branch) };
            let Ok(out) = run("git", &["ls-remote", "--", &a.repo, &head]).await else { continue };
            let Some(sha) = out.split_whitespace().next().map(|s| s[..7.min(s.len())].to_string()) else { continue };
            let last = a.deploys.iter().rev().find(|d| d.commit.is_some()).and_then(|d| d.commit.clone());
            let busy = a.deploys.iter().any(|d| d.status == "building");
            if !busy && last.as_deref().is_some_and(|l| !sha.starts_with(l) && !l.starts_with(&sha)) {
                let _ = start_deploy(&store, &a.name, None, &format!("new commit {sha}")).await;
            }
        }
    }
}

// ---- Proxy, domains and connectivity ----

pub async fn proxy_status(State(s): State<Store>) -> Json<Value> {
    let running = run("docker", &["inspect", "-f", "{{.State.Status}}", PROXY]).await.map(|s| s.trim().to_string()).ok();
    Json(json!({ "proxy": running, "settings": s.lock().await.settings }))
}

pub async fn save_settings(State(s): State<Store>, Json(b): Json<crate::store::Settings>) -> ApiResult<Json<Value>> {
    if !b.acme_email.is_empty() && (!b.acme_email.contains('@') || b.acme_email.starts_with('-') || b.acme_email.contains(char::is_whitespace)) {
        return Err(bad("Invalid email"));
    }
    s.update(|d| d.settings = b.clone()).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    ensure_proxy(&b.acme_email, true).await?;
    Ok(Json(json!({ "ok": true })))
}

fn classify(ip: std::net::IpAddr) -> &'static str {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let o = v4.octets();
            if o[0] == 100 && (64..128).contains(&o[1]) { "cgnat" }
            else if v4.is_private() { "private" }
            else if v4.is_loopback() || v4.is_link_local() { "local" }
            else { "public" }
        }
        std::net::IpAddr::V6(v6) => if (v6.segments()[0] & 0xe000) == 0x2000 { "public" } else { "local" },
    }
}

/// Public IP, NAT/CGNAT detection and per-domain DNS checks.
pub async fn connectivity(State(s): State<Store>) -> Json<Value> {
    let public = run("curl", &["-4", "-fsS", "--max-time", "5", "https://api.ipify.org"]).await.ok().map(|s| s.trim().to_string());
    let route = run("ip", &["-4", "route", "get", "1.1.1.1"]).await.unwrap_or_default();
    let local: Option<String> = route.split_whitespace().skip_while(|w| *w != "src").nth(1).map(String::from);
    let nat = match local.as_deref().and_then(|l| l.parse().ok()).map(classify) {
        Some("public") => "none",
        Some("cgnat") => "cgnat",
        Some(_) if public.is_some() => "nat",
        _ => "unknown",
    };
    let domains: Vec<(String, String)> = s.lock().await.apps.values().flat_map(|a| a.domains.iter().map(|d| (d.clone(), a.name.clone()))).collect();
    let mut checks = Vec::new();
    for (d, app) in domains {
        let ips: Vec<String> = tokio::net::lookup_host((d.as_str(), 80)).await.map(|i| i.map(|a| a.ip().to_string()).collect()).unwrap_or_default();
        let ok = public.as_ref().is_some_and(|p| ips.contains(p));
        checks.push(json!({ "domain": d, "app": app, "resolves_to": ips, "points_here": ok }));
    }
    Json(json!({ "public_ip": public, "local_ip": local, "nat": nat, "domains": checks }))
}

/// Cloudflare Tunnel: publishes apps without opening ports (works behind CGNAT).
pub async fn tunnel(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let _ = run("docker", &["rm", "-f", "techomato-cloudflared"]).await;
    let token = b["token"].as_str().unwrap_or_default().trim();
    if token.is_empty() { return Ok(Json(json!({ "ok": true, "running": false }))); }
    if !token.chars().all(|c| c.is_ascii_alphanumeric() || "-_=.".contains(c)) { return Err(bad("Invalid tunnel token")); }
    let _ = run("docker", &["network", "create", NET]).await;
    let env = format!("TUNNEL_TOKEN={token}");
    run("docker", &["run", "-d", "--name", "techomato-cloudflared", "--restart", "unless-stopped", "--network", NET,
        "-e", &env, "cloudflare/cloudflared:latest", "tunnel", "--no-autoupdate", "run"]).await?;
    Ok(Json(json!({ "ok": true, "running": true })))
}

pub async fn tunnel_status() -> Json<Value> {
    let st = run("docker", &["inspect", "-f", "{{.State.Status}}", "techomato-cloudflared"]).await.ok().map(|s| s.trim().to_string());
    Json(json!({ "status": st }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_domains() {
        assert!(valid_app_name("my-api-2"));
        assert!(!valid_app_name("My_App") && !valid_app_name("-x") && !valid_app_name("a b"));
        assert!(valid_domain("app.example.com") && !valid_domain("localhost") && !valid_domain("a..b") && !valid_domain("x.com`)||Host(`y"));
    }

    #[test]
    fn https_labels() {
        let a = App { name: "web".into(), port: 3000, domains: vec!["a.io".into()], https: true, ..Default::default() };
        let l = labels(&a);
        assert!(l.contains(&"traefik.http.routers.web.rule=Host(`a.io`)".to_string()));
        assert!(l.contains(&"traefik.http.routers.web-tls.tls.certresolver=le".to_string()));
        assert!(l.contains(&"traefik.http.services.web.loadbalancer.server.port=3000".to_string()));
        let local = labels(&App { name: "x".into(), port: 80, ..Default::default() });
        assert!(local.contains(&"traefik.http.routers.x.rule=Host(`x.localhost`)".to_string()));
        assert!(!local.iter().any(|s| s.contains("-tls")));
    }

    #[test]
    fn nat_classes() {
        assert_eq!(classify("100.70.1.1".parse().unwrap()), "cgnat");
        assert_eq!(classify("192.168.1.5".parse().unwrap()), "private");
        assert_eq!(classify("8.8.8.8".parse().unwrap()), "public");
        assert_eq!(redact("https://u:tok@github.com/a.git"), "https://***@github.com/a.git");
        assert_eq!(redact("git@github.com:a/b.git"), "git@github.com:a/b.git");
    }
}
