//! Who is calling, what they may do, and an audit trail of every change.
//! Local identity comes from the Unix socket's peer credentials (unspoofable); remote callers
//! (VPN-only listener) authenticate with API keys. Optional TOTP step-up guards changes.
use crate::store::{Store, data_dir, now, random_secret};
use axum::{Json, extract::{Path, Request, State}, http::{Method, StatusCode}, middleware::Next, response::{IntoResponse, Response}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct Caller { pub uid: Option<u32>, pub remote: bool }

#[cfg(unix)]
impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, tokio::net::UnixListener>> for Caller {
    fn connect_info(stream: axum::serve::IncomingStream<'_, tokio::net::UnixListener>) -> Self {
        Caller { uid: stream.io().peer_cred().ok().map(|c| c.uid()), remote: false }
    }
}

impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, tokio::net::TcpListener>> for Caller {
    fn connect_info(_: axum::serve::IncomingStream<'_, tokio::net::TcpListener>) -> Self {
        // on Linux TCP is only the VPN remote API; elsewhere it is the loopback dev server
        Caller { uid: None, remote: cfg!(unix) }
    }
}

pub const ROLES: &[&str] = &["admin", "operator", "viewer"];

fn rank(r: &str) -> u8 { match r { "admin" => 3, "operator" => 2, _ => 1 } }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ApiKey { pub name: String, pub role: String, pub hash: String, pub prefix: String, pub created: u64, pub last_used: u64 }

fn username(uid: u32) -> String {
    std::fs::read_to_string("/etc/passwd").ok()
        .and_then(|p| p.lines().find_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            (f.get(2) == Some(&uid.to_string().as_str())).then(|| f[0].to_string())
        }))
        .unwrap_or_else(|| format!("uid {uid}"))
}

/// Linux groups a user belongs to (supplementary, from /etc/group, plus the primary group).
fn linux_groups(user: &str) -> Vec<String> {
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let gid = passwd.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f[0] == user).and_then(|f| f.get(3).map(|g| g.to_string()));
    std::fs::read_to_string("/etc/group").unwrap_or_default().lines().filter_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        let member = f.get(3).is_some_and(|m| m.split(',').any(|u| u == user)) || gid.as_deref() == f.get(2).copied();
        member.then(|| f[0].to_string())
    }).collect()
}

/// root and dev callers are admins; with nobody configured every group member is (bootstrap);
/// otherwise the best of the user's own role and their Linux groups' roles, defaulting to viewer.
pub fn role(users: &BTreeMap<String, String>, groups: &BTreeMap<String, String>, uid: Option<u32>, name: &str, member_of: &[String]) -> String {
    match uid {
        None | Some(0) => "admin".into(),
        _ if users.is_empty() && groups.is_empty() => "admin".into(),
        _ => users.get(name).into_iter().chain(member_of.iter().filter_map(|g| groups.get(g)))
            .max_by_key(|r| rank(r)).cloned().unwrap_or_else(|| "viewer".into()),
    }
}

/// The only changes that skip the unlock window, because they demand a current code themselves.
/// Setting two-factor up again must not be one of them: it would replace the code without knowing it.
fn checks_code_itself(path: &str) -> bool { matches!(path, "/api/mfa/unlock" | "/api/mfa/disable") }

/// Changes only admins may make: access control, network exposure, host storage, system, backups.
fn admin_only(path: &str) -> bool {
    ["/api/users", "/api/groups", "/api/keys", "/api/firewall", "/api/vpn", "/api/remote-desktop", "/api/storage", "/api/shares", "/api/s3",
     "/api/backups", "/api/proxy", "/api/tunnel", "/api/dns", "/api/services", "/api/files", "/api/system", "/api/security", "/api/smtp", "/api/settings", "/api/registries", "/api/router-ports", "/api/reachability", "/api/custom-ports", "/api/ipv6",
     // compose files can mount the host or run privileged: root-equivalent
     "/api/compose"]
        .iter().any(|p| path.starts_with(p))
}

/// Reads that expose secrets or the whole filesystem.
fn admin_reads(path: &str) -> bool {
    ["/api/files", "/api/audit", "/api/keys", "/api/access", "/api/smtp"].iter().any(|p| path.starts_with(p))
}

