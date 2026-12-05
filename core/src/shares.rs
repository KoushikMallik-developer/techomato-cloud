//! File shares (NFS, SMB) and S3-compatible object storage (Garage).
use crate::cmd::{ApiResult, run};
use crate::store::{Store, random_secret, write_private};
use axum::{Json, extract::{Path, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Write;

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }
fn err(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

// ---------- NFS / SMB shares ----------

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Share {
    pub name: String,
    pub path: String,
    pub read_only: bool,
    pub nfs: bool,
    /// Who may mount over NFS: "*", an IP or a CIDR like 192.168.1.0/24
    pub nfs_clients: String,
    pub smb: bool,
    /// Ubuntu accounts allowed over SMB (each needs an SMB password); empty = guest access
    pub smb_users: Vec<String>,
}

const EXPORTS: &str = "/etc/exports.d/techomato.exports";
const SMB_CONF: &str = "/etc/samba/techomato.conf";

fn validate(s: &Share) -> ApiResult<()> {
    if !crate::apps::valid_app_name(&s.name) { return Err(bad("Name: lowercase letters, digits and dashes")); }
    if !s.path.starts_with('/') || s.path.contains("..") || s.path.contains(char::is_whitespace) || s.path.contains('"') { return Err(bad("Path: an absolute folder without spaces")); }
    if !s.nfs_clients.is_empty() && !s.nfs_clients.chars().all(|c| c.is_ascii_hexdigit() || ".:/*".contains(c)) { return Err(bad("NFS clients: *, an IP or a CIDR")); }
    if s.smb_users.iter().any(|u| !u.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))) { return Err(bad("invalid SMB user")); }
    Ok(())
}

fn render(shares: &[Share]) -> (String, String) {
    let mut exports = String::from("# Managed by Techomato Cloud\n");
    let mut smb = String::from("# Managed by Techomato Cloud\n");
    for s in shares {
        if s.nfs {
            let clients = if s.nfs_clients.is_empty() { "*" } else { &s.nfs_clients };
            exports.push_str(&format!("\"{}\" {clients}({},sync,no_subtree_check)\n", s.path, if s.read_only { "ro" } else { "rw" }));
        }
        if s.smb {
            smb.push_str(&format!("\n[{}]\n   path = {}\n   read only = {}\n   browseable = yes\n", s.name, s.path, if s.read_only { "yes" } else { "no" }));
            if s.smb_users.is_empty() { smb.push_str("   guest ok = yes\n   force user = nobody\n"); }
            else { smb.push_str(&format!("   valid users = {}\n", s.smb_users.join(" "))); }
        }
    }
    (exports, smb)
}

async fn apply(shares: &[Share]) -> ApiResult<()> {
    for s in shares { std::fs::create_dir_all(&s.path).map_err(err)?; }
    let (exports, smb) = render(shares);
    std::fs::create_dir_all("/etc/exports.d").map_err(err)?;
    std::fs::write(EXPORTS, exports).map_err(err)?;
    let _ = run("exportfs", &["-ra"]).await;
    std::fs::write(SMB_CONF, smb).map_err(err)?;
    place_include().map_err(err)?;
    let _ = run("systemctl", &["reload-or-restart", "smbd"]).await;
    Ok(())
}

const SMB_MAIN: &str = "/etc/samba/smb.conf";

/// Our include goes last. Samba reads it in place, so anything after it would belong to our last share.
fn with_include(main: &str) -> String {
    let line = format!("include = {SMB_CONF}");
    let kept: Vec<&str> = main.lines().filter(|l| l.trim() != line).collect();
    format!("{}\n   {line}\n", kept.join("\n").trim_end())
}

/// Writes smb.conf only when the include is missing or misplaced; true when it changed.
fn place_include() -> std::io::Result<bool> {
    let Ok(main) = std::fs::read_to_string(SMB_MAIN) else { return Ok(false) };
    let next = with_include(&main);
    if next == main { return Ok(false); }
    std::fs::write(SMB_MAIN, next)?;
    Ok(true)
}

