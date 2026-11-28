//! Load balancers to any backends (other servers, VMs, containers) through Traefik's file provider.
use crate::cmd::ApiResult;
use crate::store::Store;
use axum::{Json, extract::{Path, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const DYNAMIC_DIR: &str = "/etc/techomato/traefik";

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct LoadBalancer {
    pub name: String,
    /// "http" (also carries WebSockets) or "tcp"
    pub kind: String,
    /// http: hostnames routed to this balancer
    pub domains: Vec<String>,
    pub https: bool,
    /// tcp: port opened on this server
    pub port: u16,
    /// http: http://10.0.0.5:8080 · tcp: 10.0.0.5:5432
    pub backends: Vec<String>,
    /// http: backends failing this path are taken out of rotation (automatic failover)
    pub health_path: String,
    pub sticky: bool,
    /// http: average requests/second per client IP; 0 = unlimited
    pub rate_limit: u32,
    pub rate_burst: u32,
}

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }

fn validate(lb: &LoadBalancer) -> ApiResult<()> {
    if !crate::apps::valid_app_name(&lb.name) { return Err(bad("Name: lowercase letters, digits and dashes")); }
    if lb.backends.is_empty() { return Err(bad("Add at least one backend")); }
    let ok_char = |c: char| c.is_ascii_alphanumeric() || ".-:/[]_".contains(c);
    match lb.kind.as_str() {
        "http" => {
            if lb.domains.is_empty() { return Err(bad("Add at least one domain")); }
            if lb.domains.iter().any(|d| d.is_empty() || !d.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))) { return Err(bad("Invalid domain")); }
            if lb.backends.iter().any(|b| !(b.starts_with("http://") || b.starts_with("https://")) || !b.chars().all(ok_char)) { return Err(bad("HTTP backends look like http://10.0.0.5:8080")); }
            if !lb.health_path.is_empty() && (!lb.health_path.starts_with('/') || lb.health_path.contains(char::is_whitespace)) { return Err(bad("Health path must start with /")); }
        }
        "tcp" => {
            if lb.port == 0 || [80, 443, 8082].contains(&lb.port) { return Err(bad("Choose a free TCP port (not 80, 443 or 8082)")); }
            if lb.backends.iter().any(|b| !b.contains(':') || b.contains("://") || !b.chars().all(ok_char)) { return Err(bad("TCP backends look like 10.0.0.5:5432")); }
        }
        _ => return Err(bad("Type must be http or tcp")),
    }
    Ok(())
}

/// Traefik dynamic configuration (JSON is valid YAML, which the file provider reads).
fn config(lb: &LoadBalancer) -> Value {
    let id = format!("lb-{}", lb.name);
    if lb.kind == "tcp" {
        return json!({ "tcp": {
            "routers": { &id: { "rule": "HostSNI(`*`)", "entryPoints": [format!("tcp-{}", lb.port)], "service": &id } },
            "services": { &id: { "loadBalancer": { "servers": lb.backends.iter().map(|b| json!({ "address": b })).collect::<Vec<_>>() } } },
        }});
    }
    let rule = lb.domains.iter().map(|d| format!("Host(`{d}`)")).collect::<Vec<_>>().join(" || ");
    let mut mw: Vec<String> = vec![];
    let mut middlewares = serde_json::Map::new();
    if lb.rate_limit > 0 {
        middlewares.insert(format!("{id}-rl"), json!({ "rateLimit": { "average": lb.rate_limit, "burst": lb.rate_burst.max(lb.rate_limit) } }));
        mw.push(format!("{id}-rl"));
    }
    let mut service = json!({ "servers": lb.backends.iter().map(|b| json!({ "url": b })).collect::<Vec<_>>(), "passHostHeader": true });
    if !lb.health_path.is_empty() { service["healthCheck"] = json!({ "path": lb.health_path, "interval": "10s", "timeout": "3s" }); }
    if lb.sticky { service["sticky"] = json!({ "cookie": { "name": format!("{id}-affinity"), "httpOnly": true } }); }
    let mut routers = serde_json::Map::new();
    let mut plain_mw = mw.clone();
    if lb.https { plain_mw.insert(0, "tc-https@docker".into()); }
    routers.insert(id.clone(), json!({ "rule": rule, "entryPoints": ["web"], "service": &id, "middlewares": plain_mw }));
    if lb.https {
        routers.insert(format!("{id}-tls"), json!({ "rule": rule, "entryPoints": ["websecure"], "service": &id, "middlewares": mw, "tls": { "certResolver": "le" } }));
    }
    json!({ "http": { "routers": routers, "services": { &id: { "loadBalancer": service } }, "middlewares": middlewares } })
}

fn write_all(lbs: &[LoadBalancer]) -> std::io::Result<()> {
    std::fs::create_dir_all(DYNAMIC_DIR)?;
    for e in std::fs::read_dir(DYNAMIC_DIR)?.filter_map(|e| e.ok()) {
        if e.file_name().to_string_lossy().starts_with("lb-") { std::fs::remove_file(e.path())?; }
    }
    for lb in lbs {
        std::fs::write(format!("{DYNAMIC_DIR}/lb-{}.yaml", lb.name), serde_json::to_vec_pretty(&config(lb))?)?;
    }
    Ok(())
}