pub fn allowed(role: &str, method: &Method, path: &str) -> bool {
    match role {
        "admin" => true,
        "operator" => if method == Method::GET { !admin_reads(path) } else { !admin_only(path) },
        // container settings and compose files carry passwords in plain text
        _ => method == Method::GET && !admin_reads(path) && !path.ends_with("/inspect") && !path.starts_with("/api/compose/"),
    }
}

fn sha256_hex(s: &str) -> String { sha2::Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }

// in-memory: MFA unlock windows, pending enrolments and last-seen times for access history
fn unlocked() -> &'static Mutex<HashMap<String, u64>> { static M: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new(); M.get_or_init(Default::default) }
fn pending() -> &'static Mutex<HashMap<String, String>> { static M: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new(); M.get_or_init(Default::default) }
fn seen() -> &'static Mutex<HashMap<String, u64>> { static M: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new(); M.get_or_init(Default::default) }

const MFA_WINDOW: u64 = 15 * 60;

fn deny(status: StatusCode, msg: String) -> Response { (status, msg).into_response() }

pub async fn middleware(State(store): State<Store>, req: Request, next: Next) -> Response {
    let caller = req.extensions().get::<axum::extract::ConnectInfo<Caller>>().map(|c| c.0.clone()).unwrap_or(Caller { uid: None, remote: false });
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    // deploy hooks carry their own per-app token, checked by the handler
    if path.starts_with("/api/hooks/") || path == "/api/health" { return next.run(req).await; }

    let (name, role, via) = if caller.remote {
        let token = req.headers().get("authorization").and_then(|h| h.to_str().ok()).and_then(|h| h.strip_prefix("Bearer ")).unwrap_or_default().to_string();
        let hash = sha256_hex(&token);
        let key = store.lock().await.api_keys.iter().find(|k| !token.is_empty() && k.hash == hash).cloned();
        let Some(key) = key else { return deny(StatusCode::UNAUTHORIZED, "API key required (Authorization: Bearer tc_…)".into()) };
        if now() - key.last_used > 60 {
            let _ = store.update(|d| if let Some(k) = d.api_keys.iter_mut().find(|k| k.hash == hash) { k.last_used = now() }).await;
        }
        (format!("key:{}", key.name), key.role, "api")
    } else {
        let name = caller.uid.map(username).unwrap_or_else(|| "developer".into());
        let d = store.lock().await;
        let member_of = if d.groups.is_empty() { vec![] } else { linux_groups(&name) };
        let r = role(&d.users, &d.groups, caller.uid, &name, &member_of);
        (name, r, "local")
    };
    {
        let mut s = seen().lock().unwrap();
        if now() - s.get(&name).copied().unwrap_or(0) > 1800 { access(&name, via, &role); }
        s.insert(name.clone(), now());
    }
    if !allowed(&role, &method, &path) {
        audit(&name, &method, &path, 403);
        return deny(StatusCode::FORBIDDEN, format!("{name} ({role}) is not allowed to do this. Ask an administrator."));
    }
    let mfa_on = store.lock().await.mfa.contains_key(&name);
    if mfa_on && method != Method::GET && !checks_code_itself(&path) && unlocked().lock().unwrap().get(&name).is_none_or(|t| *t < now()) {
        return deny(StatusCode::UNAUTHORIZED, "mfa_required: enter your authenticator code to make changes".into());
    }
    let telling = method != Method::GET && crate::ops::tells_everything(&store).await;
    let (mut req, target) = if telling { read_target(req).await } else { (req, Target::default()) };
    // looked up first: afterwards the thing may be gone
    let known = if telling { known_name(&store, &path).await } else { None };
    req.extensions_mut().insert(Identity { name: name.clone(), role });
    let mut res = next.run(req).await;
    if method != Method::GET {
        let status = res.status().as_u16();
        audit(&name, &method, &path, status);
        if telling && let Some(change) = change_mail(&name, &method, &path, &target, known, status) {
            let mut error = String::new();
            if status >= 400 {
                let (parts, body) = res.into_parts();
                let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap_or_default();
                error = String::from_utf8_lossy(&bytes).into_owned();
                res = Response::from_parts(parts, axum::body::Body::from(bytes));
            }
            // collecting logs takes a moment: the answer does not wait for it
            tokio::spawn(send_change(store, change, error));
        }
    }
    res
}

/// What a request's body says it acts on. Nothing else of the body is used: it may hold passwords.
#[derive(Default, Debug, PartialEq)]
struct Target { op: Option<String>, name: Option<String>, path: Option<String> }

