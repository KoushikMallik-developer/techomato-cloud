//! Host firewall (ufw over nftables), WireGuard VPN and GNOME Remote Desktop (RDP).
use crate::cmd::{ApiResult, run};
use crate::store::{Store, write_private};
use axum::{Json, extract::{Path, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Write;

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }
fn err(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

// ---------- Firewall ----------

/// Parses `ufw status numbered` lines like `[ 2] 443/tcp   ALLOW IN    Anywhere`.
fn parse_rules(s: &str) -> Vec<Value> {
    s.lines().filter_map(|l| {
        let l = l.trim();
        let rest = l.strip_prefix('[')?;
        let (num, rest) = rest.split_once(']')?;
        let parts: Vec<&str> = rest.split("  ").map(str::trim).filter(|p| !p.is_empty()).collect();
        Some(json!({ "number": num.trim().parse::<u32>().ok()?, "to": parts.first(), "action": parts.get(1), "from": parts.get(2) }))
    }).collect()
}

pub async fn firewall() -> ApiResult<Json<Value>> {
    let out = run("ufw", &["status", "numbered"]).await?;
    let verbose = run("ufw", &["status", "verbose"]).await.unwrap_or_default();
    Ok(Json(json!({
        "active": out.contains("Status: active"),
        "defaults": verbose.lines().find(|l| l.starts_with("Default:")).map(|l| l.trim_start_matches("Default:").trim()),
        "rules": parse_rules(&out),
    })))
}

#[derive(Deserialize)]
pub struct RuleReq { action: String, port: String, proto: Option<String>, from: Option<String>, comment: Option<String> }

pub async fn add_rule(Json(r): Json<RuleReq>) -> ApiResult<Json<Value>> {
    if !["allow", "deny", "reject", "limit"].contains(&r.action.as_str()) { return Err(bad("action must be allow, deny, reject or limit")); }
    if r.port.is_empty() || !r.port.chars().all(|c| c.is_ascii_digit() || c == ':' || c == ',') { return Err(bad("port: a number, range (6000:6100) or list (80,443)")); }
    let proto = r.proto.unwrap_or_default();
    if !["", "tcp", "udp"].contains(&proto.as_str()) { return Err(bad("protocol must be tcp or udp")); }
    let from = r.from.unwrap_or_default();
    if !from.is_empty() && !from.chars().all(|c| c.is_ascii_hexdigit() || ".:/".contains(c)) { return Err(bad("source must be an IP or CIDR")); }
    let comment = r.comment.unwrap_or_default().replace(['\'', '"', '\n'], "");
    let mut args: Vec<String> = vec![r.action.clone()];
    args.extend(["from".into(), if from.is_empty() { "any".into() } else { from }]);
    args.extend(["to".into(), "any".into(), "port".into(), r.port.clone()]);
    // ufw needs a protocol for ranges and lists
    let proto = if proto.is_empty() && (r.port.contains(':') || r.port.contains(',')) { "tcp".to_string() } else { proto };
    if !proto.is_empty() { args.extend(["proto".into(), proto]); }
    if !comment.is_empty() { args.extend(["comment".into(), comment]); }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run("ufw", &refs).await?;
    // the same rule for containers (Docker ports are forwarded, not delivered to the host); ufw has no route limit
    if r.action != "limit" {
        let mut route = vec!["route"];
        route.extend(refs.iter());
        run("ufw", &route).await?;
    }
    Ok(Json(json!({ "ok": true })))
}

/// Docker-published ports bypass ufw's normal (INPUT) rules. techomato-setup hooks ufw into Docker's
/// DOCKER-USER chain, after which internet traffic to a container needs a `route` rule on the
/// container-side port. These keep the ports Techomato publishes on purpose open, and visible in the list.
pub async fn open_docker_port(port: u16, why: &str) {
    let _ = run("ufw", &["route", "allow", "proto", "tcp", "from", "any", "to", "any", "port", &port.to_string(), "comment", why]).await;
}

pub async fn close_docker_port(s: &Store, port: u16) {
    if custom_tcp(&*s.lock().await, port) { return; }
    let _ = run("ufw", &["route", "delete", "allow", "proto", "tcp", "from", "any", "to", "any", "port", &port.to_string()]).await;
}

/// This server's address on its network (the source address of its default route).
/// An IPv6 address needs brackets before ":port" (Endpoint = [2405::1]:51820).
fn endpoint_host(e: &str) -> String {
    if e.contains(':') && !e.starts_with('[') { format!("[{e}]") } else { e.to_string() }
}

pub async fn local_ip() -> Option<String> {
    let route = run("ip", &["-4", "route", "get", "1.1.1.1"]).await.unwrap_or_default();
    route.split_whitespace().skip_while(|w| *w != "src").nth(1).map(String::from)
}

pub async fn delete_rule(Path(n): Path<u32>) -> ApiResult<Json<Value>> {
    run("ufw", &["--force", "delete", &n.to_string()]).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn firewall_toggle(Path(on): Path<String>) -> ApiResult<Json<Value>> {
    if on == "enable" {
        // never lock out remote admin or published apps when switching the firewall on
        for p in ["OpenSSH", "80/tcp", "443/tcp", "3389/tcp", "51820/udp"] { let _ = run("ufw", &["allow", p]).await; }
        for p in [80, 443] { open_docker_port(p, "techomato web").await; }
        run("ufw", &["--force", "enable"]).await?;
    } else {
        run("ufw", &["disable"]).await?;
    }
    Ok(Json(json!({ "ok": true })))
}

// ---------- WireGuard ----------

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct VpnConfig {
    pub private_key: String,
    pub public_key: String,
    /// Public hostname or IP clients connect to.
    pub endpoint: String,
    pub port: u16,
    pub peers: Vec<Peer>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Peer { pub name: String, pub public_key: String, pub ip: String, pub created: u64 }

const VPN_NET: &str = "10.88.0";
const WG_CONF: &str = "/etc/wireguard/wg0.conf";

async fn wg_keypair() -> ApiResult<(String, String)> {
    let private = run("wg", &["genkey"]).await?.trim().to_string();
    let mut child = std::process::Command::new("wg").arg("pubkey")
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().map_err(err)?;
    child.stdin.take().unwrap().write_all(private.as_bytes()).map_err(err)?;
    let out = child.wait_with_output().map_err(err)?;
    Ok((private, String::from_utf8_lossy(&out.stdout).trim().to_string()))
}

async fn apply_vpn(v: &VpnConfig) -> ApiResult<()> {
    let mut conf = format!("# Managed by Techomato Cloud — edits are overwritten\n[Interface]\nAddress = {VPN_NET}.1/24\nListenPort = {}\nPrivateKey = {}\n", v.port, v.private_key);
    for p in &v.peers {
        conf.push_str(&format!("\n# {}\n[Peer]\nPublicKey = {}\nAllowedIPs = {}/32\n", p.name, p.public_key, p.ip));
    }
    write_private(std::path::Path::new(WG_CONF), conf.as_bytes()).map_err(err)?;
    run("systemctl", &["enable", "wg-quick@wg0"]).await?;
    run("systemctl", &["restart", "wg-quick@wg0"]).await?;
    Ok(())
}

pub async fn vpn(State(s): State<Store>) -> Json<Value> {
    let v = s.lock().await.vpn.clone();
    // `wg show wg0 dump`: peer lines are pubkey, psk, endpoint, allowed-ips, latest-handshake, rx, tx, keepalive
    let dump = run("wg", &["show", "wg0", "dump"]).await.unwrap_or_default();
    let peers: Vec<Value> = v.peers.iter().map(|p| {
        let live = dump.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|f| f.first() == Some(&p.public_key.as_str()));
        json!({
            "name": p.name, "ip": p.ip, "created": p.created,
            "endpoint": live.as_ref().and_then(|f| f.get(2)).filter(|e| **e != "(none)"),
            "handshake": live.as_ref().and_then(|f| f.get(4)).and_then(|h| h.parse::<u64>().ok()),
            "rx": live.as_ref().and_then(|f| f.get(5)).and_then(|h| h.parse::<u64>().ok()),
            "tx": live.as_ref().and_then(|f| f.get(6)).and_then(|h| h.parse::<u64>().ok()),
        })
    }).collect();
    Json(json!({ "configured": !v.public_key.is_empty(), "running": !dump.is_empty(), "endpoint": v.endpoint, "port": v.port, "public_key": v.public_key, "peers": peers }))
}

pub async fn vpn_setup(State(s): State<Store>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let endpoint = b["endpoint"].as_str().unwrap_or_default().trim().to_string();
    if endpoint.is_empty() || !endpoint.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c)) { return Err(bad("Endpoint: the public IP or hostname of this server")); }
    let port = b["port"].as_u64().unwrap_or(51820) as u16;
    let mut v = s.lock().await.vpn.clone();
    if v.private_key.is_empty() { (v.private_key, v.public_key) = wg_keypair().await?; }
    (v.endpoint, v.port) = (endpoint, port);
    apply_vpn(&v).await?;
    s.update(|d| d.vpn = v).await.map_err(err)?;
    Ok(Json(json!({ "ok": true })))
}

/// Adds a device and returns its config once (its private key is not stored).
pub async fn vpn_add_peer(State(s): State<Store>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let name = b["name"].as_str().unwrap_or_default().to_string();
    if !crate::apps::valid_app_name(&name) { return Err(bad("Device name: lowercase letters, digits and dashes")); }
    let mut v = s.lock().await.vpn.clone();
    if v.public_key.is_empty() { return Err(bad("Set up the VPN first")); }
    if v.peers.iter().any(|p| p.name == name) { return Err(bad("A device with that name exists")); }
    let host = (2..=254).find(|i| !v.peers.iter().any(|p| p.ip == format!("{VPN_NET}.{i}"))).ok_or(bad("VPN is full"))?;
    let (private, public) = wg_keypair().await?;
    let ip = format!("{VPN_NET}.{host}");
    v.peers.push(Peer { name: name.clone(), public_key: public, ip: ip.clone(), created: crate::store::now() });
    apply_vpn(&v).await?;
    let config = format!(
        "[Interface]\nPrivateKey = {private}\nAddress = {ip}/32\n\n[Peer]\nPublicKey = {}\nEndpoint = {}:{}\nAllowedIPs = {VPN_NET}.0/24\nPersistentKeepalive = 25\n",
        v.public_key, endpoint_host(&v.endpoint), v.port
    );
    s.update(|d| d.vpn = v).await.map_err(err)?;
    Ok(Json(json!({ "config": config, "ip": ip })))
}

pub async fn vpn_remove_peer(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let mut v = s.lock().await.vpn.clone();
    v.peers.retain(|p| p.name != name);
    apply_vpn(&v).await?;
    s.update(|d| d.vpn = v).await.map_err(err)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Remote desktop (GNOME Remote Desktop, system RDP) ----------

const GRD_DIR: &str = "/var/lib/gnome-remote-desktop/.local/share/gnome-remote-desktop";

pub async fn remote_status() -> Json<Value> {
    let status = run("grdctl", &["--system", "status"]).await;
    let active = run("systemctl", &["is-active", "gnome-remote-desktop"]).await.map(|s| s.trim() == "active").unwrap_or(false);
    let text = status.as_ref().map(String::as_str).unwrap_or("");
    let field = |k: &str| text.lines().find(|l| l.trim_start().starts_with(k)).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string());
    Json(json!({
        "available": status.is_ok(),
        "error": status.as_ref().err().map(|e| e.1.clone()),
        "service_active": active,
        "rdp_enabled": field("Status").map(|s| s == "enabled"),
        "port": field("Port"),
        "username": field("Username"),
        "raw": text,
    }))
}

pub async fn remote_enable(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let user = b["username"].as_str().unwrap_or_default();
    let pass = b["password"].as_str().unwrap_or_default();
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') || user.starts_with('-') { return Err(bad("Username: letters, digits, - and _")); }
    if pass.len() < 8 || pass.starts_with('-') { return Err(bad("Password: at least 8 characters")); }
    let (crt, key) = (format!("{GRD_DIR}/tls.crt"), format!("{GRD_DIR}/tls.key"));
    if !std::path::Path::new(&crt).exists() {
        std::fs::create_dir_all(GRD_DIR).map_err(err)?;
        run("openssl", &["req", "-new", "-x509", "-newkey", "rsa:4096", "-days", "3650", "-nodes", "-subj", "/CN=techomato-rdp", "-keyout", &key, "-out", &crt]).await?;
        let _ = run("chown", &["-R", "gnome-remote-desktop:gnome-remote-desktop", "/var/lib/gnome-remote-desktop"]).await;
    }
    run("grdctl", &["--system", "rdp", "set-tls-key", &key]).await?;
    run("grdctl", &["--system", "rdp", "set-tls-cert", &crt]).await?;
    // shortcut: credentials pass through argv (briefly visible to local `ps`); grdctl has no stdin option
    run("grdctl", &["--system", "rdp", "set-credentials", user, pass]).await?;
    run("grdctl", &["--system", "rdp", "enable"]).await?;
    run("systemctl", &["enable", "--now", "gnome-remote-desktop"]).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn remote_disable() -> ApiResult<Json<Value>> {
    run("grdctl", &["--system", "rdp", "disable"]).await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn ipv6_endpoints_get_brackets() {
        assert_eq!(super::endpoint_host("2405:201::1fb0"), "[2405:201::1fb0]");
        assert_eq!(super::endpoint_host("[2405::1]"), "[2405::1]");
        assert_eq!(super::endpoint_host("49.37.2.150"), "49.37.2.150");
        assert_eq!(super::endpoint_host("vpn.example.com"), "vpn.example.com");
    }

    #[test]
    fn custom_ports() {
        let ok = |port, proto: &str| super::check_custom(&super::CustomPort { port, proto: proto.into(), note: String::new() }).is_ok();
        assert!(ok(7882, "udp") && ok(7881, "tcp") && ok(443, "udp"));
        for (port, proto) in [(0, "udp"), (22, "tcp"), (80, "tcp"), (443, "tcp"), (3389, "tcp"), (8082, "tcp"), (51820, "udp"), (7000, "sctp"), (7000, "")] {
            assert!(!ok(port, proto), "{port}/{proto}");
        }
    }

    #[test]
    fn shared_firewall_rules_stay() {
        let mut d = crate::store::Data::default();
        d.custom_ports.push(super::CustomPort { port: 7000, proto: "tcp".into(), note: String::new() });
        d.custom_ports.push(super::CustomPort { port: 7001, proto: "udp".into(), note: String::new() });
        assert!(super::custom_tcp(&d, 7000) && !super::custom_tcp(&d, 7001));
        // a public database's rule names its port inside the container, whatever the host port is
        let db = crate::databases::Database { engine: "postgres".into(), public: true, host_port: 6000, ..Default::default() };
        d.databases.insert("p".into(), db);
        assert!(super::database_needs_route(&d, 5432, "tcp"));
        assert!(!super::database_needs_route(&d, 6000, "tcp") && !super::database_needs_route(&d, 5432, "udp"));
    }

    #[test]
    fn ufw_rules() {
        let out = "Status: active\n\n     To                         Action      From\n     --                         ------      ----\n[ 1] 22/tcp                     ALLOW IN    Anywhere\n[ 2] 443/tcp                    DENY IN     10.0.0.0/8\n";
        let r = super::parse_rules(out);
        assert_eq!(r.len(), 2);
        assert_eq!(r[1]["number"], 2);
        assert_eq!(r[1]["to"], "443/tcp");
        assert_eq!(r[1]["action"], "DENY IN");
        assert_eq!(r[1]["from"], "10.0.0.0/8");
    }

    #[test]
    fn outside_answers() {
        let open: serde_json::Value = serde_json::from_str(r#"{"it2.node.check-host.net":[{"address":"1.1.1.1","time":0.001065}],"us2.node.check-host.net":null}"#).unwrap();
        let closed: serde_json::Value = serde_json::from_str(r#"{"ca1.node.check-host.net":[{"error":"Connection timed out"}]}"#).unwrap();
        assert!(open.as_object().unwrap().values().any(super::probe_reached));
        assert!(!closed.as_object().unwrap().values().any(super::probe_reached));
        assert!(super::mapped("external 203.0.113.7:80 TCP is redirected to internal 192.168.1.5:80 (duration=3600)\n").is_ok());
        let e = super::mapped("AddPortMapping(80, 80, 192.168.1.5) failed with code 725 (OnlyPermanentLeasesSupported)\n").unwrap_err();
        assert!(e.contains("725"));
    }
}

// ---------- Custom ports ----------

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct CustomPort {
    pub port: u16,
    pub proto: String,
    pub note: String,
}

fn check_custom(p: &CustomPort) -> Result<(), String> {
    if !["tcp", "udp"].contains(&p.proto.as_str()) { return Err("Protocol must be TCP or UDP".into()); }
    if p.port == 0 { return Err("Enter a port between 1 and 65535".into()); }
    // removing one of these later would also close SSH, the websites, remote desktop or the VPN
    let reserved: &[u16] = if p.proto == "tcp" { &[22, 80, 443, 3389, 8082] } else { &[51820] };
    if reserved.contains(&p.port) { return Err(format!("Port {}/{} is managed by Techomato already", p.port, p.proto)); }
    Ok(())
}

fn custom_tcp(d: &crate::store::Data, port: u16) -> bool { d.custom_ports.iter().any(|p| p.proto == "tcp" && p.port == port) }

fn database_needs_route(d: &crate::store::Data, port: u16, proto: &str) -> bool {
    proto == "tcp" && d.databases.values().any(|x| crate::databases::publishes(x, port))
}

/// The host rule and, with `route`, the one for Docker-published ports, added or deleted.
async fn custom_rules(p: &CustomPort, delete: bool, route: bool) -> ApiResult<()> {
    let port = p.port.to_string();
    let host = format!("{port}/{}", p.proto);
    let mut a: Vec<&str> = if delete { vec!["delete", "allow", &host] } else { vec!["allow", &host, "comment", "techomato custom"] };
    run("ufw", &a).await?;
    if !route { return Ok(()); }
    a = vec!["route"];
    if delete { a.push("delete"); }
    a.extend(["allow", "proto", &p.proto, "from", "any", "to", "any", "port", &port]);
    if !delete { a.extend(["comment", "techomato custom"]); }
    let done = run("ufw", &a).await.map(|_| ());
    // half added would leave a port open that the list doesn't show
    if done.is_err() && !delete { let _ = run("ufw", &["delete", "allow", &host]).await; }
    done
}

pub async fn custom_ports(State(s): State<Store>) -> Json<Value> {
    Json(json!(s.lock().await.custom_ports))
}

pub async fn add_custom_port(State(s): State<Store>, Json(mut p): Json<CustomPort>) -> ApiResult<Json<Value>> {
    p.note = p.note.chars().filter(|c| !c.is_control()).take(60).collect();
    check_custom(&p).map_err(bad)?;
    let proto = p.proto.to_ascii_uppercase();
    if wanted_ports(&s).await.iter().any(|(n, t, _)| *n == p.port && *t == proto) { return Err(bad(format!("Port {}/{} is already open", p.port, p.proto))); }
    custom_rules(&p, false, true).await?;
    s.update(|d| d.custom_ports.push(p)).await.map_err(err)?;
    if s.lock().await.router_ports { sync_router(&s).await; }
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_custom_port(State(s): State<Store>, Path((proto, port)): Path<(String, u16)>) -> ApiResult<Json<Value>> {
    let found = s.lock().await.custom_ports.iter().find(|p| p.port == port && p.proto == proto).cloned();
    let p = found.ok_or((StatusCode::NOT_FOUND, "no such custom port".to_string()))?;
    s.update(|d| d.custom_ports.retain(|x| !(x.port == port && x.proto == proto))).await.map_err(err)?;
    let upper = proto.to_ascii_uppercase();
    // something else (a database, a balancer) may have started using the port since: leave it open then
    if !wanted_ports(&s).await.iter().any(|(n, t, _)| *n == port && *t == upper) {
        let route = !database_needs_route(&*s.lock().await, port, &proto);
        if let Err(e) = custom_rules(&p, true, route).await {
            // still open: keep it listed so it can be removed again
            s.update(|d| d.custom_ports.push(p)).await.map_err(err)?;
            return Err(e);
        }
        if s.lock().await.router_ports {
            let _ = run("upnpc", &["-d", &port.to_string(), &upper]).await;
            sync_router(&s).await;
        }
    }
    Ok(Json(json!({ "ok": true })))
}

// ---------- Router port forwarding (UPnP) ----------

/// Ports the internet must reach: web, the VPN, TCP load balancers and databases open to other computers.
async fn wanted_ports(s: &Store) -> Vec<(u16, &'static str, &'static str)> {
    let d = s.lock().await;
    let mut p = vec![(80, "TCP", "websites"), (443, "TCP", "websites")];
    if !d.vpn.private_key.is_empty() { p.push((if d.vpn.port == 0 { 51820 } else { d.vpn.port }, "UDP", "VPN")); }
    let lbs: Vec<_> = d.load_balancers.values().cloned().collect();
    p.extend(crate::lb::tcp_ports(&lbs).into_iter().map(|x| (x, "TCP", "load balancer")));
    p.extend(d.databases.values().filter(|x| x.public && x.host_port > 0).map(|x| (x.host_port, "TCP", "database")));
    p.extend(d.custom_ports.iter().map(|x| (x.port, if x.proto == "udp" { "UDP" } else { "TCP" }, "custom")));
    p
}

fn router_status() -> &'static std::sync::Mutex<Vec<Value>> {
    static M: std::sync::OnceLock<std::sync::Mutex<Vec<Value>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

async fn map_port(ip: &str, port: &str, proto: &str, lease: &str) -> Result<(), String> {
    let o = tokio::time::timeout(std::time::Duration::from_secs(10), crate::cmd::command("upnpc", &["-e", "techomato", "-a", ip, port, port, proto, lease]).output()).await
        .map_err(|_| "The router did not answer".to_string())?.map_err(|e| format!("upnpc is not available: {e}"))?;
    mapped(&String::from_utf8_lossy(&o.stdout))
}

fn mapped(upnpc: &str) -> Result<(), String> {
    if upnpc.contains("is redirected to internal") { return Ok(()) }
    Err(upnpc.lines().find(|l| l.contains("failed")).unwrap_or("The router refused (is UPnP on?)").trim().to_string())
}

/// Forwards those ports on the router to this server. Leases last an hour and are renewed every 20 minutes,
/// so a port Techomato stops using closes by itself.
async fn sync_router(s: &Store) -> Vec<Value> {
    let out = match local_ip().await {
        None => vec![json!({ "ok": false, "error": "This server has no network address" })],
        Some(ip) => {
            let mut out = Vec::new();
            for (port, proto, why) in wanted_ports(s).await {
                let p = port.to_string();
                let mut res = map_port(&ip, &p, proto, "3600").await;
                // error 725: the router only accepts permanent mappings
                if res.as_ref().is_err_and(|e| e.contains("725")) { res = map_port(&ip, &p, proto, "0").await; }
                out.push(json!({ "port": port, "protocol": proto, "for": why, "ok": res.is_ok(), "error": res.err() }));
            }
            out
        }
    };
    *router_status().lock().unwrap() = out.clone();
    out
}

pub async fn router_loop(s: Store) {
    loop {
        let on = s.lock().await.router_ports;
        if on { sync_router(&s).await; }
        tokio::time::sleep(std::time::Duration::from_secs(20 * 60)).await;
    }
}

pub async fn router_ports(State(s): State<Store>) -> Json<Value> {
    let on = s.lock().await.router_ports;
    Json(json!({ "enabled": on, "ports": router_status().lock().unwrap().clone() }))
}

pub async fn router_ports_set(State(s): State<Store>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let on = b["enabled"].as_bool().ok_or_else(|| bad("enabled must be true or false"))?;
    s.update(|d| d.router_ports = on).await.map_err(err)?;
    let ports = if on { sync_router(&s).await } else {
        // shortcut: removes the ports in use now; a permanent mapping for a port dropped earlier stays until removed in the router
        for (port, proto, _) in wanted_ports(&s).await { let _ = run("upnpc", &["-d", &port.to_string(), proto]).await; }
        router_status().lock().unwrap().clear();
        vec![]
    };
    Ok(Json(json!({ "enabled": on, "ports": ports })))
}

// ---------- Reachability from the internet ----------

fn last_reachability() -> &'static std::sync::Mutex<Value> {
    static M: std::sync::OnceLock<std::sync::Mutex<Value>> = std::sync::OnceLock::new();
    M.get_or_init(|| std::sync::Mutex::new(Value::Null))
}

/// A check-host.net probe that opened the TCP connection reports its address; failures report an error.
fn probe_reached(n: &Value) -> bool { n.get(0).is_some_and(|r| r.get("address").is_some() && r.get("error").is_none()) }

async fn get_json(url: &str) -> Result<Value, String> {
    let body = run("curl", &["-fsS", "--max-time", "10", "-H", "Accept: application/json", url]).await.map_err(|e| e.1)?;
    serde_json::from_str(&body).map_err(|_| "The check service gave an unexpected answer".to_string())
}

/// Probes in other countries (check-host.net) try a TCP connection to ip:port. Reachable if any of them gets in.
async fn outside_check(ip: std::net::IpAddr, port: u16) -> Result<bool, String> {
    let start = get_json(&format!("https://check-host.net/check-tcp?host={ip}:{port}&max_nodes=3")).await?;
    let id = start["request_id"].as_str().filter(|i| i.chars().all(|c| c.is_ascii_alphanumeric())).ok_or("The check service did not start the test")?.to_string();
    for _ in 0..10 {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let r = get_json(&format!("https://check-host.net/check-result/{id}")).await?;
        let Some(nodes) = r.as_object() else { continue };
        if nodes.values().any(probe_reached) { return Ok(true) }
        // every probe has answered (null = still running)
        if !nodes.is_empty() && nodes.values().all(|n| !n.is_null()) { return Ok(false) }
    }
    Err("The test did not finish in time".into())
}

pub async fn reachability() -> Json<Value> { Json(last_reachability().lock().unwrap().clone()) }

/// Tests every published TCP port from the internet. Sends this server's public IP to check-host.net.
pub async fn reachability_test(State(s): State<Store>) -> ApiResult<Json<Value>> {
    let ip: std::net::IpAddr = run("curl", &["-4", "-fsS", "--max-time", "5", "https://api.ipify.org"]).await
        .ok().and_then(|x| x.trim().parse().ok()).ok_or_else(|| err("Could not find this server's public IP (offline?)"))?;
    let mut jobs = Vec::new();
    for (port, proto, why) in wanted_ports(&s).await {
        jobs.push((port, proto, why, (proto == "TCP").then(|| tokio::spawn(outside_check(ip, port)))));
    }
    let mut ports = Vec::new();
    for (port, proto, why, job) in jobs {
        let (reachable, error) = match job {
            None => (Value::Null, Some("UDP cannot be tested from outside: try it from mobile data".to_string())),
            Some(j) => match j.await.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(ok) => (json!(ok), (!ok).then(|| "No probe could connect".to_string())),
                Err(e) => (Value::Null, Some(e)),
            },
        };
        ports.push(json!({ "port": port, "protocol": proto, "for": why, "reachable": reachable, "error": error }));
    }
    let out = json!({ "ip": ip.to_string(), "ts": crate::store::now(), "ports": ports });
    *last_reachability().lock().unwrap() = out.clone();
    Ok(Json(out))
}