/// Older versions put the include at the top of [global]; moved at start, only where it already exists.
pub async fn repair_include() {
    let ours = std::fs::read_to_string(SMB_MAIN).is_ok_and(|m| m.contains(SMB_CONF));
    if ours && place_include().unwrap_or(false) { let _ = run("systemctl", &["reload-or-restart", "smbd"]).await; }
}

pub async fn list(State(s): State<Store>) -> Json<Value> {
    let nfs = run("systemctl", &["is-active", "nfs-server"]).await.map(|x| x.trim() == "active").unwrap_or(false);
    let smb = run("systemctl", &["is-active", "smbd"]).await.map(|x| x.trim() == "active").unwrap_or(false);
    let ip = run("hostname", &["-I"]).await.unwrap_or_default().split_whitespace().next().unwrap_or("this-server").to_string();
    Json(json!({ "shares": s.lock().await.shares, "nfs_running": nfs, "smb_running": smb, "server_ip": ip }))
}

pub async fn save(State(s): State<Store>, Json(sh): Json<Share>) -> ApiResult<Json<Value>> {
    validate(&sh)?;
    let all = s.update(|d| { d.shares.retain(|x| x.name != sh.name); d.shares.push(sh.clone()); d.shares.clone() }).await.map_err(err)?;
    apply(&all).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let all = s.update(|d| { d.shares.retain(|x| x.name != name); d.shares.clone() }).await.map_err(err)?;
    apply(&all).await?;
    Ok(Json(json!({ "ok": true })))
}

/// Sets an account's SMB password (Samba keeps its own password database).
pub async fn smb_password(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let (user, pass) = (b["username"].as_str().unwrap_or_default(), b["password"].as_str().unwrap_or_default());
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) { return Err(bad("invalid user")); }
    if pass.len() < 8 || pass.contains('\n') { return Err(bad("Password: at least 8 characters")); }
    let mut child = std::process::Command::new("smbpasswd").args(["-a", "-s", user])
        .stdin(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(err)?;
    child.stdin.take().unwrap().write_all(format!("{pass}\n{pass}\n").as_bytes()).map_err(err)?;
    let out = child.wait_with_output().map_err(err)?;
    if !out.status.success() { return Err(err(String::from_utf8_lossy(&out.stderr))); }
    Ok(Json(json!({ "ok": true })))
}

// ---------- S3-compatible object storage ----------

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ObjectStorage {
    pub enabled: bool,
    pub path: String,
    pub port: u16,
    pub rpc_secret: String,
    pub admin_token: String,
    /// "ipv4", "ipv6", or "both" / "" for the published port
    pub reach: String,
}

const S3: &str = "techomato-s3";
// shortcut: pinned Garage 1.x CLI syntax; re-check commands when moving to 2.x
const S3_IMAGE: &str = "dxflrs/garage:v1.1.0";

async fn garage(args: &[&str]) -> ApiResult<String> {
    let mut a = vec!["exec", S3, "/garage"];
    a.extend_from_slice(args);
    run("docker", &a).await
}

pub async fn s3_status(State(s): State<Store>) -> Json<Value> {
    let cfg = s.lock().await.object_storage.clone();
    let state = run("docker", &["inspect", "-f", "{{.State.Status}}", S3]).await.ok().map(|x| x.trim().to_string());
    let ip = crate::network::local_ip().await.unwrap_or_else(|| "<server-ip>".into());
    let buckets = if state.as_deref() == Some("running") { garage(&["bucket", "list"]).await.unwrap_or_default() } else { String::new() };
    let keys = if state.as_deref() == Some("running") { garage(&["key", "list"]).await.unwrap_or_default() } else { String::new() };
    // table output: first column is the name, skip header lines
    let names = |t: &str| t.lines().skip(1).filter_map(|l| l.split_whitespace().next()).filter(|w| !w.starts_with("==") && !w.eq_ignore_ascii_case("id")).map(String::from).collect::<Vec<_>>();
    let key_names: Vec<String> = keys.lines().skip(1).filter_map(|l| l.split_whitespace().nth(1).map(String::from)).collect();
    let port = if cfg.port == 0 { 3900 } else { cfg.port };
    let ip6 = crate::dns::addresses().await.1.filter(|_| crate::ipv6::includes(&cfg.reach, "ipv6"));
    Json(json!({
        "enabled": cfg.enabled, "path": cfg.path, "port": cfg.port, "state": state, "reach": cfg.reach,
        "endpoint": crate::ipv6::includes(&cfg.reach, "ipv4").then(|| format!("http://{ip}:{port}")),
        "endpoint_ipv6": ip6.map(|ip| format!("http://[{ip}]:{port}")),
        "internal_endpoint": format!("http://{S3}:3900"),
        "buckets": names(&buckets), "keys": key_names, "region": "garage",
    }))
}

