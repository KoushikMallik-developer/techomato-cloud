//! Cloudflare DNS: keeps each app's, load balancer's and catalog service's A / AAAA records pointing at this server's current addresses.
use crate::cmd::{ApiResult, command, run};
use crate::store::Store;
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Mutex, OnceLock};
use tokio::io::AsyncWriteExt;

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct DnsConfig {
    /// Cloudflare API token with Zone → DNS → Edit
    pub token: String,
    /// the user manages records by hand; the token stays for HTTPS certificates over the VPN
    pub auto_off: bool,
}

impl DnsConfig {
    /// Techomato creates and updates records.
    pub fn updates(&self) -> bool { !self.token.is_empty() && !self.auto_off }
}

/// HTTPS over the VPN proves the domain with a DNS record, which needs the token.
pub async fn require_token(s: &Store) -> ApiResult<()> {
    if !s.lock().await.dns.token.is_empty() { return Ok(()); }
    Err((StatusCode::BAD_REQUEST, "HTTPS over the VPN needs a Cloudflare API token: add it under Network → Domains & DNS (automatic record updates can stay off)".into()))
}

/// domain -> result of the last update ("ok" or the reason it failed)
fn status() -> &'static Mutex<BTreeMap<String, String>> { static M: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new(); M.get_or_init(Default::default) }

pub fn synced(domain: &str) -> bool { status().lock().unwrap().get(domain).is_some_and(|s| s == "ok") }

async fn public_ipv4() -> Option<String> {
    run("curl", &["-4", "-fsS", "--max-time", "5", "https://api.ipify.org"]).await.ok().map(|s| s.trim().to_string()).filter(|s| s.parse::<std::net::Ipv4Addr>().is_ok())
}

/// This server's public IPv4 and stable IPv6, remembered for a minute: pages poll every few seconds, the addresses
/// rarely change, and offline every lookup would wait out its timeout.
pub async fn addresses() -> (Option<String>, Option<String>) {
    type Cached = Option<(std::time::Instant, Option<String>, Option<String>)>;
    static C: OnceLock<Mutex<Cached>> = OnceLock::new();
    let c = C.get_or_init(Default::default);
    if let Some((at, v4, v6)) = c.lock().unwrap().clone() && at.elapsed().as_secs() < 60 { return (v4, v6); }
    let (v4, v6) = tokio::join!(public_ipv4(), public_ipv6());
    *c.lock().unwrap() = Some((std::time::Instant::now(), v4.clone(), v6.clone()));
    (v4, v6)
}

/// The server's stable public IPv6 address: on the interface IPv6 traffic leaves through, never a temporary (privacy) one,
/// since those change every few hours.
async fn public_ipv6() -> Option<String> {
    let (route, addrs) = tokio::join!(run("ip", &["-6", "route", "get", "2606:4700:4700::1111"]), run("ip", &["-6", "-o", "addr", "show", "scope", "global"]));
    pick_ipv6(&route.unwrap_or_default(), &addrs.ok()?)
}

fn pick_ipv6(route: &str, addrs: &str) -> Option<String> {
    let dev = route.split_whitespace().skip_while(|w| *w != "dev").nth(1).unwrap_or("");
    let stable: Vec<(&str, &str)> = addrs.lines()
        .filter(|l| !l.contains(" temporary") && !l.contains(" deprecated") && !l.contains(" tentative"))
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let ip = w.iter().position(|x| *x == "inet6").and_then(|i| w.get(i + 1))?.split('/').next()?;
            let public = ip.parse::<std::net::Ipv6Addr>().is_ok_and(|v| (v.segments()[0] & 0xe000) == 0x2000);
            public.then_some((w.get(1).copied().unwrap_or(""), ip))
        }).collect();
    stable.iter().find(|(d, _)| *d == dev).or(stable.first()).map(|(_, ip)| ip.to_string())
}