async fn read_target(req: Request) -> (Request, Target) {
    const MAX: usize = 2 * 1024 * 1024; // axum's own body limit
    let small = req.headers().get("content-length").and_then(|h| h.to_str().ok()?.parse::<usize>().ok()).is_some_and(|n| n <= MAX);
    if !small { return (req, Target::default()); }
    let (parts, body) = req.into_parts();
    let bytes = axum::body::to_bytes(body, MAX).await.unwrap_or_default();
    let target = target_of(&bytes);
    (Request::from_parts(parts, axum::body::Body::from(bytes)), target)
}

fn target_of(body: &[u8]) -> Target {
    let v: Value = serde_json::from_slice(body).unwrap_or_default();
    let word = |k: &str| v[k].as_str().filter(|x| crate::cmd::valid_name(x)).map(String::from);
    let path = v["path"].as_str().filter(|p| p.starts_with('/') && p.len() <= 200 && !p.contains(char::is_control)).map(String::from);
    Target { op: word("op"), name: word("name"), path }
}

/// The name behind the ID in a container's or job's address.
async fn known_name(store: &Store, path: &str) -> Option<String> {
    let parts: Vec<&str> = path.trim_start_matches("/api/").split('/').collect();
    match parts.as_slice() {
        ["tasks", id, ..] => store.lock().await.tasks.iter().find(|t| t.id == *id).map(|t| t.name.clone()),
        ["containers", id, ..] if crate::cmd::valid_name(id) => crate::cmd::run("docker", &["inspect", "-f", "{{.Name}}", id]).await.ok().map(|n| n.trim().trim_start_matches('/').to_string()),
        _ => None,
    }
}

/// Docker's 64-character container and image IDs, cut to the 12 that `docker ps` shows.
fn short_id(part: &str) -> &str {
    let id = part.trim_start_matches("sha256:").trim_start_matches("sha256%3A");
    if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) { &id[..12] } else { part }
}

fn area(first: &str) -> &str {
    match first {
        "apps" => "App", "containers" => "Container", "databases" => "Database", "catalog" => "Catalog app", "compose" => "Compose app",
        "tasks" => "Job", "vms" => "Virtual machine", "services" => "Service", "images" => "Image", "backups" => "Backups", "files" => "Files",
        "lb" => "Load balancer", "shares" => "File share", "s3" => "Object storage", "storage" => "Storage", "firewall" => "Firewall",
        "custom-ports" => "Port", "vpn" => "VPN", "users" => "User", "groups" => "Group", "keys" => "API key", "registries" => "Registry",
        "system" => "System", "smtp" => "Email settings", "dns" => "DNS", "tunnel" => "Tunnel", "proxy" => "Web proxy", other => other,
    }
}

/// The email about one change.
struct Change { status: &'static str, title: String, resource: String, name: String, fields: Vec<(&'static str, String)> }

/// None for requests that change nothing, and for work that sends its own email once it has finished.
fn change_mail(user: &str, method: &Method, path: &str, target: &Target, known: Option<String>, status: u16) -> Option<Change> {
    let parts: Vec<&str> = path.trim_start_matches("/api/").split('/').collect();
    if matches!(parts.as_slice(), ["mfa", "unlock"] | ["smtp", "test"] | ["reachability"] | ["system", "updates", "check"] | ["apps", _, "preview"]) { return None; }
    let ok = status < 400;
    if ok && matches!(parts.as_slice(), ["apps", _, "deploy"] | ["apps", _, "rollback", _] | ["backups", "run"] | ["tasks", _, "run"]) { return None; }
    // these answer before the work is finished
    let background = *method == Method::POST && matches!(parts.as_slice(), ["system", "update" | "rollback" | "repair"] | ["vms", "isos"] | ["vms", _, "migrate"]);
    let kind = area(parts[0]);
    let body_name = target.name.clone().unwrap_or_default();
    let (mut action, name) = match &parts[1..] {
        rest if *method == Method::DELETE => ("delete".to_string(), rest.iter().map(|p| short_id(p)).collect::<Vec<_>>().join(" ")),
        [] => ("save".to_string(), body_name),
        [_] if parts[0] == "catalog" => ("install".to_string(), body_name),
        [verb] => (verb.to_string(), body_name),
        [name, rest @ ..] => (rest.join(" "), short_id(name).to_string()),
    };
    if let Some(op) = &target.op { action = op.clone(); }
    let name = known.unwrap_or(name);
    let title = format!("{}: {action}", format!("{kind} {name}").trim());
    let (status_word, result) = if !ok { ("FAILED", format!("failed (error {status})")) } else if background { ("STARTED", "started; check the app for how it ends".into()) } else { ("SUCCESS", "completed".into()) };
    let label = match parts[0] { "apps" | "catalog" | "compose" => "App name", "tasks" => "Job name", "containers" => "Container name", "databases" => "Database name", "vms" => "Virtual machine", "services" => "Service name", _ => "Name" };
    let template = if parts[0] == "catalog" && parts.len() == 2 { parts[1].to_string() } else { String::new() };
    let fields = vec![
        (label, name.clone()), ("Area", kind.to_string()), ("Action", action), ("Template", template), ("Path", target.path.clone().unwrap_or_default()),
        ("Performed by", user.to_string()), ("Result", result), ("Request", format!("{method} {path}")),
    ];
    Some(Change { status: status_word, title, resource: parts[0].to_string(), name, fields })
}

