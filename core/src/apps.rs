//! Render-style app hosting: Git/image source → build → N replicas behind Traefik with automatic HTTPS.
use crate::cmd::{ApiResult, run};
use crate::store::{Store, data_dir, now};
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tokio::io::AsyncWriteExt;

pub const NET: &str = "techomato";
pub(crate) const PROXY: &str = "techomato-traefik";
const BUILDER: &str = "paketobuildpacks/builder-jammy-full";
const KEEP_DEPLOYS: usize = 20;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct App {
    pub name: String,
    pub environment: String,
    /// "git", "image", "archive" or "folder"
    pub source: String,
    /// app type from runtimes.rs (node, python, java, …); empty = auto-detect
    pub runtime: String,
    pub runtime_version: String,
    /// empty = the type's default
    pub install_cmd: String,
    pub build_cmd: String,
    pub start_cmd: String,
    /// static: build output folder; php: web root folder
    pub output_dir: String,
    /// "dockerfile" type: path of the Dockerfile inside the project
    pub dockerfile: String,
    pub repo: String,
    pub branch: String,
    /// Build from a sub-folder of the repo (monorepos).
    pub root_dir: String,
    pub image: String,
    pub port: u16,
    pub domains: Vec<String>,
    pub https: bool,
    /// only devices connected to this server's VPN may open it
    pub vpn_only: bool,
    /// HTTPS for a VPN-only app, with a certificate proved through Cloudflare DNS
    pub vpn_https: bool,
    /// a VPN-only app whose DNS record its owner keeps
    pub dns_off: bool,
    /// DNS record Techomato keeps updated in Cloudflare: "a", "aaaa", "both", or empty (managed by hand)
    pub dns: String,
    pub env:BTreeMap<String, String>,
    /// variables for the build only (VITE_…, NEXT_PUBLIC_…); their values can end up inside the image
    pub build_env: BTreeMap<String, String>,
    pub replicas: u32,
    pub cpus: String,
    pub memory: String,
    pub health_path: String,
    pub auto_deploy: bool,
    pub stopped: bool,
    /// email when a deploy fails
    pub email_alerts: bool,
    /// recipients for this app's emails; empty = the default recipients
    pub alert_to: String,
    /// "archive" source: a .zip / .tar.gz on this server or an http(s) URL; "folder": a directory on this server
    pub path: String,
    /// background processes started from the same image (queues, consumers)
    pub workers: Vec<Worker>,
    /// commands run on a schedule in a fresh container from the live image
    pub cron: Vec<CronJob>,
    /// secret for POST /api/hooks/deploy/{app}/{token} (CI or Git host webhooks)
    pub deploy_token: String,
    /// set on preview apps: the app they were branched from
    pub preview_of: String,
    pub deploys: Vec<Deploy>,
    pub created: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Worker { pub name: String, pub command: String, pub replicas: u32 }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct CronJob { pub name: String, pub command: String, pub every_minutes: u64, pub last_run: u64, pub last_ok: Option<bool> }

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

impl App {
    /// The DNS record Techomato keeps for the domains: a VPN-only app always points at the VPN address.
    pub fn dns_choice(&self) -> &str { if !self.vpn_only { &self.dns } else if self.dns_off { "vpn-manual" } else { "vpn" } }
}

/// `base` with the settings that decide who can reach it taken from `latest`.
fn with_access(base: &App, latest: &App) -> App {
    App { domains: latest.domains.clone(), https: latest.https, vpn_only: latest.vpn_only, vpn_https: latest.vpn_https, ..base.clone() }
}

/// App names become container names, Traefik router names and hostnames: keep them DNS-safe.
pub fn valid_app_name(s: &str) -> bool {
    (1..=40).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !s.starts_with('-') && !s.ends_with('-')
}

pub fn valid_domain(s: &str) -> bool {
    s.len() <= 253 && s.contains('.') && s.split('.').all(|l| !l.is_empty() && l.len() <= 63
        && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !l.starts_with('-'))
}

fn bad(msg: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, msg.into())
}

fn validate(a: &App) -> ApiResult<()> {
    if !valid_app_name(&a.name) { return Err(bad("Name: lowercase letters, digits and dashes, up to 40 characters")); }
    crate::runtimes::validate(a).map_err(bad)?;
    match a.source.as_str() {
        "git" => {
            if a.repo.is_empty() || a.repo.starts_with('-') { return Err(bad("Repository URL is required")); }
            if a.branch.starts_with('-') || a.branch.contains("..") { return Err(bad("Invalid branch")); }
            if a.root_dir.contains("..") || a.root_dir.starts_with('/') { return Err(bad("Root directory must be inside the repo")); }
        }
        "image" => if !crate::cmd::valid_name(&a.image) { return Err(bad("Invalid image")) },
        "archive" | "folder" => {
            let url = a.path.starts_with("https://") || a.path.starts_with("http://");
            // under /srv only: anything else (/etc, /root) would be copied into an app an operator can read
            if !(url && a.source == "archive") && (!a.path.starts_with("/srv/") || a.path.contains("..")) { return Err(bad("Path must be under /srv on this server")); }
            if a.root_dir.contains("..") || a.root_dir.starts_with('/') { return Err(bad("Root directory must be inside the source")); }
        }
        _ => return Err(bad("Source must be git, image, archive or folder")),
    }
    for w in &a.workers {
        if !valid_app_name(&w.name) || w.command.trim().is_empty() { return Err(bad("Workers need a name (lowercase, dashes) and a command")); }
    }
    for c in &a.cron {
        if !valid_app_name(&c.name) || c.command.trim().is_empty() || c.every_minutes == 0 { return Err(bad("Cron jobs need a name, a command and an interval")); }
    }
    if let Some(d) = a.domains.iter().find(|d| !valid_domain(d)) { return Err(bad(format!("Invalid domain: {d}"))); }
    if !["", "a", "aaaa", "both"].contains(&a.dns.as_str()) { return Err(bad("DNS record must be a, aaaa, both or empty")); }
    if a.vpn_only && a.domains.is_empty() { return Err(bad("VPN only needs a custom domain: it is the name you open over the VPN")); }
    if a.replicas > 20 { return Err(bad("At most 20 replicas")); }
    if !crate::ops::valid_recipients(&a.alert_to) { return Err(bad("Alert emails: enter addresses separated by commas")); }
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

/// The proxy's copy of the Cloudflare token.
pub fn cf_token_file() -> std::path::PathBuf { data_dir().join("cloudflare-token") }

/// Ensures the shared network and the Traefik reverse proxy exist.
/// Static Traefik settings depend on the ACME email and the TCP balancer ports.
pub async fn ensure_proxy(store: &Store, recreate: bool) -> ApiResult<()> {
    let (acme_email, tcp, tcp_publish, cf_token) = {
        let d = store.lock().await;
        let lbs: Vec<_> = d.load_balancers.values().cloned().collect();
        (d.settings.acme_email.clone(), crate::lb::tcp_ports(&lbs), crate::lb::tcp_publish(&lbs), d.dns.token.clone())
    };
    let _ = run("docker", &["network", "create", NET]).await; // already exists is fine
    let _ = std::fs::create_dir_all(crate::lb::DYNAMIC_DIR);
    let cf = crate::dns::CF_V4.iter().chain(crate::dns::CF_V6.iter()).copied().collect::<Vec<_>>().join(",");
    let mut flags: Vec<String> = [
        "--providers.docker=true", "--providers.docker.exposedbydefault=false", "--providers.docker.network=techomato",
        "--providers.file.directory=/dynamic", "--providers.file.watch=true",
        "--entrypoints.web.address=:80", "--entrypoints.websecure.address=:443", "--entrypoints.metrics.address=:8082",
        "--certificatesresolvers.le.acme.storage=/acme/acme.json",
        "--certificatesresolvers.le.acme.httpchallenge.entrypoint=web",
        "--ping=true", "--metrics.prometheus=true", "--metrics.prometheus.entrypoint=metrics",
    ].iter().map(|s| s.to_string()).collect();
    // behind the Cloudflare proxy, keep Cloudflare's X-Forwarded-For so apps see the visitor, not Cloudflare
    for ep in ["web", "websecure"] { flags.push(format!("--entrypoints.{ep}.forwardedheaders.trustedips={cf}")); }
    for p in &tcp { flags.push(format!("--entrypoints.tcp-{p}.address=:{p}")); }
    if !acme_email.is_empty() { flags.push(format!("--certificatesresolvers.le.acme.email={acme_email}")); }
    // "ledns" proves a domain with a DNS record, so it can certify names that point at the VPN address
    if !cf_token.is_empty() {
        flags.extend(["storage=/acme/acme-dns.json", "dnschallenge.provider=cloudflare", "dnschallenge.resolvers=1.1.1.1:53,8.8.8.8:53"]
            .map(|f| format!("--certificatesresolvers.ledns.acme.{f}")));
        if !acme_email.is_empty() { flags.push(format!("--certificatesresolvers.ledns.acme.email={acme_email}")); }
    }
    // a running Traefik started with other settings (an older Techomato, or new ports) is recreated
    // an IPv4 / IPv6 choice changes only how ports are published, so it is stamped too (nothing added while all are "both")
    let limited: String = tcp_publish.iter().filter(|p| p.starts_with(['0', '['])).map(|p| format!(" {p}")).collect();
    let ip6 = crate::ipv6::proxy_address().await;
    let stamp = format!("{:x}", format!("{}{limited}{}{cf_token}", flags.join(" "), ip6.unwrap_or_default()).bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)));
    let state = run("docker", &["inspect", "-f", "{{.State.Running}} {{index .Config.Labels \"techomato.config\"}}", PROXY]).await.unwrap_or_default();
    if state.trim() == format!("true {stamp}") && !recreate { return Ok(()); }
    for p in [80, 443] { crate::network::open_proxy_port(store, p, "techomato web").await; }
    for p in &tcp { crate::network::open_proxy_port(store, *p, "techomato load balancer").await; }
    let _ = run("docker", &["rm", "-f", PROXY]).await;
    let mut args: Vec<String> = [
        "run", "-d", "--name", PROXY, "--restart", "unless-stopped", "--network", NET,
        "--add-host", "host.docker.internal:host-gateway",
        "-p", "80:80", "-p", "443:443", "-p", "127.0.0.1:8082:8082",
        "-v", "/var/run/docker.sock:/var/run/docker.sock:ro", "-v", "techomato-acme:/acme",
    ].iter().map(|s| s.to_string()).collect();
    if let Some(ip) = ip6 { args.extend(["--ip6".into(), ip.into()]); }
    args.extend(["-v".into(), format!("{}:/dynamic:ro", crate::lb::DYNAMIC_DIR)]);
    for p in &tcp_publish { args.extend(["-p".into(), p.clone()]); }
    if !cf_token.is_empty() {
        // a file, not a variable: `docker inspect` and the process list would show the token
        let file = cf_token_file();
        crate::store::write_private(&file, cf_token.as_bytes()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        args.extend(["-v".into(), format!("{}:/run/cloudflare-token:ro", file.display()), "-e".into(), "CF_DNS_API_TOKEN_FILE=/run/cloudflare-token".into()]);
    }
    args.extend([
        "--label", "traefik.enable=true",
        "--label", "traefik.http.middlewares.tc-https.redirectscheme.scheme=https",
        "--label", "traefik.http.middlewares.tc-https.redirectscheme.permanent=true",
    ].iter().map(|s| s.to_string()));
    args.extend(["--label".into(), format!("techomato.config={stamp}"), "traefik:v3".into()]);
    args.extend(flags);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run("docker", &refs).await.map(|_| ())
}