/// Cloudflare's proxy addresses (cloudflare.com/ips). Also trusted by Traefik and nginx to pass on the visitor's address.
pub const CF_V4: [&str; 15] = ["173.245.48.0/20", "103.21.244.0/22", "103.22.200.0/22", "103.31.4.0/22", "141.101.64.0/18", "108.162.192.0/18",
        "190.93.240.0/20", "188.114.96.0/20", "197.234.240.0/22", "198.41.128.0/17", "162.158.0.0/15", "104.16.0.0/13", "104.24.0.0/14", "172.64.0.0/13", "131.0.72.0/22"];
pub const CF_V6: [&str; 7] = ["2400:cb00::/32", "2606:4700::/32", "2803:f800::/32", "2405:b500::/32", "2405:8100::/32", "2a06:98c0::/29", "2c0f:f248::/32"];

/// A proxied record resolves to Cloudflare's addresses instead of the server.
pub fn is_cloudflare(ip: IpAddr) -> bool {
    let inside = |net: &str| {
        let (base, bits) = net.split_once('/').unwrap();
        let bits: u32 = bits.parse().unwrap();
        match (ip, base.parse::<IpAddr>().unwrap()) {
            (IpAddr::V4(a), IpAddr::V4(b)) => (u32::from(a) ^ u32::from(b)).checked_shr(32 - bits).unwrap_or(0) == 0,
            (IpAddr::V6(a), IpAddr::V6(b)) => (u128::from(a) ^ u128::from(b)).checked_shr(128 - bits).unwrap_or(0) == 0,
            _ => false,
        }
    };
    CF_V4.iter().chain(CF_V6.iter()).any(|n| inside(n))
}

/// "vpn-manual" is a VPN-only app or service whose record its owner keeps.
pub fn automatic(choice: &str) -> bool { !choice.is_empty() && choice != "vpn-manual" }

/// The records a domain needs for the app's choice: (type, address, proxied).
/// AAAA is proxied so visitors who only have IPv4 reach the server through Cloudflare; a lone A record stays "DNS only".
pub fn wanted(choice: &str, v4: Option<&str>, v6: Option<&str>) -> Vec<(&'static str, Option<String>, bool)> {
    match choice {
        "a" => vec![("A", v4.map(String::from), false)],
        "aaaa" => vec![("AAAA", v6.map(String::from), true)],
        "both" => vec![("A", v4.map(String::from), true), ("AAAA", v6.map(String::from), true)],
        "vpn" => vec![("A", Some(crate::network::VPN_SERVER_IP.to_string()), false)],
        _ => vec![],
    }
}

async fn cf(token: &str, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let url = format!("https://api.cloudflare.com/client/v4{path}");
    let mut args = vec!["-sS", "--max-time", "20", "-X", method, "-K", "-", "-H", "Content-Type: application/json"];
    let data = body.map(|b| b.to_string());
    if let Some(d) = &data { args.extend(["--data-binary", d]); }
    args.push(&url);
    // the token goes in on stdin (curl -K -): command lines are visible to every user on the server
    let mut child = command("curl", &args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .spawn().map_err(|e| format!("curl is not available: {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(format!("header = \"Authorization: Bearer {token}\"\n").as_bytes()).await.map_err(|e| e.to_string())?;
    drop(stdin);
    let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| format!("Cloudflare did not answer: {}", String::from_utf8_lossy(&out.stderr).trim()))?;
    if v["success"].as_bool() == Some(true) { Ok(v["result"].clone()) }
    else { Err(v["errors"][0]["message"].as_str().unwrap_or("Cloudflare refused the request").to_string()) }
}

fn valid_token(t: &str) -> bool { !t.is_empty() && t.len() <= 200 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }

async fn zone_id(token: &str, domain: &str) -> Result<String, String> {
    let labels: Vec<&str> = domain.split('.').collect();
    for i in 0..labels.len().saturating_sub(1) {
        let name = labels[i..].join(".");
        let r = cf(token, "GET", &format!("/zones?name={name}"), None).await?;
        if let Some(id) = r[0]["id"].as_str() { return Ok(id.to_string()); }
    }
    Err("this domain is not in the Cloudflare account the token belongs to".into())
}

const MANAGED: &str = "managed by Techomato Cloud";