pub async fn s3_enable(State(s): State<Store>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let path = b["path"].as_str().filter(|p| !p.is_empty()).unwrap_or("/srv/objects").to_string();
    if !path.starts_with('/') || path.contains("..") || path.contains(char::is_whitespace) { return Err(bad("absolute path required")); }
    let capacity = b["capacity"].as_str().filter(|c| !c.is_empty()).unwrap_or("100G").to_string();
    if !capacity.chars().all(|c| c.is_ascii_alphanumeric()) { return Err(bad("capacity like 500G")); }
    let mut cfg = s.lock().await.object_storage.clone();
    if cfg.rpc_secret.is_empty() {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(err)?;
        cfg.rpc_secret = b.iter().map(|x| format!("{x:02x}")).collect();
        cfg.admin_token = random_secret(32);
    }
    (cfg.enabled, cfg.path, cfg.port) = (true, path.clone(), b["port"].as_u64().map(|p| p as u16).unwrap_or(3900));
    if let Some(x) = b["reach"].as_str() {
        if !crate::ipv6::valid_reach(x) { return Err(bad("Choose IPv4, IPv6 or both")); }
        cfg.reach = x.into();
    }
    create_container(&cfg).await?;
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    // single-node cluster layout, applied once
    let node = garage(&["node", "id", "-q"]).await?.trim().split('@').next().unwrap_or_default().to_string();
    let layout = garage(&["layout", "show"]).await.unwrap_or_default();
    if !layout.contains("dc1") {
        garage(&["layout", "assign", "-z", "dc1", "-c", &capacity, &node]).await?;
        garage(&["layout", "apply", "--version", "1"]).await?;
    }
    s.update(|d| d.object_storage = cfg).await.map_err(err)?;
    Ok(Json(json!({ "ok": true })))
}