/// Containers carry no `traefik.*` labels: Core writes the route itself, once the new version answers.
fn labels(a: &App) -> Vec<String> {
    vec![format!("techomato.app={}", a.name)]
}

/// Traefik file-provider route of one app: HTTP router (redirecting when HTTPS is on), HTTPS router, service.
pub fn route_config(a: &App, containers: &[String]) -> Value {
    // the prefix keeps an app and a load balancer with the same name apart
    let id = format!("app-{}", a.name);
    let hosts: Vec<String> = if a.domains.is_empty() { vec![format!("{}.localhost", a.name)] } else { a.domains.clone() };
    let rule = hosts.iter().map(|h| format!("Host(`{h}`)")).collect::<Vec<_>>().join(" || ");
    let servers: Vec<Value> = containers.iter().map(|c| json!({ "url": format!("http://{c}:{}", a.port) })).collect();
    let mut service = json!({ "servers": servers, "passHostHeader": true });
    if !a.health_path.is_empty() { service["healthCheck"] = json!({ "path": a.health_path, "interval": "10s" }); }
    let mut routers = serde_json::Map::new();
    // one above Traefik's default (the rule length), so this wins over the labels of a container from an older Techomato
    let priority = rule.len() + 1;
    let mut plain = json!({ "rule": rule, "priority": priority, "entryPoints": ["web"], "service": id });
    let mut middlewares = serde_json::Map::new();
    if a.vpn_only {
        let only = format!("{id}-vpn");
        plain["middlewares"] = json!([only]);
        if a.vpn_https && !a.domains.is_empty() {
            plain["middlewares"] = json!([only, "tc-https@docker"]);
            // port 443 is open to the internet: the VPN restriction must be on this router too
            routers.insert(format!("{id}-tls"), json!({ "rule": rule, "priority": priority, "entryPoints": ["websecure"], "service": id, "middlewares": [only], "tls": { "certResolver": "ledns" } }));
        }
        middlewares.insert(only, json!({ "ipAllowList": { "sourceRange": crate::network::VPN_RANGES } }));
    } else if a.https && !a.domains.is_empty() {
        plain["middlewares"] = json!(["tc-https@docker"]);
        routers.insert(format!("{id}-tls"), json!({ "rule": rule, "priority": priority, "entryPoints": ["websecure"], "service": id, "tls": { "certResolver": "le" } }));
    }
    routers.insert(id.clone(), plain);
    let mut config = json!({ "http": { "routers": routers, "services": { id: { "loadBalancer": service } } } });
    if !middlewares.is_empty() { config["http"]["middlewares"] = Value::Object(middlewares); }
    config
}

/// The containers a written route sends traffic to.
fn route_containers(app: &str, route: &Value) -> Vec<String> {
    route["http"]["services"][format!("app-{app}")]["loadBalancer"]["servers"].as_array().into_iter().flatten()
        .filter_map(|s| s["url"].as_str()?.strip_prefix("http://")?.rsplit_once(':').map(|(c, _)| c.to_string()))
        .collect()
}