#[derive(Debug, PartialEq)]
enum Op { Create(&'static str, String, bool), Update(String, &'static str, String, bool), Delete(String) }

/// What to change so `existing` (Cloudflare's records for one name) matches `records`. Only records Techomato created
/// (marked with MANAGED) or that already point at this server (`ours`) are changed or deleted; any other A / AAAA
/// record belongs to something else, so the name is left alone and the reason returned.
fn plan(existing: &[Value], records: &[(&'static str, Option<String>, bool)], ours: &[&str]) -> Result<Vec<Op>, String> {
    if existing.iter().any(|r| r["type"] == "CNAME") {
        return Err("a CNAME record (for example from a Cloudflare Tunnel) already uses this name: delete it in Cloudflare first".into());
    }
    let id = |r: &Value| r["id"].as_str().unwrap_or("").to_string();
    let mine = |r: &Value| r["comment"].as_str().is_some_and(|c| c.contains(MANAGED)) || r["content"].as_str().is_some_and(|c| ours.contains(&c));
    if let Some(r) = existing.iter().find(|r| (r["type"] == "A" || r["type"] == "AAAA") && !mine(r)) {
        return Err(format!("its {} record points to {}, which is not this server. Delete that record in Cloudflare if this app should take over the name",
            r["type"].as_str().unwrap_or(""), r["content"].as_str().unwrap_or("")));
    }
    let mut ops = Vec::new();
    for kind in ["A", "AAAA"] {
        let have: Vec<&Value> = existing.iter().filter(|r| r["type"] == kind).collect();
        match records.iter().find(|r| r.0 == kind) {
            Some((_, None, _)) => return Err(format!("this server has no public {} address", if kind == "A" { "IPv4" } else { "IPv6" })),
            Some((_, Some(ip), proxied)) => {
                match have.first() {
                    Some(r) if r["content"] == ip.as_str() && r["proxied"] == *proxied && r["comment"] == MANAGED => {}
                    Some(r) => ops.push(Op::Update(id(r), kind, ip.clone(), *proxied)),
                    None => ops.push(Op::Create(kind, ip.clone(), *proxied)),
                }
                // a second record of the same type would send some visitors to an old address
                ops.extend(have.iter().skip(1).map(|r| Op::Delete(id(r))));
            }
            // the other family left behind would send some visitors to an old address
            None => ops.extend(have.iter().map(|r| Op::Delete(id(r)))),
        }
    }
    Ok(ops)
}

async fn sync_domain(token: &str, domain: &str, records: &[(&'static str, Option<String>, bool)], ours: &[&str]) -> Result<(), String> {
    let zone = zone_id(token, domain).await?;
    let existing = cf(token, "GET", &format!("/zones/{zone}/dns_records?name={domain}"), None).await?;
    let body = |kind: &str, ip: &str, proxied: bool| json!({ "type": kind, "name": domain, "content": ip, "proxied": proxied, "ttl": 1, "comment": MANAGED });
    for op in plan(existing.as_array().map(Vec::as_slice).unwrap_or_default(), records, ours)? {
        match op {
            Op::Create(kind, ip, p) => cf(token, "POST", &format!("/zones/{zone}/dns_records"), Some(body(kind, &ip, p))).await?,
            Op::Update(id, kind, ip, p) => cf(token, "PATCH", &format!("/zones/{zone}/dns_records/{id}"), Some(body(kind, &ip, p))).await?,
            Op::Delete(id) => cf(token, "DELETE", &format!("/zones/{zone}/dns_records/{id}"), None).await?,
        };
    }
    Ok(())
}
/// Brings every app's records in line with this server's current addresses.
pub async fn sync(store: &Store) {
    // one at a time: the timer, an app save and "Update now" would otherwise both create a missing record
    static RUN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = RUN.lock().await;
    let (token, apps) = {
        let d = store.lock().await;
        let mut all: Vec<(String, Vec<String>)> = d.apps.values().map(|a| (a.dns_choice().to_string(), a.domains.clone())).collect();
        all.extend(d.load_balancers.values().filter(|l| l.kind == "http").map(|l| (l.dns.clone(), l.domains.clone())));
        all.extend(crate::catalog::domains().into_iter().map(|(_, dns, domain)| (dns, vec![domain])));
        all.retain(|(choice, _)| automatic(choice));
        (if d.dns.updates() { d.dns.token.clone() } else { String::new() }, all)
    };
    if token.is_empty() { status().lock().unwrap().clear(); return; }
    let (v4, v6) = addresses().await;
    let mut next = BTreeMap::new();
    for (choice, domains) in apps {
        let records = wanted(&choice, v4.as_deref(), v6.as_deref());
        for d in domains {
            let ours: Vec<&str> = [v4.as_deref(), v6.as_deref(), Some(crate::network::VPN_SERVER_IP)].into_iter().flatten().collect();
            let r = sync_domain(&token, &d, &records, &ours).await;
            next.insert(d, r.err().unwrap_or_else(|| "ok".into()));
        }
    }
    *status().lock().unwrap() = next;
}

pub async fn sync_loop(store: Store) {
    loop {
        sync(&store).await;
        tokio::time::sleep(std::time::Duration::from_secs(300)).await;
    }
}

pub async fn get(State(s): State<Store>) -> Json<Value> {
    let dns = s.lock().await.dns.clone();
    let (v4, v6) = addresses().await;
    // "configured": records are kept for you; "token": one is saved
    Json(json!({ "configured": dns.updates(), "token": !dns.token.is_empty(), "ipv4": v4, "ipv6": v6, "status": *status().lock().unwrap() }))
}

#[derive(Deserialize)]
pub struct Save { token: Option<String>, auto: Option<bool> }

/// Saves (or, with an empty token, removes) the Cloudflare token after checking that Cloudflare accepts it,
/// and turns automatic record updates on or off. What is left out stays as it is.
pub async fn save(State(s): State<Store>, Json(b): Json<Save>) -> ApiResult<Json<Value>> {
    let token = b.token.map(|t| t.trim().to_string());
    if let Some(token) = token.as_ref().filter(|t| !t.is_empty()) {
        if !valid_token(token) { return Err((StatusCode::BAD_REQUEST, "That does not look like a Cloudflare API token".into())); }
        cf(token, "GET", "/user/tokens/verify", None).await.map_err(|e| (StatusCode::BAD_REQUEST, format!("Cloudflare rejected the token: {e}")))?;
    }
    let changed = token.is_some();
    s.update(|d| {
        if let Some(t) = token { d.dns.token = t; }
        if let Some(on) = b.auto { d.dns.auto_off = !on; }
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    // the proxy holds the token for certificates, so a running one is given the new one
    let proxy = if changed && run("docker", &["inspect", crate::apps::PROXY]).await.is_ok() { crate::apps::ensure_proxy(&s, false).await } else { Ok(()) };
    // a removed token must not stay on disk (or in backups); the proxy that mounted it is gone by now, even if starting the new one failed
    if s.lock().await.dns.token.is_empty() && let Err(e) = std::fs::remove_file(crate::apps::cf_token_file()) && e.kind() != std::io::ErrorKind::NotFound {
        return Err((StatusCode::INTERNAL_SERVER_ERROR, format!("Could not delete the proxy's copy of the token: {e}")));
    }
    proxy?;
    sync(&s).await;
    Ok(Json(json!({ "ok": true, "status": *status().lock().unwrap() })))
}

pub async fn sync_now(State(s): State<Store>) -> Json<Value> {
    sync(&s).await;
    Json(json!({ "status": *status().lock().unwrap() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_stable_address_on_the_route_interface() {
        let addrs = "2: eno2    inet6 2405:201:8043:c11e:1f5e:f8bf:3fcd:3b1d/64 scope global temporary dynamic \\       valid_lft 3586sec\n\
                     2: eno2    inet6 2405:201:8043:c11e:13b1:fe:8e26:1fb0/64 scope global dynamic mngtmpaddr noprefixroute \\       valid_lft 3586sec\n\
                     3: wlo1    inet6 2405:201:8043:c11e:edd:24ff:fea7:c4f2/64 scope global dynamic mngtmpaddr \\       valid_lft 3586sec\n";
        let route = "2606:4700:4700::1111 from :: via fe80::1 dev eno2 proto ra src 2405:201:8043:c11e:1f5e:f8bf:3fcd:3b1d metric 100 pref medium";
        assert_eq!(pick_ipv6(route, addrs).as_deref(), Some("2405:201:8043:c11e:13b1:fe:8e26:1fb0"));
        assert_eq!(pick_ipv6(&route.replace("eno2", "wlo1"), addrs).as_deref(), Some("2405:201:8043:c11e:edd:24ff:fea7:c4f2"));
        assert_eq!(pick_ipv6(route, "2: eno2    inet6 fd00::1/64 scope global dynamic"), None);
    }

    #[test]
    fn plans_only_touch_our_records() {
        let v6 = "2405::1fb0";
        let want = wanted("aaaa", Some("49.37.2.150"), Some(v6));
        let ours = ["49.37.2.150", v6];
        // nothing there yet: create
        assert_eq!(plan(&[], &want, &ours), Ok(vec![Op::Create("AAAA", v6.into(), true)]));
        // already right: no calls
        let done = json!({ "id": "1", "type": "AAAA", "content": v6, "proxied": true, "comment": MANAGED });
        assert_eq!(plan(&[done], &want, &ours), Ok(vec![]));
        // ours on an old address (IP changed), plus a leftover A record of ours: update and delete
        let old = json!({ "id": "1", "type": "AAAA", "content": "2405::dead", "proxied": true, "comment": MANAGED });
        let a = json!({ "id": "2", "type": "A", "content": "49.37.2.150", "proxied": false });
        assert_eq!(plan(&[old, a], &want, &ours), Ok(vec![Op::Delete("2".into()), Op::Update("1".into(), "AAAA", v6.into(), true)]));
        // a hand-made record pointing elsewhere: refuse and change nothing
        let foreign = json!({ "id": "3", "type": "A", "content": "76.76.21.21", "proxied": false });
        assert!(plan(&[foreign], &want, &ours).unwrap_err().contains("76.76.21.21"));
        assert!(plan(&[json!({ "id": "4", "type": "CNAME", "content": "x.cfargotunnel.com" })], &want, &ours).is_err());
    }

    #[test]
    fn cloudflare_ranges() {
        assert!(is_cloudflare("104.21.5.9".parse().unwrap()) && is_cloudflare("2606:4700:3030::ac43:1".parse().unwrap()) && is_cloudflare("2a06:98c7::1".parse().unwrap()));
        assert!(!is_cloudflare("49.37.2.150".parse().unwrap()) && !is_cloudflare("2405:201:8043:c11e::1".parse().unwrap()) && !is_cloudflare("2a06:98d0::1".parse().unwrap()));
    }

    #[test]
    fn records_per_choice() {
        assert_eq!(wanted("aaaa", Some("1.2.3.4"), Some("2405::1")), vec![("AAAA", Some("2405::1".into()), true)]);
        assert_eq!(wanted("a", Some("1.2.3.4"), None), vec![("A", Some("1.2.3.4".into()), false)]);
        assert_eq!(wanted("both", None, Some("2405::1")).len(), 2);
        assert!(wanted("", Some("1.2.3.4"), None).is_empty());
        assert_eq!(wanted("vpn", Some("1.2.3.4"), None), vec![("A", Some("10.88.0.1".into()), false)]);
        assert!(automatic("vpn") && automatic("aaaa") && !automatic("") && !automatic("vpn-manual") && wanted("vpn-manual", None, None).is_empty());
        let on = DnsConfig { token: "t".into(), ..Default::default() };
        assert!(on.updates() && !DnsConfig { auto_off: true, ..on }.updates() && !DnsConfig::default().updates());
        assert!(valid_token("abc-DEF_123") && !valid_token("a\"\nheader = x") && !valid_token(""));
    }
}
