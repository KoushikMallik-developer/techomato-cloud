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
    /// tcp: "ipv4", "ipv6", or "both" / "" for the opened port
    pub reach: String,
    /// http: DNS records for the domains: "a", "aaaa", "both", or "" (managed by hand)
    pub dns: String,
}

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }
fn err(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

fn validate(lb: &LoadBalancer) -> ApiResult<()> {
    if !crate::apps::valid_app_name(&lb.name) { return Err(bad("Name: lowercase letters, digits and dashes")); }
    if lb.backends.is_empty() { return Err(bad("Add at least one backend")); }
    if !crate::ipv6::valid_reach(&lb.reach) { return Err(bad("Choose IPv4, IPv6 or both")); }
    if !["", "a", "aaaa", "both"].contains(&lb.dns.as_str()) { return Err(bad("DNS: a, aaaa, both or by hand")); }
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
    let existing: Vec<LoadBalancer> = s.lock().await.load_balancers.values().cloned().collect();
    if joins_differently(&existing, &lb) {
        return Err(bad(format!("Port {} is shared with another balancer: choose the same IPv4 / IPv6 option, or change it there first", lb.port)));
    }
    let used = tcp_ports(&existing);
    if lb.kind == "tcp" && !used.contains(&lb.port) && std::net::TcpListener::bind(("0.0.0.0", lb.port)).is_err() {
        return Err((StatusCode::CONFLICT, format!("Port {} is already in use — choose another", lb.port)));
    }
    let (before, lbs) = s.update(|d| {
        let before = d.load_balancers.clone();
        d.load_balancers.insert(lb.name.clone(), lb.clone());
        // balancers sharing a port share its published address, so a change applies to all of them
        if lb.kind == "tcp" { for o in d.load_balancers.values_mut().filter(|o| o.kind == "tcp" && o.port == lb.port) { o.reach = lb.reach.clone(); } }
        (before, d.load_balancers.values().cloned().collect::<Vec<_>>())
    }).await.map_err(err)?;
    let old: Vec<LoadBalancer> = before.values().cloned().collect();
    write_all(&lbs).map_err(err)?;
    // new TCP entrypoints need Traefik recreated; HTTP changes are picked up live
    if let Err(e) = crate::apps::ensure_proxy(&s, tcp_publish(&lbs) != tcp_publish(&old)).await {
        // every website goes through Traefik: put the settings that worked back and start it again
        s.update(|d| d.load_balancers = before).await.map_err(err)?;
        write_all(&old).map_err(err)?;
        let _ = crate::apps::ensure_proxy(&s, true).await;
        return Err(e);
    }
    if !lb.dns.is_empty() { let s = s.clone(); tokio::spawn(async move { crate::dns::sync(&s).await }); }
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let (gone, lbs) = s.update(|d| { let gone = d.load_balancers.remove(&name); (gone, d.load_balancers.values().cloned().collect::<Vec<_>>()) })
        .await.map_err(err)?;
    write_all(&lbs).map_err(err)?;
    if let Some(lb) = gone.filter(|l| l.kind == "tcp") {
        if !tcp_ports(&lbs).contains(&lb.port) && ![80, 443].contains(&lb.port) {
            crate::network::close_docker_port(&s, lb.port).await;
            crate::network::close_proxy_port(lb.port).await;
        }
        // recreates Traefik without the port, which also brings it back if that port had stopped it
        crate::apps::ensure_proxy(&s, false).await?;
    }
    Ok(Json(json!({ "ok": true })))
}

/// A balancer new to a shared port may not change who reaches the others without anyone asking for that.
fn joins_differently(existing: &[LoadBalancer], lb: &LoadBalancer) -> bool {
    let on_port = |x: &&LoadBalancer| x.kind == "tcp" && x.port == lb.port;
    lb.kind == "tcp" && !existing.iter().filter(on_port).any(|x| x.name == lb.name)
        && existing.iter().filter(on_port).any(|x| crate::ipv6::publish(&x.reach, "") != crate::ipv6::publish(&lb.reach, ""))
}

/// The Docker `-p` values of the TCP balancers' ports, each limited to its address family.
pub fn tcp_publish(lbs: &[LoadBalancer]) -> Vec<String> {
    tcp_ports(lbs).into_iter().map(|p| {
        let reach = lbs.iter().find(|l| l.kind == "tcp" && l.port == p).map_or("", |l| &l.reach);
        crate::ipv6::publish(reach, &format!("{p}:{p}"))
    }).collect()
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
        let (name, provider) = svc.split_once('@').unwrap_or((svc, ""));
        // apps routed by Core are "app-<name>@file"; before their next deploy they are still "<name>@docker"
        let svc = name.strip_prefix("app-").filter(|_| provider == "file").unwrap_or(name).to_string();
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

type Counts = serde_json::Map<String, Value>;
const TRAFFIC_EVERY: u64 = 10;
/// The last hour of Traefik's request counters, one snapshot every TRAFFIC_EVERY seconds (in memory only).
static TRAFFIC: std::sync::Mutex<std::collections::VecDeque<(u64, Counts)>> = std::sync::Mutex::new(std::collections::VecDeque::new());

pub async fn sample_traffic() {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(TRAFFIC_EVERY)).await;
        let text = crate::cmd::run("curl", &["-fsS", "--max-time", "3", "http://127.0.0.1:8082/metrics"]).await.unwrap_or_default();
        if text.is_empty() { continue; }
        let mut q = TRAFFIC.lock().unwrap();
        if q.len() == (3600 / TRAFFIC_EVERY) as usize { q.pop_front(); }
        q.push_back((crate::store::now(), parse_metrics(&text)));
    }
}