/// Rewrites a live app's route with new access settings, without a deploy. Nothing to do before the first one.
fn apply_access(previous: &App, latest: &App) -> std::io::Result<()> {
    let text = match std::fs::read(route_file(&previous.name)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let containers = route_containers(&previous.name, &serde_json::from_slice(&text)?);
    write_route(&with_access(previous, latest), &containers)
}

fn route_file(app: &str) -> std::path::PathBuf {
    std::path::Path::new(crate::lb::DYNAMIC_DIR).join(format!("app-{app}.yaml"))
}

/// Replaced in one rename, so Traefik never reads half a file (it ignores the .tmp name).
fn write_route(a: &App, containers: &[String]) -> std::io::Result<()> {
    let file = route_file(&a.name);
    let tmp = file.with_extension("tmp");
    std::fs::create_dir_all(crate::lb::DYNAMIC_DIR)?;
    std::fs::write(&tmp, serde_json::to_vec_pretty(&route_config(a, containers))?)?;
    std::fs::rename(tmp, file)
}

fn remove_route(app: &str) {
    let _ = std::fs::remove_file(route_file(app));
}

/// Deploy log: the file is opened in append mode so our lines and the commands' live output interleave in order.
struct Log(tokio::fs::File, std::path::PathBuf);
impl Log {
    async fn open(path: &std::path::Path) -> std::io::Result<Self> {
        let f = tokio::fs::OpenOptions::new().create(true).append(true).open(path).await?;
        Ok(Log(f, path.to_path_buf()))
    }
    async fn line(&mut self, s: &str) {
        let _ = self.0.write_all(format!("{s}\n").as_bytes()).await;
        let _ = self.0.flush().await;
    }
    /// Runs a command with its output going straight into the deploy log, so long builds show progress.
    async fn run(&mut self, program: &str, args: &[&str]) -> Result<(), String> {
        self.run_env(program, args, &BTreeMap::new()).await
    }

    /// `env` goes to the command's environment, so its values appear neither in the log nor in the process list.
    async fn run_env(&mut self, program: &str, args: &[&str], env: &BTreeMap<String, String>) -> Result<(), String> {
        let shown: Vec<String> = args.iter().map(|a| redact(a)).collect();
        self.line(&format!("$ {program} {}", shown.join(" "))).await;
        let out = std::fs::OpenOptions::new().append(true).open(&self.1).map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        let mut child = crate::cmd::command(program, args).envs(env).stdin(std::process::Stdio::null()).stdout(out).stderr(err)
            .kill_on_drop(true).spawn().map_err(|e| format!("{program}: {e}"))?;
        // shortcut: one hour per step covers cold builds of large images; a stalled download fails instead of hanging forever
        let status = tokio::time::timeout(std::time::Duration::from_secs(3600), child.wait()).await
            .map_err(|_| format!("{program} took longer than an hour and was stopped"))?.map_err(|e| e.to_string())?;
        if status.success() { Ok(()) } else { Err(format!("{program} exited with {status}")) }
    }
}

/// Hides credentials in URLs like https://user:token@github.com/x.git, and query strings (`?token=…`).
fn redact(s: &str) -> String {
    let s = match (s.find("://"), s.rfind('@')) {
        (Some(i), Some(j)) if j > i => format!("{}://***{}", &s[..i], &s[j..]),
        _ => s.to_string(),
    };
    if s.contains("://") { crate::report::mask_query(&s) } else { s }
}

/// `path` with every symlink resolved, refused unless it stays inside `root`. A repository or archive may hold
/// links to anywhere on the server, and the build runs as root.
fn inside(root: &std::path::Path, path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let real = |p: &std::path::Path| p.canonicalize().map_err(|e| format!("{}: {e}", p.display()));
    let found = real(path)?;
    if found.starts_with(real(root)?) { Ok(found) } else { Err("The root directory and Dockerfile must stay inside the project (a link leads outside it)".into()) }
}

/// The folder or archive an app is built from, with links resolved. It must really lie under `srv` and clear of the
/// catalog's data (databases, secrets, recordings of people): operators can read whatever is built.
fn source_path(srv: &std::path::Path, path: &str) -> Result<String, String> {
    let found = std::path::Path::new(path).canonicalize().map_err(|e| format!("{path}: {e}"))?;
    let srv = srv.canonicalize().map_err(|e| format!("{}: {e}", srv.display()))?;
    let apps = srv.join("apps");
    let apps = apps.canonicalize().unwrap_or(apps);
    if !found.starts_with(&srv) || found.starts_with(&apps) || apps.starts_with(&found) {
        return Err(format!("{path}: build from a folder or file under /srv, outside /srv/apps (a link may lead elsewhere)"));
    }
    Ok(found.to_string_lossy().into_owned())
}

/// Copy from what was actually opened, so a path swapped for a link after the check is refused.
const COPY_FOLDER: &str = r#"cd -P -- "$0" && [ "$(pwd -P)" = "$0" ] && cp -a . "$1""#;
const COPY_FILE: &str = r#"exec 3<"$0" && [ "$(readlink /proc/$$/fd/3)" = "$0" ] && cat <&3 >"$1""#;

fn log_path(app: &str, id: &str) -> std::path::PathBuf {
    data_dir().join("deploys").join(app).join(format!("{id}.log"))
}

/// Builds (unless rolling back to an existing image) and swaps the running replicas.
async fn deploy(store: Store, name: String, id: String, rollback_image: Option<String>) {
    let app = match store.lock().await.apps.get(&name).cloned() { Some(a) => a, None => return };
    let path = log_path(&name, &id);
    let _ = crate::store::private_dir(path.parent().unwrap());
    let Ok(mut log) = Log::open(&path).await else { return };
    let image = format!("tc-app-{name}:{id}");
    let mut commit = None;

    let result: Result<(), String> = async {
        ensure_proxy(&store, false).await.map_err(|e| e.1)?;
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
            match app.source.as_str() {
                "folder" => {
                    let _ = tokio::fs::create_dir_all(&dir).await;
                    let from = source_path(std::path::Path::new("/srv"), &app.path)?;
                    log.run("sh", &["-c", COPY_FOLDER, &from, &d]).await?;
                }
                "archive" => {
                    let _ = tokio::fs::create_dir_all(&dir).await;
                    let file = format!("{d}.download");
                    if app.path.starts_with("http") {
                        log.run("curl", &["-fsSL", "--max-time", "600", "-o", &file, "--", &app.path]).await?;
                    } else {
                        let from = source_path(std::path::Path::new("/srv"), &app.path)?;
                        log.run("sh", &["-c", COPY_FILE, &from, &file]).await?;
                    }
                    let zip = app.path.split('?').next().unwrap_or_default().ends_with(".zip");
                    if zip { log.run("unzip", &["-q", "-o", &file, "-d", &d]).await?; } else { log.run("tar", &["-xf", &file, "-C", &d]).await?; }
                    // archives often wrap everything in one top-level folder
                    let entries: Vec<_> = std::fs::read_dir(&dir).map(|r| r.filter_map(|e| e.ok()).collect()).unwrap_or_default();
                    // file_type, not path().is_dir(): a link to a folder of this server must not have its contents moved
                    if entries.len() == 1 && entries[0].file_type().is_ok_and(|t| t.is_dir()) && app.root_dir.is_empty() {
                        let inner = entries[0].path().to_string_lossy().into_owned();
                        log.run("sh", &["-c", "mv \"$0\"/* \"$0\"/.[!.]* \"$1\"/ 2>/dev/null; rmdir \"$0\"", &inner, &d]).await.ok();
                    }
                }
                _ => {
                    let mut clone = vec!["clone", "--depth", "1"];
                    if !app.branch.is_empty() { clone.extend(["--branch", app.branch.as_str()]); }
                    clone.extend(["--", app.repo.as_str(), d.as_str()]);
                    log.run("git", &clone).await?;
                    commit = run("git", &["-C", &d, "rev-parse", "--short", "HEAD"]).await.ok().map(|s| s.trim().to_string());
                    // the remote URL may hold an access token; keep it out of the image and any served folder
                    log.run("git", &["-C", &d, "remote", "remove", "origin"]).await?;
                }
            }
            let src = inside(&dir, &dir.join(&app.root_dir))?;
            let s = src.to_string_lossy().into_owned();
            // docker and pack take the value of a bare KEY from their environment
            let vars = |flag: &'static str| app.build_env.keys().flat_map(move |k| [flag, k.as_str()]).collect::<Vec<_>>();
            if let Some(df) = crate::runtimes::dockerfile(&app) {
                let rt = crate::runtimes::find(&app.runtime).map(|r| r.name).unwrap_or_default();
                log.line(&format!("Building as {rt} with this generated Dockerfile:\n{df}")).await;
                let file = data_dir().join("builds").join(format!("{name}.Dockerfile"));
                tokio::fs::write(&file, df).await.map_err(|e| e.to_string())?;
                let file = file.to_string_lossy();
                let mut args = vec!["build", "--force-rm", "-t", image.as_str(), "-f", &file];
                args.extend(vars("--build-arg"));
                args.push(&s);
                log.run_env("docker", &args, &app.build_env).await?;
            } else if app.runtime == "dockerfile" || src.join("Dockerfile").exists() {
                let file = inside(&dir, &src.join(if app.dockerfile.is_empty() { "Dockerfile" } else { app.dockerfile.as_str() }))?;
                log.line("Building with your Dockerfile").await;
                let file = file.to_string_lossy();
                let mut args = vec!["build", "--force-rm", "-t", image.as_str(), "-f", &file];
                args.extend(vars("--build-arg"));
                args.push(&s);
                log.run_env("docker", &args, &app.build_env).await?;
            } else {
                log.line("No Dockerfile — detecting language with Cloud Native Buildpacks").await;
                let mut args = vec!["build", image.as_str(), "--path", &s, "--builder", BUILDER, "--trust-builder", "--pull-policy", "if-not-present"];
                args.extend(vars("--env"));
                log.run_env("pack", &args, &app.build_env).await?;
            }
        }

        let replicas = app.replicas.max(1);
        let mut env = app.env.clone();
        env.entry("PORT".into()).or_insert(app.port.to_string());
        // listen on every interface, or the proxy can't reach the app (HOSTNAME is what Next.js reads)
        env.entry("HOST".into()).or_insert("0.0.0.0".into());
        env.entry("HOSTNAME".into()).or_insert("0.0.0.0".into());
        for i in 1..=replicas {
            let cname = container(&name, &id, i);
            let mut args: Vec<String> = vec![
                "run".into(), "-d".into(), "--name".into(), cname.clone(), "--restart".into(), "unless-stopped".into(), "--log-driver".into(), "local".into(),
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
            let out = crate::cmd::command("docker", &refs).output().await.map_err(|e| e.to_string())?;
            if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).into_owned()); }
        }
        for w in &app.workers {
            for i in 1..=w.replicas.max(1) {
                let cname = format!("tc-app-{name}-{id}-w-{}-{i}", w.name);
                let mut args: Vec<String> = vec![
                    "run".into(), "-d".into(), "--name".into(), cname, "--restart".into(), "unless-stopped".into(), "--log-driver".into(), "local".into(), "--network".into(), NET.into(),
                    "--label".into(), format!("techomato.app={name}"), "--label".into(), format!("techomato.deploy={id}"), "--label".into(), format!("techomato.worker={}", w.name),
                ];
                for (k, v) in &env { args.extend(["-e".into(), format!("{k}={v}")]); }
                args.extend([image.clone(), "sh".into(), "-c".into(), crate::runtimes::foreground(&w.command)]);
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                log.line(&format!("Starting worker {} ({i})", w.name)).await;
                let out = crate::cmd::command("docker", &refs).output().await.map_err(|e| e.to_string())?;
                if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).into_owned()); }
            }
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
        // visitors move only once every new replica answers
        let names: Vec<String> = (1..=replicas).map(|i| container(&name, &id, i)).collect();
        let check = if app.health_path.is_empty() { format!("port {}", app.port) } else { format!("port {} path {}", app.port, app.health_path) };
        log.line(&format!("Waiting for the app to answer on {check}")).await;
        for c in &names {
            let ip = run("docker", &["inspect", "-f", "{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}", c]).await.map_err(|e| e.1)?;
            let ip = ip.split_whitespace().next().ok_or_else(|| format!("{c} has no network address"))?.to_string();
            if !ready(&ip, app.port, &app.health_path, 90).await {
                let out = crate::cmd::command("docker", &["logs", "--tail", "100", c]).output().await.ok();
                let logs = out.map(|o| format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))).unwrap_or_default();
                log.line(&logs).await;
                let open = !app.health_path.is_empty() && ready(&ip, app.port, "", 2).await;
                return Err(if open { format!("health check path {} did not answer with success. The previous version keeps running.", app.health_path) } else { port_hint(app.port, &logs) });
            }
        }
        {
            // access settings saved while this was building must win; the lock keeps a save from writing in between
            let d = store.lock().await;
            let current = d.apps.get(&name).map_or_else(|| app.clone(), |latest| with_access(&app, latest));
            write_route(&current, &names).map_err(|e| format!("could not update the proxy route: {e}"))?;
        }
        log.line("Traffic switched to the new version — stopping the previous one").await;
        // time for Traefik to pick up the file before the old containers are told to stop
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        retire_containers(&name, &id).await;
        Ok(())
    }.await;

    match &result {
        Ok(()) => log.line(&format!("✔ Deployed {name} ({id})")).await,
        Err(e) => {
            log.line(&format!("✘ Deploy failed: {e}")).await;
            remove_only_deploy(&name, &id).await;
        }
    }
    let kept = store.update(|d| {
        let Some(a) = d.apps.get_mut(&name).filter(|a| a.deploys.iter().any(|x| x.id == id)) else { return false };
        for dep in a.deploys.iter_mut() {
            if dep.id == id {
                dep.status = if result.is_ok() { "live" } else { "failed" }.into();
                dep.commit = commit.clone();
            } else if result.is_ok() && dep.status == "live" {
                dep.status = "superseded".into();
            }
        }
        if result.is_ok() { a.stopped = false; }
        true
    }).await.unwrap_or(true);
    if !kept {
        // the app was deleted while this ran: nothing it started may keep serving
        if !store.lock().await.apps.contains_key(&name) { remove_route(&name); }
        remove_only_deploy(&name, &id).await;
        let _ = run("docker", &["rmi", "-f", &image]).await;
        if !store.lock().await.apps.contains_key(&name) { let _ = std::fs::remove_dir_all(data_dir().join("deploys").join(&name)); }
        return;
    }
    prune_images(&store, &name).await;
    // after the status is saved: a slow mail server must not keep the app "building"
    // the app's own addresses count only while its switch is on: unticking it keeps them saved
    let to = if app.email_alerts { app.alert_to.as_str() } else { "" };
    if result.is_ok() && crate::ops::tells_everything(&store).await {
        let (subject, body) = crate::report::deploy(&store, &app, &id, commit.as_deref(), Ok(())).await;
        crate::ops::tell(&store, to, subject, body).await;
    }
    if let (Err(e), true) = (&result, app.email_alerts || crate::ops::tells_everything(&store).await) {
        let (subject, body) = crate::report::deploy(&store, &app, &id, commit.as_deref(), Err(e)).await;
        if let Err(m) = crate::ops::alert_mail(&store, to, &subject, &body).await {
            log.line(&format!("The alert email was not sent: {m}")).await;
        }
    }
}

