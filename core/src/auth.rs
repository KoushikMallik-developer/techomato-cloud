//! Who is calling, what they may do, and an audit trail of every change.
//! Identity comes from the Unix socket's peer credentials, so it can't be spoofed by the client.
use crate::store::{Store, data_dir, now};
use axum::{Json, extract::{Path, Request, State}, http::{Method, StatusCode}, middleware::Next, response::{IntoResponse, Response}};
use serde_json::{Value, json};
use std::io::Write;

#[derive(Clone, Debug)]
pub struct Caller { pub uid: Option<u32> }

#[cfg(unix)]
impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, tokio::net::UnixListener>> for Caller {
    fn connect_info(stream: axum::serve::IncomingStream<'_, tokio::net::UnixListener>) -> Self {
        Caller { uid: stream.io().peer_cred().ok().map(|c| c.uid()) }
    }
}

#[cfg(not(unix))]
impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, tokio::net::TcpListener>> for Caller {
    fn connect_info(_: axum::serve::IncomingStream<'_, tokio::net::TcpListener>) -> Self {
        Caller { uid: None } // development only: loopback, treated as admin
    }
}

pub const ROLES: &[&str] = &["admin", "operator", "viewer"];

fn username(uid: u32) -> String {
    std::fs::read_to_string("/etc/passwd").ok()
        .and_then(|p| p.lines().find_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            (f.get(2) == Some(&uid.to_string().as_str())).then(|| f[0].to_string())
        }))
        .unwrap_or_else(|| format!("uid {uid}"))
}

/// root and dev callers are admins; with no users configured yet, every group member is (bootstrap);
/// otherwise unlisted users may only look.
pub fn role(users: &std::collections::BTreeMap<String, String>, uid: Option<u32>, name: &str) -> String {
    match uid {
        None | Some(0) => "admin".into(),
        _ if users.is_empty() => "admin".into(),
        _ => users.get(name).cloned().unwrap_or_else(|| "viewer".into()),
    }
}

/// Paths only admins may change: access control, network exposure, host storage, backup credentials.
fn admin_only(path: &str) -> bool {
    ["/api/users", "/api/firewall", "/api/vpn", "/api/remote-desktop", "/api/storage", "/api/backups", "/api/proxy", "/api/tunnel", "/api/services"]
        .iter().any(|p| path.starts_with(p))
}

pub fn allowed(role: &str, method: &Method, path: &str) -> bool {
    match role {
        "admin" => true,
        "operator" => method == Method::GET || !admin_only(path),
        _ => method == Method::GET && !path.starts_with("/api/audit"),
    }
}

pub async fn middleware(State(store): State<Store>, req: Request, next: Next) -> Response {
    let uid = req.extensions().get::<axum::extract::ConnectInfo<Caller>>().and_then(|c| c.0.uid);
    let name = uid.map(username).unwrap_or_else(|| "developer".into());
    let role = role(&store.lock().await.users, uid, &name);
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    if !allowed(&role, &method, &path) {
        audit(&name, &method, &path, 403);
        return (StatusCode::FORBIDDEN, format!("{name} ({role}) is not allowed to do this. Ask an administrator.")).into_response();
    }
    let mut req = req;
    req.extensions_mut().insert(Identity { name: name.clone(), role });
    let res = next.run(req).await;
    if method != Method::GET {
        audit(&name, &method, &path, res.status().as_u16());
    }
    res
}

#[derive(Clone)]
pub struct Identity { pub name: String, pub role: String }

fn audit(user: &str, method: &Method, path: &str, status: u16) {
    let line = json!({ "ts": now(), "user": user, "method": method.as_str(), "path": path, "status": status });
    let p = data_dir().join("audit.log");
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{line}");
    }
}

pub async fn me(axum::Extension(id): axum::Extension<Identity>) -> Json<Value> {
    Json(json!({ "user": id.name, "role": id.role }))
}

pub async fn audit_log() -> Json<Value> {
    let text = std::fs::read_to_string(data_dir().join("audit.log")).unwrap_or_default();
    let mut lines: Vec<Value> = text.lines().rev().take(500).filter_map(|l| serde_json::from_str(l).ok()).collect();
    lines.shrink_to_fit();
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
        d.users.insert(name.to_string(), role.to_string());
        // never leave the server without an admin
        if !d.users.values().any(|r| r == "admin") { d.users.insert(name.to_string(), "admin".into()); }
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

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
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn roles_and_permissions() {
        let mut users = BTreeMap::new();
        assert_eq!(role(&users, Some(1000), "ana"), "admin"); // bootstrap
        users.insert("ana".to_string(), "operator".to_string());
        assert_eq!(role(&users, Some(1000), "ana"), "operator");
        assert_eq!(role(&users, Some(1001), "bob"), "viewer");
        assert_eq!(role(&users, Some(0), "root"), "admin");

        assert!(allowed("operator", &Method::POST, "/api/apps/web/deploy"));
        assert!(!allowed("operator", &Method::POST, "/api/firewall/enable"));
        assert!(!allowed("operator", &Method::POST, "/api/users"));
        assert!(allowed("viewer", &Method::GET, "/api/apps"));
        assert!(!allowed("viewer", &Method::POST, "/api/apps/web/restart"));
        assert!(!allowed("viewer", &Method::GET, "/api/audit"));
    }
}