/// Requests and server errors (5xx) per second between snapshots; a Traefik restart (counters drop) counts as 0.
fn rates(snaps: &[(u64, Counts)], svc: &str) -> Vec<Value> {
    let get = |m: &Counts, k: &str| m.get(svc).and_then(|s| s[k].as_f64()).unwrap_or(0.0);
    let total = |m: &Counts| ["2xx", "3xx", "4xx", "5xx"].iter().map(|k| get(m, k)).sum::<f64>();
    snaps.windows(2).map(|w| {
        let ((t0, a), (t1, b)) = (&w[0], &w[1]);
        let dt = t1.saturating_sub(*t0).max(1) as f64;
        json!({ "ts": t1, "rps": (total(b) - total(a)).max(0.0) / dt, "errors": (get(b, "5xx") - get(a, "5xx")).max(0.0) / dt })
    }).collect()
}

/// Requests per second for one app over the last hour.
pub async fn app_traffic(Path(name): Path<String>) -> Json<Value> {
    let snaps: Vec<_> = TRAFFIC.lock().unwrap().iter().cloned().collect();
    Json(json!(rates(&snaps, &name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_rates() {
        let snap = |ts, ok: f64, bad: f64| (ts, parse_metrics(&format!(
            "traefik_service_requests_total{{code=\"200\",service=\"web@docker\"}} {ok}\ntraefik_service_requests_total{{code=\"502\",service=\"web@docker\"}} {bad}\n")));
        let r = rates(&[snap(0, 100.0, 0.0), snap(10, 150.0, 10.0), snap(20, 5.0, 0.0)], "web");
        assert_eq!((r[0]["rps"].as_f64(), r[0]["errors"].as_f64()), (Some(6.0), Some(1.0)));
        assert_eq!(r[1]["rps"].as_f64(), Some(0.0)); // Traefik restarted
        assert!(rates(&[snap(0, 1.0, 0.0), snap(10, 2.0, 0.0)], "other")[0]["rps"].as_f64() == Some(0.0));
    }

    #[test]
    fn app_metrics_join_old_and_new_services() {
        let line = |s: &str| format!("traefik_service_requests_total{{code=\"200\",service=\"{s}\"}} 2\n");
        let m = parse_metrics(&[line("web@docker"), line("app-web@file"), line("lb-api@file"), line("app-lb-api@file")].concat());
        assert_eq!(m["web"]["2xx"], 4.0);
        // an app that happens to be called "lb-api" shares the balancer's graph key; route ids stay distinct
        assert_eq!(m["lb-api"]["2xx"], 4.0);
        assert!(!m.contains_key("app-web"));
    }

    #[test]
    fn tcp_ports_follow_the_choice() {
        let lb = |name: &str, port, reach: &str| super::LoadBalancer { name: name.into(), kind: "tcp".into(), port, reach: reach.into(), backends: vec!["10.0.0.5:1".into()], ..Default::default() };
        assert_eq!(super::tcp_publish(&[lb("a", 5000, ""), lb("b", 6000, "ipv6"), lb("c", 7000, "ipv4")]), ["5000:5000", "[::]:6000:6000", "0.0.0.0:7000:7000"]);
        let there = [lb("a", 5000, "ipv4"), lb("b", 5000, "ipv4")];
        assert!(super::joins_differently(&there, &lb("c", 5000, "")) && !super::joins_differently(&there, &lb("c", 5000, "ipv4")));
        assert!(!super::joins_differently(&there, &lb("a", 5000, "ipv6")));
        assert!(super::validate(&lb("a", 5000, "ipx")).is_err() && super::validate(&lb("a", 5000, "ipv6")).is_ok());
    }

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