async fn send_change(store: Store, c: Change, error: String) {
    let mut blocks = crate::report::section("Error", &error);
    if c.status == "FAILED" { blocks += &crate::report::of(&store, &c.resource, &c.name).await; }
    let (subject, body) = crate::report::mail(&store, c.status, &c.title, &c.fields, &blocks).await;
    crate::ops::tell(&store, "", subject, body).await;
}

#[derive(Clone)]
pub struct Identity { pub name: String, pub role: String }

fn access(user: &str, via: &str, role: &str) {
    let line = json!({ "ts": now(), "user": user, "via": via, "role": role });
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("access.log")) {
        let _ = writeln!(f, "{line}");
    }
}

/// The end of a log that only grows: enough for the screen without reading all of it.
/// shortcut: the file itself is never trimmed (these grow slowly with a few users); rotate it if that changes.
fn log_tail(path: &std::path::Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    const MOST: u64 = 512 * 1024;
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(MOST)));
    let mut bytes = Vec::new();
    let _ = f.take(MOST).read_to_end(&mut bytes);
    // the first line may be cut in half; the readers skip lines that are not whole JSON
    String::from_utf8_lossy(&bytes).into_owned()
}

pub async fn access_log() -> Json<Value> {
    let text = log_tail(&data_dir().join("access.log"));
    Json(json!(text.lines().rev().take(300).filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect::<Vec<_>>()))
}

// ---------- TOTP (RFC 6238) ----------

const B32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(5) {
        let mut buf = [0u8; 5];
        buf[..chunk.len()].copy_from_slice(chunk);
        let n = u64::from_be_bytes([0, 0, 0, buf[0], buf[1], buf[2], buf[3], buf[4]]);
        let chars = (chunk.len() * 8).div_ceil(5);
        for i in 0..chars { out.push(B32[((n >> (35 - i * 5)) & 31) as usize] as char); }
    }
    out
}

fn unbase32(s: &str) -> Vec<u8> {
    let (mut bits, mut n, mut out) = (0u64, 0u32, vec![]);
    for c in s.bytes().filter(|c| *c != b'=') {
        let Some(v) = B32.iter().position(|x| *x == c.to_ascii_uppercase()) else { continue };
        bits = (bits << 5) | v as u64;
        n += 5;
        if n >= 8 { out.push((bits >> (n - 8)) as u8); n -= 8; }
    }
    out
}

fn hotp(key: &[u8], counter: u64, digits: u32) -> u32 {
    use hmac::{KeyInit, Mac};
    let mut mac = hmac::Hmac::<sha1::Sha1>::new_from_slice(key).expect("any key length");
    mac.update(&counter.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let o = (h[h.len() - 1] & 0xf) as usize;
    let bin = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]);
    bin % 10u32.pow(digits)
}

/// Accepts the current 30-second step and one either side for clock drift; returns the step that matched.
fn verify_totp(secret: &str, code: &str) -> Option<u64> {
    let c = code.trim().parse::<u32>().ok()?;
    let key = unbase32(secret);
    let step = now() / 30;
    [step - 1, step, step + 1].into_iter().find(|s| hotp(&key, *s, 6) == c)
}

// in-memory: the step of each user's last accepted code, so a code seen once cannot be used again
fn spent() -> &'static Mutex<HashMap<String, u64>> { static M: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new(); M.get_or_init(Default::default) }