/// Waits for a queued deploy to finish (each of its build steps has its own time limit).
pub async fn wait_deploy(store: &Store, name: &str, id: &str) -> Result<String, String> {
    loop {
        let status = store.lock().await.apps.get(name).and_then(|a| a.deploys.iter().find(|d| d.id == id).map(|d| d.status.clone()));
        match status.as_deref() {
            Some("building") => tokio::time::sleep(std::time::Duration::from_secs(5)).await,
            Some("failed") => return Err(format!("deploy {id} of {name} failed: see the app's Deploys tab")),
            Some(_) => return Ok(format!("deployed {id}")),
            None => return Err(format!("{name} was deleted while deploying")),
        }
    }
}

/// Waits until the new version can take visitors: an open port, and with a health check path a 2xx or 3xx on it.
async fn ready(ip: &str, port: u16, health_path: &str, secs: u64) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while std::time::Instant::now() < end {
        let ok = tokio::time::timeout(std::time::Duration::from_secs(5), probe(ip, port, health_path)).await;
        if matches!(ok, Ok(Ok(true))) { return true; }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    false
}

async fn probe(ip: &str, port: u16, path: &str) -> std::io::Result<bool> {
    use tokio::io::AsyncReadExt;
    let mut c = tokio::net::TcpStream::connect((ip, port)).await?;
    if path.is_empty() { return Ok(true); }
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    // the same Host Traefik's own health check sends
    c.write_all(format!("GET {path} HTTP/1.1\r\nHost: {ip}:{port}\r\nConnection: close\r\n\r\n").as_bytes()).await?;
    let mut head = [0u8; 12]; // "HTTP/1.1 200"
    c.read_exact(&mut head).await?;
    Ok(head.starts_with(b"HTTP/") && matches!(head[9], b'2' | b'3'))
}

/// Explains a port that never opened, using the address the app printed (e.g. Vite's "Local: http://localhost:5173/").
fn port_hint(port: u16, logs: &str) -> String {
    let plain = crate::report::plain(logs); // colour codes can sit inside the address
    let found = ["localhost:", "127.0.0.1:", "0.0.0.0:", "[::]:"].iter().filter_map(|h| {
        let i = plain.rfind(h)?;
        let p: String = plain[i + h.len()..].chars().take_while(char::is_ascii_digit).collect();
        Some((i, *h, p.parse::<u16>().ok()?))
    }).max_by_key(|f| f.0);
    let mut msg = format!("nothing answers on port {port} inside the app, so visitors would get \"Bad Gateway\". The previous version keeps running.");
    if let Some((_, host, p)) = found {
        if p != port { msg += &format!(" Your app says it listens on port {p}: set Port to {p} in the app's settings, or make the app use the PORT variable."); }
        if host == "localhost:" || host == "127.0.0.1:" {
            msg += " It also listens on localhost only, which nothing outside its container can reach: make it listen on 0.0.0.0 (Vite: --host 0.0.0.0). A React or Vite frontend is best deployed as a Static site.";
        }
    }
    msg
}

/// Images kept per app: the live one and the ones before it, for rollback.
const KEEP_IMAGES: usize = 5;

/// Returns the images to keep (newest first) and blanks the image of every other deploy.
fn trim_images(deploys: &mut [Deploy]) -> Vec<String> {
    let mut kept = vec![];
    let mut usable = 0;
    for d in deploys.iter_mut().rev() {
        let keep = match d.status.as_str() {
            "building" => true,
            "live" | "superseded" if !d.image.is_empty() && usable < KEEP_IMAGES => { usable += 1; true }
            _ => false,
        };
        if keep { kept.push(d.image.clone()); } else { d.image.clear(); }
    }
    kept
}

async fn prune_images(store: &Store, name: &str) {
    // asked of Docker, so images of deploys that dropped out of the history go too. Listed before the keep list is
    // taken: an image listed here belongs to a deploy already recorded, never to one that starts meanwhile
    let all = run("docker", &["images", &format!("tc-app-{name}"), "--format", "{{.Repository}}:{{.Tag}}"]).await.unwrap_or_default();
    let Ok(Some(kept)) = store.update(|d| d.apps.get_mut(name).map(|a| trim_images(&mut a.deploys))).await else { return };
    for image in all.lines().filter(|i| !kept.iter().any(|k| k == i)) {
        // no -f: Docker refuses to remove an image a container still uses
        let _ = run("docker", &["rmi", image]).await;
    }
}

/// Stops every container of earlier deploys, giving each up to 30 seconds to finish its work, then removes them.
async fn retire_containers(app: &str, keep: &str) {
    let ids = run("docker", &["ps", "-a", "--filter", &format!("label=techomato.app={app}"), "--format", "{{.Names}} {{.Label \"techomato.deploy\"}}"]).await.unwrap_or_default();
    let old: Vec<&str> = ids.lines().filter_map(|l| { let mut p = l.split_whitespace(); let n = p.next()?; (p.next() != Some(keep)).then_some(n) }).collect();
    if old.is_empty() { return; }
    let mut stop = vec!["stop", "-t", "30"];
    stop.extend(old.iter().copied());
    let _ = run("docker", &stop).await;
    let mut rm = vec!["rm", "-f"];
    rm.extend(old.iter().copied());
    let _ = run("docker", &rm).await;
}

/// Removes all of this app's containers.
async fn remove_containers(app: &str) {
    let ids = run("docker", &["ps", "-a", "--filter", &format!("label=techomato.app={app}"), "--format", "{{.Names}}"]).await.unwrap_or_default();
    for cname in ids.lines() {
        let _ = run("docker", &["rm", "-f", cname]).await;
    }
}

async fn remove_only_deploy(app: &str, id: &str) {
    let names = run("docker", &["ps", "-a", "--filter", &format!("label=techomato.deploy={id}"), "--filter", &format!("label=techomato.app={app}"), "--format", "{{.Names}}"]).await.unwrap_or_default();
    for n in names.lines() { let _ = run("docker", &["rm", "-f", n]).await; }
}

/// A deploy still "building" when Core starts was cut off by a restart and can never finish; without this,
/// every later deploy of that app is refused as "already running".
pub async fn fail_interrupted(store: &Store) {
    let mut cut = vec![];
    let _ = store.update(|d| for (name, a) in d.apps.iter_mut() {
        for dep in a.deploys.iter_mut().filter(|x| x.status == "building") { dep.status = "failed".into(); cut.push((name.clone(), dep.id.clone())); }
    }).await;
    for (name, id) in cut {
        if let Ok(mut log) = Log::open(&log_path(&name, &id)).await { log.line("✘ Deploy failed: Techomato Core restarted while it was running. Deploy again.").await; }
    }
}

/// Trims the history to KEEP_DEPLOYS and returns the ids that went. The live deploy always stays,
/// however many failed ones came after it: rollback and cron jobs need it.
fn drop_old(deploys: &mut Vec<Deploy>) -> Vec<String> {
    let mut gone = vec![];
    while deploys.len() > KEEP_DEPLOYS {
        let Some(i) = deploys.iter().position(|d| d.status != "live") else { break };
        gone.push(deploys.remove(i).id);
    }
    gone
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
        for old in drop_old(&mut a.deploys) { let _ = std::fs::remove_file(log_path(name, &old)); }
        Ok(())
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    tokio::spawn(deploy(store.clone(), name.to_string(), id.clone(), rollback_image));
    Ok(id)
}