pub fn tcp_ports(lbs: &[LoadBalancer]) -> Vec<u16> {
    let mut p: Vec<u16> = lbs.iter().filter(|l| l.kind == "tcp").map(|l| l.port).collect();
    p.sort();
    p.dedup();
    p
}

pub async fn list(State(s): State<Store>) -> Json<Value> {
    Json(json!(s.lock().await.load_balancers.values().cloned().collect::<Vec<_>>()))
}

pub async fn save(State(s): State<Store>, Json(mut lb): Json<LoadBalancer>) -> ApiResult<Json<Value>> {
    lb.backends.retain(|b| !b.trim().is_empty());
    lb.domains.retain(|d| !d.trim().is_empty());
    validate(&lb)?;
    let (old_ports, lbs) = s.update(|d| {
        let old = tcp_ports(&d.load_balancers.values().cloned().collect::<Vec<_>>());
        d.load_balancers.insert(lb.name.clone(), lb.clone());
        (old, d.load_balancers.values().cloned().collect::<Vec<_>>())
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    write_all(&lbs).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    // new TCP entrypoints need Traefik recreated; HTTP changes are picked up live
    crate::apps::ensure_proxy(&s, tcp_ports(&lbs) != old_ports).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let (gone, lbs) = s.update(|d| { let gone = d.load_balancers.remove(&name); (gone, d.load_balancers.values().cloned().collect::<Vec<_>>()) })
        .await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    write_all(&lbs).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if let Some(lb) = gone.filter(|l| l.kind == "tcp" && !tcp_ports(&lbs).contains(&l.port) && ![80, 443].contains(&l.port)) {
        crate::network::close_docker_port(lb.port).await;
    }
    Ok(Json(json!({ "ok": true })))
}

/// Request counts by status class and open connections per Traefik service (apps and balancers).
pub async fn metrics() -> Json<Value> {
    let text = crate::cmd::run("curl", &["-fsS", "--max-time", "3", "http://127.0.0.1:8082/metrics"]).await.unwrap_or_default();
    Json(json!(parse_metrics(&text)))
}

fn label<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let start = line.find(&format!("{key}=\""))? + key.len() + 2;
    line[start..].split('"').next()
}

fn parse_metrics(text: &str) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let value: f64 = line.rsplit(' ').next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let Some(svc) = label(line, "service") else { continue };
        let svc = svc.split('@').next().unwrap_or(svc).to_string();
        let e = out.entry(svc).or_insert_with(|| json!({ "2xx": 0.0, "3xx": 0.0, "4xx": 0.0, "5xx": 0.0, "open": 0.0 }));
        if line.starts_with("traefik_service_requests_total") {
            if let Some(code) = label(line, "code").and_then(|c| c.chars().next()) {
                let k = format!("{code}xx");
                if let Some(v) = e.get_mut(&k) { *v = json!(v.as_f64().unwrap_or(0.0) + value); }
            }
        } else if line.starts_with("traefik_service_open_connections") {
            e["open"] = json!(e["open"].as_f64().unwrap_or(0.0) + value);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_config() {
        let lb = LoadBalancer { name: "api".into(), kind: "http".into(), domains: vec!["api.x.io".into()], https: true,
            backends: vec!["http://10.0.0.2:80".into(), "http://10.0.0.3:80".into()], health_path: "/up".into(), rate_limit: 50, ..Default::default() };
        assert!(validate(&lb).is_ok());
        let c = config(&lb);
        assert_eq!(c["http"]["services"]["lb-api"]["loadBalancer"]["servers"].as_array().unwrap().len(), 2);
        assert_eq!(c["http"]["services"]["lb-api"]["loadBalancer"]["healthCheck"]["path"], "/up");
        assert_eq!(c["http"]["routers"]["lb-api-tls"]["tls"]["certResolver"], "le");
        assert_eq!(c["http"]["routers"]["lb-api"]["middlewares"][0], "tc-https@docker");
        assert_eq!(c["http"]["middlewares"]["lb-api-rl"]["rateLimit"]["average"], 50);
        let bad = LoadBalancer { backends: vec!["10.0.0.2:80".into()], ..lb };
        assert!(validate(&bad).is_err());
    }

    #[test]
    fn tcp_and_metrics() {
        let lb = LoadBalancer { name: "pg".into(), kind: "tcp".into(), port: 6432, backends: vec!["10.0.0.9:5432".into()], ..Default::default() };
        assert!(validate(&lb).is_ok());
        assert_eq!(config(&lb)["tcp"]["routers"]["lb-pg"]["entryPoints"][0], "tcp-6432");
        let m = parse_metrics("# HELP x\ntraefik_service_requests_total{code=\"200\",method=\"GET\",protocol=\"http\",service=\"web@docker\"} 12\ntraefik_service_requests_total{code=\"502\",method=\"GET\",protocol=\"http\",service=\"web@docker\"} 3\ntraefik_service_open_connections{method=\"GET\",protocol=\"http\",service=\"lb-api@file\"} 4\n");
        assert_eq!(m["web"]["2xx"], 12.0);
        assert_eq!(m["web"]["5xx"], 3.0);
        assert_eq!(m["lb-api"]["open"], 4.0);
    }
}