// in-memory: wrong MFA codes per user and when the lockout ends
fn failures() -> &'static Mutex<HashMap<String, (u32, u64)>> { static M: OnceLock<Mutex<HashMap<String, (u32, u64)>>> = OnceLock::new(); M.get_or_init(Default::default) }

/// Checks a code for an enabled secret; 5 wrong codes lock the user out for 5 minutes, so codes can't be guessed.
fn check_code(user: &str, secret: &str, code: &str) -> Result<(), (StatusCode, String)> {
    let mut f = failures().lock().unwrap();
    let (count, until) = f.get(user).copied().unwrap_or((0, 0));
    if until > now() { return Err((StatusCode::TOO_MANY_REQUESTS, "Too many wrong codes — wait 5 minutes".into())); }
    if let Some(step) = verify_totp(secret, code) {
        let mut used = spent().lock().unwrap();
        if used.get(user).is_some_and(|last| step <= *last) { return Err((StatusCode::BAD_REQUEST, "That code was already used — wait for the next one".into())); }
        used.insert(user.to_string(), step);
        f.remove(user);
        return Ok(());
    }
    f.insert(user.to_string(), if count + 1 >= 5 { (0, now() + 300) } else { (count + 1, 0) });
    Err((StatusCode::BAD_REQUEST, "Invalid code".into()))
}