// ---- HTTP handlers ----

/// Source addresses can carry access tokens (before the @, or in an archive link's query).
fn hide_source_secrets(a: &mut App) {
    a.repo = crate::report::mask_url_logins(&a.repo);
    if a.source == "archive" { a.path = crate::report::mask_url_logins(a.path.split('?').next().unwrap_or_default()); }
}

pub async fn list(State(s): State<Store>, axum::Extension(who): axum::Extension<crate::auth::Identity>) -> Json<Value> {
    let d = s.lock().await;
    Json(json!(d.apps.values().map(|a| {
        let mut a = a.clone();
        if who.role == "viewer" { hide_source_secrets(&mut a); }
        let mut v = json!(a);
        v["env"] = json!(a.env.keys().collect::<Vec<_>>()); // never send secret values in listings
        v["build_env"] = json!(a.build_env.keys().collect::<Vec<_>>());
        v["deploy_token"] = json!("");
        v
    }).collect::<Vec<_>>()))
}

pub async fn get(State(s): State<Store>, Path(name): Path<String>, axum::Extension(id): axum::Extension<crate::auth::Identity>) -> ApiResult<Json<App>> {
    let mut a = s.lock().await.apps.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such app".to_string()))?;
    if id.role == "viewer" { a.env.values_mut().chain(a.build_env.values_mut()).for_each(|v| *v = "••••••".into()); a.deploy_token.clear(); hide_source_secrets(&mut a); }
    Ok(Json(a))
}

/// Reads from this server's own disk: a folder, a local archive, or a Git repository given as a path.
fn local_source(a: &App) -> bool {
    match a.source.as_str() {
        "folder" => true,
        "archive" => !(a.path.starts_with("https://") || a.path.starts_with("http://")),
        // remote forms are scheme://… (not file:) or host:path
        "git" => a.repo.starts_with("file:") || a.repo.split_once(':').is_none_or(|(host, _)| host.contains('/')),
        _ => false,
    }
}

