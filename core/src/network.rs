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
    let _ = run("ufw", &["route", "delete", "allow", "proto", "tcp", "from", "any", "to", "any", "port", &port.to_string()]).await;
    // a custom port on the same number keeps its own rule, for the address family it chose
    let custom = custom_tcp(&*s.lock().await, port);
    if let Some(p) = custom { let _ = ufw(&route_rule(&p, false)).await; }
}

/// Opens a port of the web proxy. IPv4 as for any container; over IPv6 to the proxy's own address only, since
/// "port 80 anywhere" would let in every container listening on 80 inside.
pub async fn open_proxy_port(s: &Store, port: u16, why: &str) {
    let p = port.to_string();
    for (from, to) in [("0.0.0.0/0", "any"), ("::/0", crate::ipv6::PROXY6)] {
        let _ = run("ufw", &["route", "allow", "proto", "tcp", "from", from, "to", to, "port", &p, "comment", why]).await;
    }
    // earlier versions allowed it to every container over IPv6 too
    let wanted = { let d = s.lock().await; custom_tcp(&d, port).is_some() || database_needs_route(&d, port, "tcp") };
    if !wanted { let _ = run("ufw", &["route", "delete", "allow", "proto", "tcp", "from", "::/0", "to", "any", "port", &p]).await; }
}