fn code_of(b: &Value) -> String { b["code"].as_str().unwrap_or_default().to_string() }
fn ise(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

pub async fn mfa_setup(axum::Extension(id): axum::Extension<Identity>) -> Json<Value> {
    let mut b = [0u8; 20];
    getrandom::fill(&mut b).expect("OS randomness unavailable");
    let secret = base32(&b);
    pending().lock().unwrap().insert(id.name.clone(), secret.clone());
    Json(json!({ "secret": secret, "uri": format!("otpauth://totp/Techomato:{}?secret={secret}&issuer=Techomato", id.name) }))
}

pub async fn mfa_enable(State(s): State<Store>, axum::Extension(id): axum::Extension<Identity>, Json(b): Json<Value>) -> Result<Json<Value>, (StatusCode, String)> {
    let secret = pending().lock().unwrap().get(&id.name).cloned().ok_or((StatusCode::BAD_REQUEST, "start setup first".to_string()))?;
    let Some(step) = verify_totp(&secret, &code_of(&b)) else { return Err((StatusCode::BAD_REQUEST, "That code is not valid — check the time on your phone".into())) };
    spent().lock().unwrap().insert(id.name.clone(), step);
    s.update(|d| d.mfa.insert(id.name.clone(), secret)).await.map_err(ise)?;
    pending().lock().unwrap().remove(&id.name);
    unlocked().lock().unwrap().insert(id.name, now() + MFA_WINDOW);
    Ok(Json(json!({ "ok": true })))
}

pub async fn mfa_unlock(State(s): State<Store>, axum::Extension(id): axum::Extension<Identity>, Json(b): Json<Value>) -> Result<Json<Value>, (StatusCode, String)> {
    let secret = s.lock().await.mfa.get(&id.name).cloned().ok_or((StatusCode::BAD_REQUEST, "MFA is not enabled".to_string()))?;
    check_code(&id.name, &secret, &code_of(&b))?;
    unlocked().lock().unwrap().insert(id.name, now() + MFA_WINDOW);
    Ok(Json(json!({ "ok": true, "minutes": MFA_WINDOW / 60 })))
}

pub async fn mfa_disable(State(s): State<Store>, axum::Extension(id): axum::Extension<Identity>, Json(b): Json<Value>) -> Result<Json<Value>, (StatusCode, String)> {
    let secret = s.lock().await.mfa.get(&id.name).cloned().ok_or((StatusCode::BAD_REQUEST, "MFA is not enabled".to_string()))?;
    check_code(&id.name, &secret, &code_of(&b))?;
    s.update(|d| d.mfa.remove(&id.name)).await.map_err(ise)?;
    Ok(Json(json!({ "ok": true })))
}

/// Admin recovery when someone loses their phone.
pub async fn mfa_reset(State(s): State<Store>, Path(name): Path<String>) -> Result<Json<Value>, (StatusCode, String)> {
    s.update(|d| d.mfa.remove(&name)).await.map_err(ise)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- API keys / service accounts and remote access ----------

/// Remote API is reachable only through the WireGuard VPN, never the public internet.
pub const REMOTE_ADDR: &str = "10.88.0.1:7878";

pub async fn keys(State(s): State<Store>) -> Json<Value> {
    let d = s.lock().await;
    let keys: Vec<Value> = d.api_keys.iter().map(|k| json!({ "name": k.name, "role": k.role, "prefix": k.prefix, "created": k.created, "last_used": k.last_used })).collect();
    Json(json!({ "keys": keys, "remote_api": d.remote_api, "address": REMOTE_ADDR }))
}

pub async fn create_key(State(s): State<Store>, Json(b): Json<Value>) -> Result<Json<Value>, (StatusCode, String)> {
    let (name, role) = (b["name"].as_str().unwrap_or_default().to_string(), b["role"].as_str().unwrap_or("viewer").to_string());
    if !crate::apps::valid_app_name(&name) { return Err((StatusCode::BAD_REQUEST, "Name: lowercase letters, digits and dashes".into())); }
    if !ROLES.contains(&role.as_str()) { return Err((StatusCode::BAD_REQUEST, "invalid role".into())); }
    let key = format!("tc_{}", random_secret(40));
    let k = ApiKey { name: name.clone(), role, hash: sha256_hex(&key), prefix: key[..7].to_string(), created: now(), last_used: 0 };
    s.update(|d| { d.api_keys.retain(|x| x.name != name); d.api_keys.push(k) }).await.map_err(ise)?;
    Ok(Json(json!({ "key": key })))
}

pub async fn delete_key(State(s): State<Store>, Path(name): Path<String>) -> Result<Json<Value>, (StatusCode, String)> {
    s.update(|d| d.api_keys.retain(|k| k.name != name)).await.map_err(ise)?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn set_remote(State(s): State<Store>, Json(b): Json<Value>) -> Result<Json<Value>, (StatusCode, String)> {
    let on = b["enabled"].as_bool().unwrap_or(false);
    s.update(|d| d.remote_api = on).await.map_err(ise)?;
    Ok(Json(json!({ "ok": true })))
}

/// Serves the API on the VPN address while enabled; rebinds when the VPN comes up later.
#[cfg_attr(not(unix), allow(dead_code))]
pub async fn remote_listener(store: Store, app: axum::Router) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        if !store.lock().await.remote_api { continue; }
        let Ok(listener) = tokio::net::TcpListener::bind(REMOTE_ADDR).await else { continue };
        println!("remote API listening on {REMOTE_ADDR} (VPN only)");
        let s = store.clone();
        let stop = async move { while s.lock().await.remote_api { tokio::time::sleep(std::time::Duration::from_secs(5)).await; } };
        let _ = axum::serve(listener, app.clone().into_make_service_with_connect_info::<Caller>()).with_graceful_shutdown(stop).await;
    }
}

pub async fn groups(State(s): State<Store>) -> Json<Value> {
    Json(json!(s.lock().await.groups))
}

/// Maps a Linux group to a role; an empty role removes the mapping.
pub async fn set_group(State(s): State<Store>, Json(b): Json<Value>) -> Result<Json<Value>, (StatusCode, String)> {
    let (g, r) = (b["group"].as_str().unwrap_or_default().to_string(), b["role"].as_str().unwrap_or_default().to_string());
    if g.is_empty() || !g.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) { return Err((StatusCode::BAD_REQUEST, "invalid group".into())); }
    s.update(|d| if ROLES.contains(&r.as_str()) { d.groups.insert(g, r); } else { d.groups.remove(&g); }).await.map_err(ise)?;
    Ok(Json(json!({ "ok": true })))
}

fn audit(user: &str, method: &Method, path: &str, status: u16) {
    let line = json!({ "ts": now(), "user": user, "method": method.as_str(), "path": path, "status": status });
    let p = data_dir().join("audit.log");
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{line}");
    }
}

pub async fn me(State(s): State<Store>, axum::Extension(id): axum::Extension<Identity>) -> Json<Value> {
    let mfa = s.lock().await.mfa.contains_key(&id.name);
    let unlocked = unlocked().lock().unwrap().get(&id.name).is_some_and(|t| *t > now());
    Json(json!({ "user": id.name, "role": id.role, "mfa": mfa, "mfa_unlocked": unlocked }))
}