/// (Re)creates the Garage container from the saved settings. Buckets and objects live in the data folder on the host,
/// so a deleted container comes back with everything in it.
async fn create_container(cfg: &ObjectStorage) -> ApiResult<()> {
    let path = &cfg.path;
    let toml = format!(r#"metadata_dir = "/var/lib/garage/meta"
data_dir = "/var/lib/garage/data"
db_engine = "lmdb"
replication_factor = 1
rpc_bind_addr = "[::]:3901"
rpc_public_addr = "127.0.0.1:3901"
rpc_secret = "{}"

[s3_api]
s3_region = "garage"
api_bind_addr = "[::]:3900"
root_domain = ".s3.localhost"

[admin]
api_bind_addr = "[::]:3903"
admin_token = "{}"
"#, cfg.rpc_secret, cfg.admin_token);
    write_private(std::path::Path::new("/etc/techomato/garage.toml"), toml.as_bytes()).map_err(err)?;
    let _ = run("docker", &["rm", "-f", S3]).await;
    let _ = run("docker", &["network", "create", crate::apps::NET]).await;
    let (meta, data, port) = (format!("{path}/meta:/var/lib/garage/meta"), format!("{path}/data:/var/lib/garage/data"), crate::ipv6::publish(&cfg.reach, &format!("{}:3900", cfg.port)));
    run("docker", &["run", "-d", "--name", S3, "--restart", "unless-stopped", "--network", crate::apps::NET, "-p", &port,
        "-v", "/etc/techomato/garage.toml:/etc/garage.toml:ro", "-v", &meta, "-v", &data, S3_IMAGE]).await?;
    Ok(())
}

fn check_bucket(n: &str) -> ApiResult<()> {
    if (3..=63).contains(&n.len()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !n.starts_with('-') { Ok(()) } else { Err(bad("Bucket names: 3-63 lowercase letters, digits and dashes")) }
}

pub async fn s3_action(State(s): State<Store>, Path(act): Path<String>) -> ApiResult<Json<Value>> {
    if !["start", "stop", "restart"].contains(&act.as_str()) { return Err((StatusCode::BAD_REQUEST, format!("unknown action: {act}"))); }
    let cfg = s.lock().await.object_storage.clone();
    let exists = run("docker", &["inspect", "-f", "{{.Id}}", S3]).await.is_ok();
    if !exists && act != "stop" {
        if !cfg.enabled || cfg.rpc_secret.is_empty() { return Err(bad("Object storage is not set up yet: turn it on first")); }
        create_container(&cfg).await?;
        return Ok(Json(json!({ "ok": true, "recreated": true })));
    }
    if !exists { return Ok(Json(json!({ "ok": true }))); }
    run("docker", &[act.as_str(), S3]).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn s3_bucket(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let (name, op) = (b["name"].as_str().unwrap_or_default(), b["op"].as_str().unwrap_or("create"));
    check_bucket(name)?;
    match op {
        "create" => { garage(&["bucket", "create", name]).await?; }
        "delete" => { garage(&["bucket", "delete", "--yes", name]).await?; }
        "quota" => {
            let size = b["max_size"].as_str().unwrap_or("none");
            if !size.chars().all(|c| c.is_ascii_alphanumeric()) { return Err(bad("size like 10GiB or none")); }
            garage(&["bucket", "set-quotas", name, "--max-size", size]).await?;
        }
        _ => return Err(bad("unknown operation")),
    }
    Ok(Json(json!({ "ok": true })))
}

/// Creates an access key scoped to one bucket and returns its secret once.
pub async fn s3_key(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let (name, bucket) = (b["name"].as_str().unwrap_or_default(), b["bucket"].as_str().unwrap_or_default());
    if !crate::apps::valid_app_name(name) { return Err(bad("Key name: lowercase letters, digits and dashes")); }
    check_bucket(bucket)?;
    let out = garage(&["key", "create", name]).await?;
    let field = |k: &str| out.lines().find(|l| l.trim_start().starts_with(k)).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string());
    let mut perms = vec!["bucket", "allow", "--read"];
    if !b["read_only"].as_bool().unwrap_or(false) { perms.push("--write"); }
    perms.extend([bucket, "--key", name]);
    garage(&perms).await?;
    Ok(Json(json!({ "access_key": field("Key ID"), "secret_key": field("Secret key"), "bucket": bucket })))
}

pub async fn s3_delete_key(Path(name): Path<String>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&name) { return Err(bad("invalid key")); }
    garage(&["key", "delete", "--yes", &name]).await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samba_include_goes_last() {
        let old = format!("[global]\n   include = {SMB_CONF}\n   map to guest = bad user\n[printers]\n   path = /tmp\n");
        let new = with_include(&old);
        assert_eq!(new, format!("[global]\n   map to guest = bad user\n[printers]\n   path = /tmp\n   include = {SMB_CONF}\n"));
        assert_eq!(with_include(&new), new);
    }

    #[test]
    fn share_configs() {
        let s = Share { name: "media".into(), path: "/srv/media".into(), nfs: true, nfs_clients: "192.168.1.0/24".into(), smb: true, smb_users: vec!["ana".into()], ..Default::default() };
        assert!(validate(&s).is_ok());
        let (e, smb) = render(&[s.clone()]);
        assert!(e.contains("\"/srv/media\" 192.168.1.0/24(rw,sync,no_subtree_check)"));
        assert!(smb.contains("[media]") && smb.contains("valid users = ana"));
        assert!(validate(&Share { path: "/srv/a b".into(), ..s.clone() }).is_err());
        assert!(validate(&Share { nfs_clients: "x;rm".into(), ..s }).is_err());
        assert!(check_bucket("my-data").is_ok() && check_bucket("A").is_err());
    }
}