pub async fn close_proxy_port(port: u16) {
    let _ = run("ufw", &["route", "delete", "allow", "proto", "tcp", "from", "::/0", "to", crate::ipv6::PROXY6, "port", &port.to_string()]).await;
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

pub async fn firewall_toggle(State(s): State<Store>, Path(on): Path<String>) -> ApiResult<Json<Value>> {
    if on == "enable" {
        // never lock out remote admin or published apps when switching the firewall on
        for p in ["OpenSSH", "80/tcp", "443/tcp", "51820/udp"] { let _ = run("ufw", &["allow", p]).await; }
        if run("grdctl", &["--system", "status"]).await.is_ok_and(|t| rdp_enabled(&t) == Some(true)) { open_rdp_port().await; }
        for p in [80, 443] { open_proxy_port(&s, p, "techomato web").await; }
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
/// the server's own address inside the tunnel: what a VPN-only app's DNS record points to
pub const VPN_SERVER_IP: &str = "10.88.0.1";
/// every address a VPN device can have
pub const VPN_RANGES: [&str; 2] = ["10.88.0.0/24", "fd88:7463:766e::/64"];
/// private IPv6 range inside the tunnel; a device's address ends in the same number as its IPv4 one
const VPN_NET6: &str = "fd88:7463:766e::";

fn vpn_ip6(ip4: &str) -> String { format!("{VPN_NET6}{:x}", ip4.rsplit('.').next().and_then(|n| n.parse::<u8>().ok()).unwrap_or(0)) }

/// False when the system has IPv6 switched off: wg-quick then cannot add an IPv6 address, and the whole VPN fails to start.
fn ipv6_on() -> bool { std::fs::read_to_string("/proc/sys/net/ipv6/conf/default/disable_ipv6").is_ok_and(|s| s.trim() == "0") }

/// `, <address>/<bits>` for the tunnel's IPv6 side, or nothing without IPv6.
fn also6(six: bool, address: String) -> String { if six { format!(", {address}") } else { String::new() } }

fn server_config(v: &VpnConfig, six: bool) -> String {
    let mut conf = format!("# Managed by Techomato Cloud — edits are overwritten\n[Interface]\nAddress = {VPN_NET}.1/24{}\nListenPort = {}\nPrivateKey = {}\n", also6(six, format!("{VPN_NET6}1/64")), v.port, v.private_key);
    for p in &v.peers {
        conf.push_str(&format!("\n# {}\n[Peer]\nPublicKey = {}\nAllowedIPs = {}/32{}\n", p.name, p.public_key, p.ip, also6(six, format!("{}/128", vpn_ip6(&p.ip)))));
    }
    conf
}

fn peer_config(v: &VpnConfig, private: &str, ip: &str, six: bool) -> String {
    format!("[Interface]\nPrivateKey = {private}\nAddress = {ip}/32{}\n\n[Peer]\nPublicKey = {}\nEndpoint = {}:{}\nAllowedIPs = {VPN_NET}.0/24{}\nPersistentKeepalive = 25\n",
        also6(six, format!("{}/128", vpn_ip6(ip))), v.public_key, endpoint_host(&v.endpoint), v.port, also6(six, format!("{VPN_NET6}/64")))
}
const WG_CONF: &str = "/etc/wireguard/wg0.conf";

/// Before a port is published on the VPN address: the VPN must be set up, and at boot Docker has to start after
/// it, or the container finds no such address and stays down.
pub async fn require_vpn(s: &Store) -> ApiResult<()> {
    if s.lock().await.vpn.public_key.is_empty() { return Err(bad("Set up the VPN first (Network → VPN)")); }
    let dir = std::path::Path::new("/etc/systemd/system/docker.service.d");
    let file = dir.join("techomato-vpn.conf");
    let text = "[Unit]\nWants=wg-quick@wg0.service\nAfter=wg-quick@wg0.service\n";
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text) {
        std::fs::create_dir_all(dir).map_err(err)?;
        std::fs::write(&file, text).map_err(err)?;
        run("systemctl", &["daemon-reload"]).await?;
    }
    Ok(())
}

async fn wg_keypair() -> ApiResult<(String, String)> {
    let private = run("wg", &["genkey"]).await?.trim().to_string();
    let mut child = std::process::Command::new("wg").arg("pubkey")
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().map_err(err)?;
    child.stdin.take().unwrap().write_all(private.as_bytes()).map_err(err)?;
    let out = child.wait_with_output().map_err(err)?;
    Ok((private, String::from_utf8_lossy(&out.stdout).trim().to_string()))
}

/// Changes to devices read the list, make keys, rewrite wg0.conf and save: one at a time, or two adds
/// pick the same address and the second save drops the first device.
fn vpn_change() -> &'static tokio::sync::Mutex<()> { static M: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new(); M.get_or_init(Default::default) }

async fn apply_vpn(v: &VpnConfig) -> ApiResult<()> {
    let conf = server_config(v, ipv6_on());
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
    let _one = vpn_change().lock().await;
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
    let _one = vpn_change().lock().await;
    let mut v = s.lock().await.vpn.clone();
    if v.public_key.is_empty() { return Err(bad("Set up the VPN first")); }
    if v.peers.iter().any(|p| p.name == name) { return Err(bad("A device with that name exists")); }
    let host = (2..=254).find(|i| !v.peers.iter().any(|p| p.ip == format!("{VPN_NET}.{i}"))).ok_or(bad("VPN is full"))?;
    let (private, public) = wg_keypair().await?;
    let ip = format!("{VPN_NET}.{host}");
    v.peers.push(Peer { name: name.clone(), public_key: public, ip: ip.clone(), created: crate::store::now() });
    apply_vpn(&v).await?;
    let config = peer_config(&v, &private, &ip, ipv6_on());
    s.update(|d| d.vpn = v).await.map_err(err)?;
    Ok(Json(json!({ "config": config, "ip": ip })))
}

pub async fn vpn_remove_peer(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let _one = vpn_change().lock().await;
    let mut v = s.lock().await.vpn.clone();
    v.peers.retain(|p| p.name != name);
    apply_vpn(&v).await?;
    s.update(|d| d.vpn = v).await.map_err(err)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Remote desktop (GNOME Remote Desktop, system RDP) ----------

const GRD_DIR: &str = "/var/lib/gnome-remote-desktop/.local/share/gnome-remote-desktop";

/// From `grdctl --system status`; None when it does not say.
fn rdp_enabled(status: &str) -> Option<bool> { status_field(status, "Status").map(|s| s == "enabled") }

fn status_field(status: &str, key: &str) -> Option<String> {
    status.lines().find(|l| l.trim_start().starts_with(key)).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string())
}

/// Whether any firewall rule (`ufw show added`) already speaks about the Remote Desktop port.
fn has_rdp_rule(added: &str) -> bool { added.split_whitespace().any(|w| w == "3389" || w == "3389/tcp") }

/// Opens Remote Desktop's port, unless the admin already has a rule for it (one limited to the LAN must not be widened).
async fn open_rdp_port() {
    if !run("ufw", &["show", "added"]).await.is_ok_and(|a| has_rdp_rule(&a)) { let _ = run("ufw", &["allow", "3389/tcp"]).await; }
}

pub async fn remote_status() -> Json<Value> {
    let status = run("grdctl", &["--system", "status"]).await;
    let active = run("systemctl", &["is-active", "gnome-remote-desktop"]).await.map(|s| s.trim() == "active").unwrap_or(false);
    let text = status.as_ref().map(String::as_str).unwrap_or("");
    let field = |k: &str| status_field(text, k);
    Json(json!({
        "available": status.is_ok(),
        "error": status.as_ref().err().map(|e| e.1.clone()),
        "service_active": active,
        "rdp_enabled": rdp_enabled(text),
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
    open_rdp_port().await;
    Ok(Json(json!({ "ok": true })))
}

pub async fn remote_disable() -> ApiResult<Json<Value>> {
    run("grdctl", &["--system", "rdp", "disable"]).await?;
    // only the plain "anyone" rule; rules the admin wrote stay
    let _ = run("ufw", &["delete", "allow", "3389/tcp"]).await;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn rdp_port_follows_remote_desktop() {
        assert_eq!(super::rdp_enabled("RDP:\n\tStatus: enabled\n\tPort: 3389\n"), Some(true));
        assert_eq!(super::rdp_enabled("RDP:\n\tStatus: disabled\n"), Some(false));
        assert!(super::has_rdp_rule("ufw allow from 192.168.1.0/24 to any port 3389 proto tcp") && super::has_rdp_rule("ufw allow 3389/tcp"));
        assert!(!super::has_rdp_rule("ufw allow 33890/tcp\nufw allow OpenSSH"));
    }

    #[test]
    fn ipv6_endpoints_get_brackets() {
        assert_eq!(super::endpoint_host("2405:201::1fb0"), "[2405:201::1fb0]");
        assert_eq!(super::endpoint_host("[2405::1]"), "[2405::1]");
        assert_eq!(super::endpoint_host("49.37.2.150"), "49.37.2.150");
        assert_eq!(super::endpoint_host("vpn.example.com"), "vpn.example.com");
    }

    #[test]
    fn custom_ports() {
        let ok = |port, proto: &str| super::check_custom(&super::CustomPort { port, proto: proto.into(), ..Default::default() }).is_ok();
        assert!(ok(7882, "udp") && ok(7881, "tcp") && ok(443, "udp"));
        for (port, proto) in [(0, "udp"), (22, "tcp"), (80, "tcp"), (443, "tcp"), (3389, "tcp"), (8082, "tcp"), (51820, "udp"), (7000, "sctp"), (7000, "")] {
            assert!(!ok(port, proto), "{port}/{proto}");
        }
    }

    #[test]
    fn shared_firewall_rules_stay() {
        let mut d = crate::store::Data::default();
        d.custom_ports.push(super::CustomPort { port: 7000, proto: "tcp".into(), ..Default::default() });
        d.custom_ports.push(super::CustomPort { port: 7001, proto: "udp".into(), ..Default::default() });
        assert!(super::custom_tcp(&d, 7000).is_some() && super::custom_tcp(&d, 7001).is_none());
        // a public database's rule names its port inside the container, whatever the host port is
        let db = crate::databases::Database { engine: "postgres".into(), public: true, host_port: 6000, ..Default::default() };
        d.databases.insert("p".into(), db);
        assert!(super::database_needs_route(&d, 5432, "tcp"));
        assert!(!super::database_needs_route(&d, 6000, "tcp") && !super::database_needs_route(&d, 5432, "udp"));
    }

    #[test]
    fn custom_port_per_address_family() {
        let p = |reach: &str| super::CustomPort { port: 7882, proto: "udp".into(), reach: reach.into(), ..Default::default() };
        // "both" must delete rules added before there was a choice
        assert_eq!(super::host_rule(&p(""), true), ["delete", "allow", "7882/udp"]);
        assert_eq!(super::host_rule(&p("ipv4"), true), ["delete", "allow", "proto", "udp", "from", "0.0.0.0/0", "to", "any", "port", "7882"]);
        assert_eq!(super::route_rule(&p("ipv6"), true), ["route", "delete", "allow", "proto", "udp", "from", "::/0", "to", "any", "port", "7882"]);
        assert!(super::check_custom(&p("ipv6")).is_ok() && super::check_custom(&p("ipx")).is_err());

        let mut d = crate::store::Data::default();
        for (port, reach) in [(7001, "ipv4"), (7002, "ipv6"), (7003, "")] {
            d.custom_ports.push(super::CustomPort { port, proto: "tcp".into(), reach: reach.into(), ..Default::default() });
        }
        d.databases.insert("p".into(), crate::databases::Database { engine: "postgres".into(), public: true, host_port: 6000, ..Default::default() });
        d.databases.insert("q".into(), crate::databases::Database { engine: "mysql".into(), public: true, host_port: 6001, reach: "ipv6".into(), ..Default::default() });
        let list = |f| super::ports_for(&d, f).into_iter().map(|w| w.0).collect::<Vec<_>>();
        assert_eq!(list("ipv4"), [80, 443, 6000, 7001, 7003]);
        assert_eq!(list("ipv6"), [80, 443, 6001, 7002, 7003]);
    }

    #[test]
    fn vpn_carries_both_families() {
        let v = super::VpnConfig { endpoint: "2405::1".into(), port: 51820, public_key: "PUB".into(), peers: vec![super::Peer { name: "phone".into(), ip: "10.88.0.12".into(), ..Default::default() }], ..Default::default() };
        assert!(super::server_config(&v, true).contains("AllowedIPs = 10.88.0.12/32, fd88:7463:766e::c/128"));
        let c = super::peer_config(&v, "KEY", "10.88.0.12", true);
        assert!(c.contains("Address = 10.88.0.12/32, fd88:7463:766e::c/128") && c.contains("Endpoint = [2405::1]:51820") && c.contains("fd88:7463:766e::/64"));
        let off = super::server_config(&v, false) + &super::peer_config(&v, "KEY", "10.88.0.12", false);
        assert!(!off.contains("fd88") && off.contains("Address = 10.88.0.1/24\n") && off.contains("AllowedIPs = 10.88.0.0/24\n"));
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
    fn ipv6_outside_answers() {
        let v = |json: &str| super::globalping_verdict(&serde_json::from_str(json).unwrap());
        // one probe getting in is enough, even while others still try
        assert_eq!(v(r#"{"status":"in-progress","results":[{"result":{"status":"in-progress"}},{"result":{"status":"finished","stats":{"rcv":2}}}]}"#), Some(Ok(true)));
        assert_eq!(v(r#"{"status":"in-progress","results":[{"result":{"status":"in-progress"}}]}"#), None);
        assert_eq!(v(r#"{"status":"finished","results":[{"result":{"status":"finished","stats":{"rcv":0,"loss":100}}}]}"#), Some(Ok(false)));
        assert!(matches!(v(r#"{"status":"finished","results":[{"result":{"status":"offline"}}]}"#), Some(Err(_))));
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
    /// "ipv4", "ipv6", or "both" / ""
    pub reach: String,
}

fn check_custom(p: &CustomPort) -> Result<(), String> {
    if !["tcp", "udp"].contains(&p.proto.as_str()) { return Err("Protocol must be TCP or UDP".into()); }
    if p.port == 0 { return Err("Enter a port between 1 and 65535".into()); }
    if !crate::ipv6::valid_reach(&p.reach) { return Err("Choose IPv4, IPv6 or both".into()); }
    // removing one of these later would also close SSH, the websites, remote desktop or the VPN
    let reserved: &[u16] = if p.proto == "tcp" { &[22, 80, 443, 3389, 8082] } else { &[51820] };
    if reserved.contains(&p.port) { return Err(format!("Port {}/{} is managed by Techomato already", p.port, p.proto)); }
    Ok(())
}

fn custom_tcp(d: &crate::store::Data, port: u16) -> Option<CustomPort> { d.custom_ports.iter().find(|p| p.proto == "tcp" && p.port == port).cloned() }

fn database_needs_route(d: &crate::store::Data, port: u16, proto: &str) -> bool {
    proto == "tcp" && d.databases.values().any(|x| crate::databases::publishes(x, port))
}

/// ufw arguments for the rule on the server itself. "Both" keeps the short form, so rules added by earlier versions still match.
fn host_rule(p: &CustomPort, delete: bool) -> Vec<String> {
    let port = p.port.to_string();
    let mut a: Vec<String> = if delete { vec!["delete".into()] } else { vec![] };
    a.push("allow".into());
    match crate::ipv6::source(&p.reach) {
        "any" => a.push(format!("{port}/{}", p.proto)),
        from => a.extend(["proto", &p.proto, "from", from, "to", "any", "port", &port].map(String::from)),
    }
    if !delete { a.extend(["comment".into(), "techomato custom".into()]); }
    a
}

/// The same for Docker-published ports.
fn route_rule(p: &CustomPort, delete: bool) -> Vec<String> {
    let port = p.port.to_string();
    let mut a: Vec<String> = vec!["route".into()];
    if delete { a.push("delete".into()); }
    a.extend(["allow", "proto", &p.proto, "from", crate::ipv6::source(&p.reach), "to", "any", "port", &port].map(String::from));
    if !delete { a.extend(["comment".into(), "techomato custom".into()]); }
    a
}

async fn ufw(args: &[String]) -> ApiResult<()> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run("ufw", &refs).await.map(|_| ())
}

/// The host rule and, with `route`, the one for Docker-published ports, added or deleted.
async fn custom_rules(p: &CustomPort, delete: bool, route: bool) -> ApiResult<()> {
    ufw(&host_rule(p, delete)).await?;
    if !route { return Ok(()); }
    let done = ufw(&route_rule(p, delete)).await;
    // half added would leave a port open that the list doesn't show
    if done.is_err() && !delete { let _ = ufw(&host_rule(p, true)).await; }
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

type Wanted = (u16, &'static str, &'static str);

/// Ports the internet must reach: web, the VPN, TCP load balancers and databases open to other computers.
async fn wanted_ports(s: &Store) -> Vec<Wanted> { ports_of(&*s.lock().await) }

fn ports_of(d: &crate::store::Data) -> Vec<Wanted> {
    let mut p = vec![(80, "TCP", "websites"), (443, "TCP", "websites")];
    if !d.vpn.private_key.is_empty() { p.push((if d.vpn.port == 0 { 51820 } else { d.vpn.port }, "UDP", "VPN")); }
    let lbs: Vec<_> = d.load_balancers.values().cloned().collect();
    p.extend(crate::lb::tcp_ports(&lbs).into_iter().map(|x| (x, "TCP", "load balancer")));
    p.extend(d.databases.values().filter(|x| x.public && x.host_port > 0).map(|x| (x.host_port, "TCP", "database")));
    p.extend(d.custom_ports.iter().map(|x| (x.port, if x.proto == "udp" { "UDP" } else { "TCP" }, "custom")));
    p
}

/// The address family chosen for one of those ports.
fn reach_of<'a>(d: &'a crate::store::Data, (port, proto, why): Wanted) -> &'a str {
    match why {
        "custom" => d.custom_ports.iter().find(|x| x.port == port && x.proto.eq_ignore_ascii_case(proto)).map_or("", |x| &x.reach),
        "database" => d.databases.values().find(|x| x.public && x.host_port == port).map_or("", |x| x.families()),
        "load balancer" => d.load_balancers.values().find(|x| x.kind == "tcp" && x.port == port).map_or("", |x| &x.reach),
        _ => "",
    }
}

/// Ports the router must forward (IPv4), or allow in its IPv6 firewall.
fn ports_for(d: &crate::store::Data, family: &str) -> Vec<Wanted> {
    ports_of(d).into_iter().filter(|w| crate::ipv6::includes(reach_of(d, *w), family)).collect()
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
            let ports = ports_for(&*s.lock().await, "ipv4");
            for (port, proto, why) in ports {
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

/// What the router's IPv6 firewall has to allow: Techomato's own ports and those of installed catalog apps.
fn ipv6_ports(d: &crate::store::Data) -> Vec<Wanted> {
    let apps = crate::catalog::ipv6_open().into_iter().map(|(port, proto)| (port, proto, "app"));
    ports_for(d, "ipv6").into_iter().chain(apps).collect()
}

pub async fn router_ports(State(s): State<Store>) -> Json<Value> {
    let d = s.lock().await;
    let ipv6: Vec<Value> = ipv6_ports(&d).into_iter().map(|(port, proto, why)| json!({ "port": port, "protocol": proto, "for": why })).collect();
    Json(json!({ "enabled": d.router_ports, "ports": router_status().lock().unwrap().clone(), "ipv6": ipv6 }))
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
        // one slow or failed poll is not the answer: ask again
        let Ok(r) = get_json(&format!("https://check-host.net/check-result/{id}")).await else { continue };
        let Some(nodes) = r.as_object() else { continue };
        if nodes.values().any(probe_reached) { return Ok(true) }
        // every probe has answered (null = still running)
        if !nodes.is_empty() && nodes.values().all(|n| !n.is_null()) { return Ok(false) }
    }
    Err("The test did not finish in time".into())
}

/// Globalping's answer once it can be judged: reachable as soon as one probe connects, None while probes still work.
fn globalping_verdict(r: &Value) -> Option<Result<bool, String>> {
    let probes = r["results"].as_array()?;
    if probes.iter().any(|p| p["result"]["stats"]["rcv"].as_u64().is_some_and(|n| n > 0)) { return Some(Ok(true)) }
    if r["status"] != "finished" { return None }
    // a probe that could not run the test says nothing about the port
    Some(if probes.iter().any(|p| p["result"]["status"] == "finished") { Ok(false) } else { Err("No test probe could run the check".into()) })
}

/// The same over IPv6, which check-host.net cannot test: probes of globalping.io try a TCP connection.
async fn outside_check6(ip: std::net::IpAddr, port: u16) -> Result<bool, String> {
    const API: &str = "https://api.globalping.io/v1/measurements";
    let body = json!({ "type": "ping", "target": ip.to_string(), "limit": 3, "measurementOptions": { "protocol": "TCP", "port": port, "packets": 2 } }).to_string();
    let start = run("curl", &["-fsS", "--max-time", "10", "-H", "Content-Type: application/json", "-d", &body, API]).await.map_err(|e| e.1)?;
    let start: Value = serde_json::from_str(&start).map_err(|_| "The check service gave an unexpected answer".to_string())?;
    let id = start["id"].as_str().filter(|i| i.chars().all(|c| c.is_ascii_alphanumeric())).ok_or("The check service did not start the test")?;
    for _ in 0..15 {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        // one slow or failed poll is not the answer: ask again
        let Ok(r) = get_json(&format!("{API}/{id}")).await else { continue };
        if let Some(done) = globalping_verdict(&r) { return done }
    }
    Err("The test did not finish in time".into())
}

pub async fn reachability() -> Json<Value> { Json(last_reachability().lock().unwrap().clone()) }

/// Tries each TCP port of `wanted` at `ip` from the internet; nothing is tried without an address.
async fn test_ports(ip: Option<std::net::IpAddr>, wanted: Vec<Wanted>) -> Vec<Value> {
    let Some(ip) = ip else { return vec![] };
    let mut jobs = Vec::new();
    for (port, proto, why) in wanted {
        let job = (proto == "TCP").then(|| tokio::spawn(async move { if ip.is_ipv6() { outside_check6(ip, port).await } else { outside_check(ip, port).await } }));
        jobs.push((port, proto, why, job));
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
    ports
}

/// Tests every published TCP port from the internet, over IPv4 and IPv6. Sends this server's public addresses to
/// check-host.net (IPv4) and globalping.io (IPv6).
pub async fn reachability_test(State(s): State<Store>) -> ApiResult<Json<Value>> {
    let ip4: Option<std::net::IpAddr> = run("curl", &["-4", "-fsS", "--max-time", "5", "https://api.ipify.org"]).await.ok().and_then(|x| x.trim().parse().ok());
    let ip6: Option<std::net::IpAddr> = crate::dns::addresses().await.1.and_then(|x| x.parse().ok());
    if ip4.is_none() && ip6.is_none() { return Err(err("Could not find this server's public address (offline?)")); }
    let (wanted4, wanted6) = { let d = s.lock().await; (ports_for(&d, "ipv4"), ipv6_ports(&d)) };
    let (ports, ports6) = tokio::join!(test_ports(ip4, wanted4), test_ports(ip6, wanted6));
    let out = json!({ "ip": ip4.map(|x| x.to_string()), "ip6": ip6.map(|x| x.to_string()), "ts": crate::store::now(), "ports": ports, "ports6": ports6 });
    *last_reachability().lock().unwrap() = out.clone();
    Ok(Json(out))
}