pub async fn audit_log() -> Json<Value> {
    let text = log_tail(&data_dir().join("audit.log"));
    let lines: Vec<Value> = text.lines().rev().take(500).filter_map(|l| serde_json::from_str(l).ok()).collect();
    Json(json!(lines))
}

pub async fn users(State(s): State<Store>) -> Json<Value> {
    Json(json!({ "users": s.lock().await.users, "roles": ROLES }))
}

pub async fn set_user(State(s): State<Store>, Json(b): Json<Value>) -> Result<Json<Value>, (StatusCode, String)> {
    let (name, role) = (b["username"].as_str().unwrap_or_default(), b["role"].as_str().unwrap_or_default());
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) { return Err((StatusCode::BAD_REQUEST, "invalid username".into())); }
    if !ROLES.contains(&role) { return Err((StatusCode::BAD_REQUEST, "role must be admin, operator or viewer".into())); }
    s.update(|d| {
        let mut next = d.users.clone();
        next.insert(name.to_string(), role.to_string());
        // never leave the server without an admin, and say so instead of quietly changing the request
        if !keeps_admin(&next) {
            let why = if d.users.is_empty() { "Add yourself as admin first: until someone is listed, every member of the techomato group is an admin." }
                else { "Keep at least one administrator: make someone else admin first." };
            return Err((StatusCode::BAD_REQUEST, why.to_string()));
        }
        d.users = next;
        Ok(())
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(Json(json!({ "ok": true })))
}

fn keeps_admin(users: &BTreeMap<String, String>) -> bool { users.values().any(|r| r == "admin") }

pub async fn remove_user(State(s): State<Store>, Path(name): Path<String>) -> Result<Json<Value>, (StatusCode, String)> {
    s.update(|d| {
        let remaining_admin = d.users.iter().any(|(n, r)| n != &name && r == "admin");
        if !remaining_admin && d.users.len() > 1 { return Err((StatusCode::BAD_REQUEST, "keep at least one administrator".to_string())); }
        d.users.remove(&name);
        Ok(())
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_last_admin_cannot_be_demoted() {
        let users = |v: &[(&str, &str)]| v.iter().map(|(n, r)| (n.to_string(), r.to_string())).collect::<std::collections::BTreeMap<_, _>>();
        assert!(!super::keeps_admin(&users(&[("asha", "viewer")])));
        assert!(!super::keeps_admin(&users(&[("ravi", "operator")])));
        assert!(super::keeps_admin(&users(&[("asha", "admin"), ("ravi", "viewer")])));
    }

    #[test]
    fn change_emails() {
        use axum::http::Method;
        let mail = |m: Method, p: &str, body: &str, s: u16| super::change_mail("alice", &m, p, &super::target_of(body.as_bytes()), None, s);
        let title = |m: Method, p: &str, body: &str, s: u16| mail(m, p, body, s).map(|c| format!("{} {}", c.status, c.title)).unwrap();
        assert_eq!(title(Method::POST, "/api/apps/web/restart", "", 200), "SUCCESS App web: restart");
        assert_eq!(title(Method::POST, "/api/catalog/jellyfin", r#"{"name":"tv"}"#, 200), "SUCCESS Catalog app tv: install");
        assert_eq!(title(Method::DELETE, "/api/lb/edge", "", 500), "FAILED Load balancer edge: delete");
        assert_eq!(title(Method::POST, "/api/tasks", r#"{"name":"nightly"}"#, 200), "SUCCESS Job nightly: save");
        assert_eq!(title(Method::POST, "/api/files", r#"{"op":"delete","path":"/srv/my films"}"#, 200), "SUCCESS Files: delete");
        assert_eq!(title(Method::POST, "/api/system/update", "", 200), "STARTED System: update");
        assert_eq!(title(Method::POST, "/api/system/repair", "", 500), "FAILED System: repair");
        let id = "0123456789ab".repeat(6)[..64].to_string();
        assert_eq!(title(Method::POST, &format!("/api/containers/{id}/stop"), "", 200), "SUCCESS Container 0123456789ab: stop");
        assert_eq!(title(Method::DELETE, &format!("/api/images/sha256%3A{id}"), "", 200), "SUCCESS Image 0123456789ab: delete");
        let named = super::change_mail("alice", &Method::DELETE, "/api/tasks/t1", &Default::default(), Some("nightly".into()), 200).unwrap();
        assert_eq!(named.title, "Job nightly: delete");
        let has = |k: &str, v: &str| named.fields.iter().any(|f| f.0 == k && f.1 == v);
        assert!(has("Job name", "nightly") && has("Performed by", "alice") && has("Result", "completed"));
        // a deploy tells its own result later; refusing to start one is told at once
        assert!(mail(Method::POST, "/api/apps/web/deploy", "", 200).is_none());
        assert!(mail(Method::POST, "/api/apps/web/deploy", "", 400).is_some());
        assert!(mail(Method::POST, "/api/smtp/test", "", 200).is_none() && mail(Method::POST, "/api/mfa/unlock", "", 200).is_none());
        assert_eq!(super::target_of(br#"{"password":"s3cret","content":"x","path":"/a\nb"}"#), Default::default());
    }

    use super::*;

    #[test]
    fn two_factor_cannot_be_replaced_without_it() {
        assert!(checks_code_itself("/api/mfa/unlock") && checks_code_itself("/api/mfa/disable"));
        assert!(!checks_code_itself("/api/mfa/setup") && !checks_code_itself("/api/mfa/enable"));
    }

    #[test]
    fn roles_and_permissions() {
        let mut users = BTreeMap::new();
        let mut groups = BTreeMap::new();
        assert_eq!(role(&users, &groups, Some(1000), "ana", &[]), "admin"); // bootstrap
        users.insert("ana".to_string(), "operator".to_string());
        assert_eq!(role(&users, &groups, Some(1000), "ana", &[]), "operator");
        assert_eq!(role(&users, &groups, Some(1001), "bob", &[]), "viewer");
        assert_eq!(role(&users, &groups, Some(0), "root", &[]), "admin");
        groups.insert("devops".to_string(), "admin".to_string());
        assert_eq!(role(&users, &groups, Some(1000), "ana", &["devops".into()]), "admin"); // best of user and group

        assert!(allowed("operator", &Method::POST, "/api/apps/web/deploy"));
        assert!(!allowed("operator", &Method::POST, "/api/firewall/enable"));
        assert!(!allowed("operator", &Method::POST, "/api/users"));
        assert!(!allowed("operator", &Method::GET, "/api/files"));
        assert!(!allowed("operator", &Method::POST, "/api/compose"));
        assert!(allowed("viewer", &Method::GET, "/api/apps"));
        assert!(!allowed("viewer", &Method::POST, "/api/apps/web/restart"));
        assert!(!allowed("viewer", &Method::GET, "/api/audit"));
        assert!(!allowed("viewer", &Method::GET, "/api/keys"));
        assert!(!allowed("viewer", &Method::GET, "/api/containers/db-main/inspect"));
        assert!(!allowed("viewer", &Method::GET, "/api/compose/nextcloud"));
        assert!(!allowed("viewer", &Method::GET, "/api/compose/nextcloud/credentials"));
        assert!(allowed("viewer", &Method::GET, "/api/compose"));
        assert!(allowed("operator", &Method::GET, "/api/containers/db-main/inspect"));
    }

    #[test]
    fn long_logs_are_read_from_the_end() {
        let p = std::env::temp_dir().join(format!("tc-log-{}", std::process::id()));
        std::fs::write(&p, "x".repeat(600 * 1024) + "\nlast\n").unwrap();
        let t = log_tail(&p);
        assert!(t.len() == 512 * 1024 && t.ends_with("\nlast\n"));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn totp() {
        // RFC 4226/6238 test vectors
        assert_eq!(hotp(b"12345678901234567890", 1, 8), 94287082);
        assert_eq!(hotp(b"12345678901234567890", 0, 6), 755224);
        let secret = base32(b"12345678901234567890");
        assert_eq!(secret, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(unbase32(&secret), b"12345678901234567890");
        let code = format!("{:06}", hotp(&unbase32(&secret), now() / 30, 6));
        assert!(verify_totp(&secret, &code).is_some());
        assert!(verify_totp(&secret, "abc").is_none());
        assert!(check_code("once", &secret, &code).is_ok());
        assert!(check_code("once", &secret, &code).unwrap_err().1.contains("already used"));
        // five wrong codes lock out even the right one
        for _ in 0..5 { assert_eq!(check_code("guesser", &secret, "000000").unwrap_err().0, StatusCode::BAD_REQUEST); }
        assert_eq!(check_code("guesser", &secret, &code).unwrap_err().0, StatusCode::TOO_MANY_REQUESTS);
    }
}