/// Create or update. Changing config takes effect on the next deploy.
pub async fn save(State(s): State<Store>, axum::Extension(who): axum::Extension<crate::auth::Identity>, Json(mut a): Json<App>) -> ApiResult<Json<Value>> {
    if a.runtime == "image" { a.source = "image".into(); }
    if a.port == 0 { a.port = 8080; }
    if a.replicas == 0 { a.replicas = 1; }
    if a.environment.is_empty() { a.environment = "production".into(); }
    a.domains.retain(|d| !d.is_empty());
    validate(&a)?;
    // server files are admin-only (/srv holds other services' data); others may keep a source an admin chose
    if who.role != "admin" && local_source(&a) {
        let unchanged = s.lock().await.apps.get(&a.name).is_some_and(|p| p.source == a.source && p.path == a.path && p.repo == a.repo);
        if !unchanged { return Err((StatusCode::FORBIDDEN, "Only administrators can build from files on this server".into())); }
    }
    if a.vpn_only && a.vpn_https {
        crate::dns::require_token(&s).await?;
        ensure_proxy(&s, false).await?; // it must know the certificate resolver before the route names it
    }
    let created = s.update(|d| {
        let prev = d.apps.get(&a.name);
        // who can open the app changes at once, not on the next deploy
        if let Some(p) = prev.filter(|p| (p.vpn_only, p.vpn_https) != (a.vpn_only, a.vpn_https)) { apply_access(p, &a)?; }
        a.deploys = prev.map(|p| p.deploys.clone()).unwrap_or_default();
        a.created = prev.map(|p| p.created).unwrap_or_else(now);
        a.deploy_token = prev.map(|p| p.deploy_token.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| crate::store::random_secret(32));
        for c in a.cron.iter_mut() {
            if let Some(old) = prev.and_then(|p| p.cron.iter().find(|o| o.name == c.name)) { c.last_run = old.last_run; c.last_ok = old.last_ok; }
        }
        let new = prev.is_none();
        d.apps.insert(a.name.clone(), a.clone());
        Ok::<_, std::io::Error>(new)
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Could not update the proxy route, so nothing was saved: {e}")))?;
    if !a.dns_choice().is_empty() { let s = s.clone(); tokio::spawn(async move { crate::dns::sync(&s).await }); }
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
            // nothing to start (first deploy failed, containers removed): bring it back from the last good image, else build
            if ids.trim().is_empty() && act != "stop" {
                let live = s.lock().await.apps.get(&name).and_then(|a| a.deploys.iter().rev().find(|d| d.status == "live").map(|d| d.image.clone()));
                return Ok(Json(json!({ "deploy": start_deploy(&s, &name, live, "start").await? })));
            }
            let mut args = vec![act.as_str()];
            args.extend(ids.split_whitespace());
            if args.len() > 1 { run("docker", &args).await?; }
            let stopped = act == "stop";
            let _ = s.update(|d| if let Some(a) = d.apps.get_mut(&name) { a.stopped = stopped }).await;
        }
        "delete" => {
            remove_route(&name);
            remove_containers(&name).await;
            let imgs = run("docker", &["images", "-q", &format!("tc-app-{name}")]).await.unwrap_or_default();
            for i in imgs.split_whitespace() { let _ = run("docker", &["rmi", "-f", i]).await; }
            let _ = tokio::fs::remove_dir_all(data_dir().join("builds").join(&name)).await;
            let _ = tokio::fs::remove_file(data_dir().join("builds").join(format!("{name}.Dockerfile"))).await;
            let _ = tokio::fs::remove_dir_all(data_dir().join("deploys").join(&name)).await;
            s.update(|d| d.apps.remove(&name)).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        }
        _ => return Err(bad(format!("unknown action: {act}"))),
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn rollback(State(s): State<Store>, Path((name, id)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let image = s.lock().await.apps.get(&name)
        .and_then(|a| a.deploys.iter().find(|d| d.id == id && d.status != "failed" && !d.image.is_empty()).map(|d| d.image.clone()))
        .ok_or((StatusCode::NOT_FOUND, "no such successful deploy, or its image is no longer kept".to_string()))?;
    Ok(Json(json!({ "deploy": start_deploy(&s, &name, Some(image), &format!("rollback to {id}")).await? })))
}

#[derive(Deserialize)]
pub struct LogQ { deploy: Option<String> }

/// Build/deploy log for one deploy, or runtime logs of the running replicas.
pub async fn logs(Path(name): Path<String>, Query(q): Query<LogQ>) -> ApiResult<String> {
    if !valid_app_name(&name) { return Err(bad("invalid app")); }
    if let Some(id) = q.deploy {
        let cron = id.strip_prefix("cron-").is_some_and(valid_app_name);
        if !cron && !id.chars().all(|c| c.is_ascii_digit()) { return Err(bad("invalid deploy")); }
        return Ok(tokio::fs::read_to_string(log_path(&name, &id)).await.unwrap_or_else(|_| "Waiting for output…".into()));
    }
    let names = run("docker", &["ps", "--filter", &format!("label=techomato.app={name}"), "--format", "{{.Names}}"]).await?;
    let mut out = String::new();
    for n in names.lines() {
        let o = tokio::process::Command::new("docker").args(["logs", "--timestamps", "--tail", "300", n]).output().await
            .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
        out.push_str(&format!("── {n} ──\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)));
    }
    Ok(if out.is_empty() { "Nothing is running. While a deploy is building, follow it on the Deploys tab.".into() } else { out })
}

/// Running replica status per app, from Docker.
/// Where a domain resolves, whether it reaches this server, and whether Cloudflare's proxy hides that.
async fn check_domain(d: &str, public: &Option<String>, public6: &Option<String>, managed: bool) -> (Vec<String>, bool, bool) {
    let addrs: Vec<std::net::IpAddr> = tokio::net::lookup_host((d, 80)).await.map(|i| i.map(|a| a.ip()).collect()).unwrap_or_default();
    let ips: Vec<String> = addrs.iter().map(|i| i.to_string()).collect();
    let direct = [public, public6].iter().any(|p| p.as_ref().is_some_and(|p| ips.contains(p)));
    // a proxied record resolves to Cloudflare; only the API (automatic DNS) can say where it points
    let proxied = !addrs.is_empty() && addrs.iter().all(|i| crate::dns::is_cloudflare(*i));
    (ips, direct || (managed && crate::dns::synced(d)), proxied)
}

/// `docker stats` sizes like "12.5MiB / 7.6GiB" (first part) in bytes.
fn parse_size(s: &str) -> u64 {
    let s = s.split('/').next().unwrap_or("").trim();
    let i = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let n: f64 = s[..i].trim().parse().unwrap_or(0.0);
    let unit = match &s[i..] { "kB" | "KB" => 1e3, "KiB" => 1024.0, "MB" => 1e6, "MiB" => 1048576.0, "GB" => 1e9, "GiB" => 1073741824.0, "TB" => 1e12, "TiB" => 1099511627776.0, _ => 1.0 };
    (n * unit) as u64
}

/// Live dashboard data for one app: its containers with CPU / memory / network, domain checks and deploy stats.
pub async fn overview(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let a = s.lock().await.apps.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such app".to_string()))?;
    let auto = s.lock().await.dns.updates();
    let filter = format!("label=techomato.app={name}");
    let fmt = "{{.ID}}\t{{.Names}}\t{{.State}}\t{{.Status}}\t{{.Image}}";
    let ps = run("docker", &["ps", "-a", "--filter", &filter, "--format", fmt]).await.unwrap_or_default();
    let ids: Vec<&str> = ps.lines().filter_map(|l| l.split('\t').next()).collect();
    let mut stats: BTreeMap<String, (f64, u64, u64, String)> = BTreeMap::new();
    if !ids.is_empty() {
        let mut args = vec!["stats", "--no-stream", "--format", "{{.ID}}\t{{.CPUPerc}}\t{{.MemUsage}}\t{{.MemPerc}}\t{{.NetIO}}"];
        args.extend(ids.iter().copied());
        for l in run("docker", &args).await.unwrap_or_default().lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 5 { continue; }
            let (rx, tx) = f[4].split_once('/').unwrap_or(("0B", "0B"));
            stats.insert(f[0].to_string(), (f[1].trim_end_matches('%').parse().unwrap_or(0.0), parse_size(f[2]), parse_size(rx) + parse_size(tx), f[3].to_string()));
        }
    }
    let instances: Vec<Value> = ps.lines().map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let st = f.first().and_then(|id| stats.iter().find(|(k, _)| k.starts_with(id) || id.starts_with(k.as_str())).map(|(_, v)| v.clone()));
        json!({ "id": f.first(), "name": f.get(1), "state": f.get(2), "status": f.get(3), "image": f.get(4),
                "cpu": st.as_ref().map(|s| s.0), "memory": st.as_ref().map(|s| s.1), "network": st.as_ref().map(|s| s.2) })
    }).collect();
    let (public, public6) = crate::dns::addresses().await;
    let managed = auto && crate::dns::automatic(a.dns_choice());
    let (public, public6) = if a.vpn_only { (Some(crate::network::VPN_SERVER_IP.to_string()), None) } else { (public, public6) };
    let mut domains = Vec::new();
    for d in &a.domains {
        let (ips, ok, proxied) = check_domain(d, &public, &public6, managed).await;
        domains.push(json!({ "domain": d, "resolves_to": ips, "points_here": ok, "proxied": proxied }));
    }
    let failed = a.deploys.iter().filter(|d| d.status == "failed").count();
    Ok(Json(json!({
        "instances": instances, "domains": domains, "dns_auto": managed,
        "deploys": { "total": a.deploys.len(), "failed": failed, "last": a.deploys.last(), "live": a.deploys.iter().rev().find(|d| d.status == "live") },
    })))
}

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

/// Deploy webhook for CI or a Git host: POST /api/hooks/deploy/{app}/{token}.
pub async fn hook_deploy(State(s): State<Store>, Path((name, token)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let expected = s.lock().await.apps.get(&name).map(|a| a.deploy_token.clone()).unwrap_or_default();
    let same = expected.len() == token.len() && expected.bytes().zip(token.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0;
    if expected.is_empty() || !same { return Err((StatusCode::NOT_FOUND, "not found".into())); }
    Ok(Json(json!({ "deploy": start_deploy(&s, &name, None, "webhook").await? })))
}

fn slug(s: &str) -> String {
    let x: String = s.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    x.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(20).collect::<String>().trim_end_matches('-').to_string()
}

/// Preview environment: a copy of a Git app deployed from another branch, on <branch>.<first domain>.
pub async fn preview(State(s): State<Store>, Path(name): Path<String>, who: axum::Extension<crate::auth::Identity>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let branch = b["branch"].as_str().unwrap_or_default().trim().to_string();
    if branch.is_empty() || branch.starts_with('-') || branch.contains("..") || branch.contains(char::is_whitespace) { return Err(bad("Enter a branch name")); }
    let base = s.lock().await.apps.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such app".to_string()))?;
    if base.source != "git" { return Err(bad("Previews need a Git app")); }
    let sl = slug(&branch);
    let pname: String = format!("{}-{sl}", name.chars().take(19).collect::<String>()).trim_end_matches('-').to_string();
    let p = App {
        name: pname.clone(), environment: "preview".into(), branch, preview_of: name.clone(),
        domains: base.domains.first().map(|d| vec![format!("{sl}.{d}")]).unwrap_or_default(),
        replicas: 1, workers: vec![], cron: vec![], deploys: vec![], auto_deploy: true, stopped: false, deploy_token: String::new(), created: 0,
        ..base
    };
    // the generated name can match a real app, or another branch cut to the same letters
    if s.lock().await.apps.get(&pname).is_some_and(|x| x.preview_of != name || x.branch != p.branch) {
        return Err((StatusCode::CONFLICT, format!("An app named {pname} already exists and is not the preview of this branch")));
    }
    let _ = save(State(s), who, Json(p)).await?;
    Ok(Json(json!({ "app": pname })))
}

/// Recent error lines from the running containers, grouped by message.
pub async fn errors(Path(name): Path<String>) -> ApiResult<Json<Value>> {
    if !valid_app_name(&name) { return Err(bad("invalid app")); }
    let names = run("docker", &["ps", "--filter", &format!("label=techomato.app={name}"), "--format", "{{.Names}}"]).await?;
    let mut groups: BTreeMap<String, (u32, String, String)> = BTreeMap::new();
    for n in names.lines() {
        let Ok(o) = tokio::process::Command::new("docker").args(["logs", "--timestamps", "--tail", "2000", n]).output().await else { continue };
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        for line in text.lines().filter(|l| is_error(l)) {
            let (ts, msg) = line.split_once(' ').unwrap_or(("", line));
            let key: String = msg.chars().filter(|c| !c.is_ascii_digit()).take(120).collect();
            let e = groups.entry(key).or_insert((0, msg.chars().take(500).collect(), String::new()));
            e.0 += 1;
            e.2 = ts.to_string();
        }
    }
    let mut out: Vec<Value> = groups.into_values().map(|(count, message, last)| json!({ "count": count, "message": message, "last": last })).collect();
    out.sort_by(|a, b| b["last"].as_str().cmp(&a["last"].as_str()));
    Ok(Json(json!(out)))
}

fn is_error(l: &str) -> bool {
    let l = l.to_ascii_lowercase();
    ["error", "exception", "traceback", "panic", "fatal", "uncaught", "segfault"].iter().any(|w| l.contains(w)) && !l.contains("0 errors")
}

/// Runs app cron jobs in a throwaway container from the live image.
fn cron_running() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static S: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

pub async fn run_cron(store: Store) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        let apps: Vec<App> = store.lock().await.apps.values().filter(|a| !a.stopped && !a.cron.is_empty()).cloned().collect();
        for a in apps {
            let Some(image) = a.deploys.iter().rev().find(|d| d.status == "live").map(|d| d.image.clone()) else { continue };
            for c in a.cron.iter().filter(|c| now() >= c.last_run + c.every_minutes * 60) {
                // a run that outlasts its interval is not started again on top of itself
                let key = format!("{}/{}", a.name, c.name);
                if !cron_running().lock().unwrap().insert(key.clone()) { continue; }
                let mut args: Vec<String> = vec!["run".into(), "--rm".into(), "--network".into(), NET.into(), "--label".into(), format!("techomato.cron={}", a.name)];
                for (k, v) in &a.env { args.extend(["-e".into(), format!("{k}={v}")]); }
                args.extend([image.clone(), "sh".into(), "-c".into(), c.command.clone()]);
                let (store, app, job) = (store.clone(), a.name.clone(), c.name.clone());
                let _ = store.update(|d| if let Some(j) = d.apps.get_mut(&app).and_then(|x| x.cron.iter_mut().find(|j| j.name == job)) { j.last_run = now() }).await;
                tokio::spawn(async move {
                    let out = crate::cmd::command("docker", &args).output().await;
                    let ok = out.as_ref().is_ok_and(|o| o.status.success());
                    if let Ok(o) = &out {
                        let p = data_dir().join("deploys").join(&app).join(format!("cron-{job}.log"));
                        let _ = crate::store::private_dir(p.parent().unwrap());
                        let _ = std::fs::write(p, [o.stdout.as_slice(), o.stderr.as_slice()].concat());
                    }
                    let _ = store.update(|d| if let Some(j) = d.apps.get_mut(&app).and_then(|x| x.cron.iter_mut().find(|j| j.name == job)) { j.last_ok = Some(ok) }).await;
                    cron_running().lock().unwrap().remove(&key);
                });
            }
        }
    }
}

fn auto_reason(sha: &str) -> String { format!("new commit {sha}") }

/// Whether auto-deploy should start a deploy for the branch head `sha`.
fn wants_deploy(deploys: &[Deploy], sha: &str, now: u64) -> bool {
    let last = deploys.iter().rev().find_map(|d| d.commit.as_deref());
    let new = last.is_some_and(|l| !sha.starts_with(l) && !l.starts_with(sha));
    // shortcut: a deploy that failed before its commit was recorded looks new forever, so the same commit is retried only hourly
    let tried = deploys.last().is_some_and(|d| d.reason == auto_reason(sha) && now < d.ts + 3600);
    new && !tried && !deploys.iter().any(|d| d.status == "building")
}

/// Polls each auto-deploy Git app's branch head and deploys new commits (push-to-deploy without a public webhook).
pub async fn watch_git(store: Store) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        let apps: Vec<App> = store.lock().await.apps.values().filter(|a| a.auto_deploy && a.source == "git" && !a.stopped).cloned().collect();
        for a in apps {
            let head = if a.branch.is_empty() { "HEAD".to_string() } else { format!("refs/heads/{}", a.branch) };
            // a silent Git server must not stall the other apps
            let mut git = crate::cmd::command("git", &["ls-remote", "--", &a.repo, &head]);
            git.kill_on_drop(true);
            let Ok(Ok(o)) = tokio::time::timeout(std::time::Duration::from_secs(30), git.output()).await else { continue };
            if !o.status.success() { continue; }
            let out = String::from_utf8_lossy(&o.stdout);
            let Some(sha) = out.split_whitespace().next().map(|s| s[..7.min(s.len())].to_string()) else { continue };
            if wants_deploy(&a.deploys, &sha, now()) {
                let _ = start_deploy(&store, &a.name, None, &auto_reason(&sha)).await;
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
    ensure_proxy(&s, true).await?;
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

/// How incoming connections can reach this server. `wan` is the router's internet address (from UPnP):
/// a router whose address differs from the public IP sits behind another NAT, so port forwards on it do nothing.
fn nat_kind(local: Option<std::net::IpAddr>, wan: Option<std::net::IpAddr>, public: Option<std::net::IpAddr>) -> &'static str {
    let (Some(local), Some(public)) = (local, public) else { return "unknown" };
    match classify(local) {
        "public" => return "none",
        "cgnat" => return "cgnat",
        _ => {}
    }
    match wan {
        None => "nat_unverified",
        Some(w) if w == public => "nat",
        Some(w) if classify(w) == "private" => "double_nat",
        Some(_) => "cgnat",
    }
}

/// The router's internet address via UPnP (`upnpc -s`); None when the router has UPnP off.
async fn router_wan_ip() -> Option<std::net::IpAddr> {
    let out = tokio::time::timeout(std::time::Duration::from_secs(8), run("upnpc", &["-s"])).await.ok()?.ok()?;
    wan_ip(&out)
}

/// `0.0.0.0` means the router has no internet link of its own (e.g. an access point behind the modem).
fn wan_ip(upnpc: &str) -> Option<std::net::IpAddr> {
    upnpc.lines().find_map(|l| l.trim().strip_prefix("ExternalIPAddress = "))
        .and_then(|ip| ip.trim().parse::<std::net::IpAddr>().ok()).filter(|ip| !ip.is_unspecified())
}

/// True when the router itself holds the server's public IPv4 (no carrier-grade or double NAT).
pub async fn router_has_public_ipv4() -> bool {
    let ((public, _), local, router) = tokio::join!(crate::dns::addresses(), crate::network::local_ip(), router_wan_ip());
    let public = public.and_then(|p| p.parse::<std::net::IpAddr>().ok());
    public.is_some() && (router == public || local.and_then(|l| l.parse().ok()) == public)
}

/// Public IP, NAT/CGNAT detection and per-domain DNS checks.
pub async fn connectivity(State(s): State<Store>) -> Json<Value> {
    let ((public, public6), local, router_ip) = tokio::join!(crate::dns::addresses(), crate::network::local_ip(), router_wan_ip());
    let nat = nat_kind(local.as_deref().and_then(|l| l.parse().ok()), router_ip, public.as_deref().and_then(|p| p.parse().ok()));
    let (domains, auto): (Vec<(String, String, String)>, bool) = {
        let d = s.lock().await;
        let mut all: Vec<(String, String, String)> = d.apps.values().flat_map(|a| a.domains.iter().map(|d| (d.clone(), a.name.clone(), a.dns_choice().to_string()))).collect();
        all.extend(d.load_balancers.values().filter(|l| l.kind == "http").flat_map(|l| l.domains.iter().map(|d| (d.clone(), l.name.clone(), l.dns.clone()))));
        all.extend(crate::catalog::domains().into_iter().map(|(name, dns, domain)| (domain, name, dns)));
        (all, d.dns.updates())
    };
    let mut checks = Vec::new();
    for (d, app, choice) in domains {
        let managed = auto && crate::dns::automatic(&choice);
        let vpn = choice.starts_with("vpn").then(|| crate::network::VPN_SERVER_IP.to_string());
        let (ips, ok, proxied) = if vpn.is_some() { check_domain(&d, &vpn, &None, managed).await } else { check_domain(&d, &public, &public6, managed).await };
        let suggest = if choice.starts_with("vpn") { "vpn" } else if choice.is_empty() { if nat == "cgnat" || public.is_none() { "aaaa" } else { "a" } } else { choice.as_str() };
        let records: Vec<Value> = crate::dns::wanted(suggest, public.as_deref(), public6.as_deref()).into_iter()
            .map(|(t, ip, p)| json!({ "type": t, "value": ip, "proxied": p })).collect();
        checks.push(json!({ "domain": d, "app": app, "resolves_to": ips, "points_here": ok, "proxied": proxied, "auto": managed, "records": records }));
    }
    Json(json!({ "public_ip": public, "public_ipv6": public6, "local_ip": local, "router_ip": router_ip.map(|i| i.to_string()), "nat": nat, "domains": checks }))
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
    fn docker_sizes() {
        assert_eq!(parse_size("12.5MiB / 7.6GiB"), 13107200);
        assert_eq!(parse_size("1.2kB"), 1200);
        assert_eq!(parse_size("0B"), 0);
        assert_eq!(parse_size("2GiB"), 2147483648);
    }

    #[test]
    fn port_hints() {
        // Vite prints the port in bold, inside the URL
        let vite = "  VITE v5.4.0  ready in 300 ms\n  \x1b[32m➜\x1b[39m  Local:   \x1b[36mhttp://localhost:\x1b[1m5173\x1b[22m/\x1b[39m\n";
        let h = port_hint(3000, vite);
        assert!(h.contains("port 5173") && h.contains("localhost only"), "{h}");
        let h = port_hint(3000, "Server listening on 0.0.0.0:8080");
        assert!(h.contains("port 8080") && !h.contains("localhost only"), "{h}");
        let h = port_hint(3000, "listening at http://127.0.0.1:3000");
        assert!(!h.contains("says it listens on port") && h.contains("localhost only"), "{h}");
        assert!(!port_hint(3000, "crashed: missing module").contains("says it"));
    }

    #[tokio::test]
    async fn deploy_log_streams_commands_in_order() {
        let path = std::env::temp_dir().join(format!("tc-log-test-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut log = Log::open(&path).await.unwrap();
        log.line("before").await;
        assert!(log.run("git", &["--version"]).await.is_ok());
        assert!(log.run("git", &["no-such-command"]).await.is_err());
        log.line("after").await;
        let text = std::fs::read_to_string(&path).unwrap();
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s:?} missing from {text:?}"));
        assert!(at("before") < at("$ git --version") && at("$ git --version") < at("git version") && at("git version") < at("after"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn local_sources_are_recognised() {
        let git = |repo: &str| local_source(&App { source: "git".into(), repo: repo.into(), ..Default::default() });
        assert!(git("/root/project") && git("file:///srv/x") && git("srv/x") && git("/srv/a:b"));
        assert!(!git("https://github.com/a/b.git") && !git("git@github.com:a/b.git") && !git("ssh://git@host/x"));
        let archive = |path: &str| local_source(&App { source: "archive".into(), path: path.into(), ..Default::default() });
        assert!(archive("/srv/x.zip") && !archive("https://x.io/a.zip"));
    }

    #[test]
    fn names_and_domains() {
        assert!(valid_app_name("my-api-2"));
        assert!(!valid_app_name("My_App") && !valid_app_name("-x") && !valid_app_name("a b"));
        assert!(valid_domain("app.example.com") && !valid_domain("localhost") && !valid_domain("a..b") && !valid_domain("x.com`)||Host(`y"));
    }

    fn dep(id: u64, status: &str, commit: Option<&str>, reason: &str) -> Deploy {
        Deploy { id: id.to_string(), ts: id, commit: commit.map(Into::into), image: String::new(), status: status.into(), reason: reason.into() }
    }

    #[test]
    fn failed_deploys_never_push_out_the_live_one() {
        let mut d = vec![dep(1, "live", Some("aaaaaaa"), "manual")];
        d.extend((2..40).map(|i| dep(i, "failed", None, "manual")));
        let gone = drop_old(&mut d);
        assert_eq!((d.len(), gone.len()), (KEEP_DEPLOYS, 19));
        assert!(d[0].id == "1" && d.last().unwrap().id == "39" && gone[0] == "2");
    }

    #[test]
    fn auto_deploy_does_not_hammer_a_failing_commit() {
        let mut d = vec![dep(1, "live", Some("aaaaaaa"), "manual")];
        assert!(wants_deploy(&d, "bbbbbbb", 100) && !wants_deploy(&d, "aaaaaaa", 100) && !wants_deploy(&[], "bbbbbbb", 100));
        d.push(dep(100, "failed", None, &auto_reason("bbbbbbb")));
        assert!(!wants_deploy(&d, "bbbbbbb", 160), "not again a minute later");
        assert!(wants_deploy(&d, "bbbbbbb", 100 + 3600) && wants_deploy(&d, "ccccccc", 160));
        d.push(dep(200, "building", None, "manual"));
        assert!(!wants_deploy(&d, "ccccccc", 9999));
    }

    #[test]
    fn only_recent_images_are_kept() {
        let dep = |i: u32, status: &str| Deploy { id: i.to_string(), image: format!("tc-app-w:{i}"), status: status.into(), ..Default::default() };
        let mut d: Vec<Deploy> = (1..=7).map(|i| dep(i, "superseded")).collect();
        d.push(dep(8, "failed"));
        d.push(dep(9, "live"));
        let kept = trim_images(&mut d);
        assert_eq!(kept, ["tc-app-w:9", "tc-app-w:7", "tc-app-w:6", "tc-app-w:5", "tc-app-w:4"]);
        assert!(d[0].image.is_empty() && d[7].image.is_empty() && !d[3].image.is_empty());
        // a deploy that is still building keeps its image
        let mut d = vec![dep(1, "building")];
        assert_eq!(trim_images(&mut d), ["tc-app-w:1"]);
    }

    #[test]
    fn vpn_only_route_lets_in_only_vpn_devices() {
        let open = App { name: "web".into(), port: 3000, domains: vec!["a.io".into()], https: true, ..Default::default() };
        let shut = App { vpn_only: true, ..open.clone() };
        let c = route_config(&shut, &["c1".into(), "c2".into()]);
        let h = &c["http"];
        assert_eq!(h["routers"]["app-web"]["middlewares"], json!(["app-web-vpn"]));
        assert!(h["routers"]["app-web-tls"].is_null()); // no second, open way in
        assert_eq!(h["middlewares"]["app-web-vpn"]["ipAllowList"]["sourceRange"][0], "10.88.0.0/24");
        // with HTTPS: redirect, and the same restriction on port 443
        let safe = route_config(&App { vpn_https: true, ..shut.clone() }, &["c1".into()]);
        assert_eq!(safe["http"]["routers"]["app-web"]["middlewares"], json!(["app-web-vpn", "tc-https@docker"]));
        assert_eq!(safe["http"]["routers"]["app-web-tls"]["middlewares"], json!(["app-web-vpn"]));
        assert_eq!(safe["http"]["routers"]["app-web-tls"]["tls"]["certResolver"], "ledns");
        assert_eq!(App { dns_off: true, ..shut.clone() }.dns_choice(), "vpn-manual");
        // what a save rewrites the live route from
        assert_eq!(route_containers("web", &c), ["c1", "c2"]);
        // a deploy that started before the box was ticked still ends up restricted
        assert!(with_access(&open, &shut).vpn_only);
        assert_eq!((shut.dns_choice(), open.dns_choice()), ("vpn", ""));
        assert!(validate(&App { source: "image".into(), image: "nginx".into(), runtime: "image".into(), domains: vec![], ..shut }).unwrap_err().1.starts_with("VPN only"));
    }

    #[test]
    fn https_route() {
        let a = App { name: "web".into(), port: 3000, domains: vec!["a.io".into()], https: true, health_path: "/up".into(), ..Default::default() };
        let c = route_config(&a, &["c1".into(), "c2".into()]);
        let h = &c["http"];
        assert_eq!(h["routers"]["app-web"]["rule"], "Host(`a.io`)");
        assert_eq!(h["routers"]["app-web"]["middlewares"][0], "tc-https@docker");
        assert_eq!(h["routers"]["app-web-tls"]["tls"]["certResolver"], "le");
        // outranks the same rule on a not-yet-redeployed container, whose default priority is the rule length
        assert_eq!(h["routers"]["app-web"]["priority"], 13);
        assert_eq!(h["routers"]["app-web-tls"]["priority"], 13);
        let lb = &h["services"]["app-web"]["loadBalancer"];
        assert_eq!(lb["servers"][1]["url"], "http://c2:3000");
        assert_eq!(lb["healthCheck"]["path"], "/up");
        let local = route_config(&App { name: "x".into(), port: 80, ..Default::default() }, &["c".into()]);
        assert_eq!(local["http"]["routers"]["app-x"]["rule"], "Host(`x.localhost`)");
        assert!(local["http"]["routers"]["app-x-tls"].is_null() && local["http"]["routers"]["app-x"]["middlewares"].is_null());
        assert!(labels(&a).iter().all(|l| !l.starts_with("traefik.")));
    }

    #[tokio::test]
    async fn ready_needs_a_good_answer() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        async fn serve(status: &'static str) -> u16 {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = l.local_addr().unwrap().port();
            tokio::spawn(async move {
                while let Ok((mut c, _)) = l.accept().await {
                    let _ = c.read(&mut [0u8; 1024]).await;
                    let _ = c.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n").as_bytes()).await;
                }
            });
            port
        }
        assert!(ready("127.0.0.1", serve("200 OK").await, "/up", 5).await);
        let sick = serve("503 Service Unavailable").await;
        assert!(!ready("127.0.0.1", sick, "/up", 1).await);
        assert!(ready("127.0.0.1", sick, "", 5).await); // no health path: an open port is enough
        assert!(!ready("127.0.0.1", 1, "", 1).await);
    }

    #[test]
    fn nat_classes() {
        assert_eq!(classify("100.70.1.1".parse().unwrap()), "cgnat");
        assert_eq!(classify("192.168.1.5".parse().unwrap()), "private");
        assert_eq!(classify("8.8.8.8".parse().unwrap()), "public");
        let ip = |s: &str| Some(s.parse().unwrap());
        assert_eq!(nat_kind(ip("192.168.1.5"), ip("203.0.113.7"), ip("203.0.113.7")), "nat");
        assert_eq!(nat_kind(ip("192.168.1.5"), ip("100.72.4.1"), ip("203.0.113.7")), "cgnat");
        assert_eq!(nat_kind(ip("192.168.1.5"), ip("198.51.100.2"), ip("203.0.113.7")), "cgnat");
        assert_eq!(nat_kind(ip("192.168.1.5"), ip("192.168.0.10"), ip("203.0.113.7")), "double_nat");
        assert_eq!(nat_kind(ip("192.168.1.5"), None, ip("203.0.113.7")), "nat_unverified");
        assert_eq!(nat_kind(ip("203.0.113.7"), None, ip("203.0.113.7")), "none");
        assert_eq!(nat_kind(ip("192.168.1.5"), None, None), "unknown");
        assert_eq!(wan_ip("Found valid IGD : http://192.168.1.1:5000/ctl\nExternalIPAddress = 203.0.113.7\n"), ip("203.0.113.7"));
        assert_eq!(wan_ip("ExternalIPAddress = 0.0.0.0\n"), None);
        assert_eq!(wan_ip("No IGD UPnP Device found on the network !\n"), None);
        assert_eq!(redact("https://u:tok@github.com/a.git"), "https://***@github.com/a.git");
        assert_eq!(redact("git@github.com:a/b.git"), "git@github.com:a/b.git");
        assert_eq!(redact("https://u:p?w@host/a.zip?token=s3"), format!("https://***@host/a.zip?{}", crate::report::MASK));
        assert_eq!(redact("overlay?x"), "overlay?x");
    }

    #[cfg(unix)]
    #[test]
    fn sources_stay_under_srv_and_out_of_app_data() {
        let srv = std::env::temp_dir().canonicalize().unwrap().join(format!("tc-srv-{}", std::process::id()));
        std::fs::create_dir_all(srv.join("site")).unwrap();
        std::fs::create_dir_all(srv.join("apps/exam")).unwrap();
        std::fs::write(srv.join("site/index.html"), "x").unwrap();
        std::os::unix::fs::symlink("/etc", srv.join("out")).unwrap();
        std::os::unix::fs::symlink("apps", srv.join("data")).unwrap();
        let at = |p: &str| srv.join(p).to_string_lossy().into_owned();
        assert_eq!(source_path(&srv, &at("site/.")), Ok(at("site")));
        for p in ["", "out", "out/hostname", "apps", "apps/exam", "data/exam", "missing"] {
            assert!(source_path(&srv, &at(p)).is_err(), "{p}");
        }
        // the copy itself refuses a link that appeared after the check
        std::os::unix::fs::symlink("site", srv.join("swapped")).unwrap();
        std::os::unix::fs::symlink("site/index.html", srv.join("swapped.tar")).unwrap();
        std::fs::create_dir_all(srv.join("to")).unwrap();
        let sh = |script: &str, from: &str, to: &str| std::process::Command::new("sh").args(["-c", script, &at(from), &at(to)]).status().unwrap().success();
        assert!(sh(COPY_FOLDER, "site", "to") && srv.join("to/index.html").exists());
        assert!(sh(COPY_FILE, "site/index.html", "copy"));
        assert!(!sh(COPY_FOLDER, "swapped", "to") && !sh(COPY_FILE, "swapped.tar", "copy2"));
        std::fs::remove_dir_all(&srv).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_cannot_leave_the_project() {
        let root = std::env::temp_dir().join(format!("tc-inside-{}", std::process::id()));
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::os::unix::fs::symlink("/etc", root.join("out")).unwrap();
        std::os::unix::fs::symlink("web", root.join("in")).unwrap();
        assert!(inside(&root, &root.join("")).is_ok() && inside(&root, &root.join("in")).is_ok());
        assert!(inside(&root, &root.join("out")).is_err() && inside(&root, &root.join("out/hostname")).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
