//! IPv4 / IPv6 choice, and IPv6 inside Docker: the shared network is rebuilt with IPv6 so containers see
//! visitors' real IPv6 addresses and can reach IPv6 themselves.
use crate::apps::NET;
use crate::cmd::{ApiResult, run};
use crate::store::Store;
use axum::{Json, extract::State, http::StatusCode};
use serde_json::{Value, json};

/// Private (fc00::/7) addresses for containers; the ufw hook in techomato-setup protects that range.
const SUBNET: &str = "fd7c:7463:686f::/64";

/// The web proxy's fixed address there: websites are let in over IPv6 to it alone. Far above where Docker starts counting.
pub const PROXY6: &str = "fd7c:7463:686f::fffe";

/// The address to start the proxy with, when the shared network has the range above.
// shortcut: a network given another IPv6 range by hand gets no website traffic over IPv6; make the range a setting if anyone does that
pub async fn proxy_address() -> Option<&'static str> {
    run("docker", &["network", "inspect", NET, "-f", "{{range .IPAM.Config}}{{.Subnet}} {{end}}"]).await
        .is_ok_and(|s| s.split_whitespace().any(|x| x == SUBNET)).then_some(PROXY6)
}

/// "" (nothing chosen) behaves like "both".
pub fn valid_reach(r: &str) -> bool { ["", "both", "ipv4", "ipv6"].contains(&r) }

/// The ufw source that limits a rule to the chosen address family.
pub fn source(reach: &str) -> &'static str {
    match reach { "ipv4" => "0.0.0.0/0", "ipv6" => "::/0", _ => "any" }
}

/// True when the choice covers `family` ("ipv4" or "ipv6").
pub fn includes(reach: &str, family: &str) -> bool { ["", "both", family].contains(&reach) }

/// A Docker published-port value (`8080:80`) limited to the chosen family. Docker publishes on both by default.
pub fn publish(reach: &str, spec: &str) -> String {
    match reach { "ipv4" => format!("0.0.0.0:{spec}"), "ipv6" => format!("[::]:{spec}"), _ => spec.to_string() }
}

/// Why IPv6 must not be switched on. Without the IPv6 hook, every published container port would be open to the internet.
fn blocker(after6: &str, ufw_defaults: &str, docker: &str, ufw_active: bool, forward_chain: &str) -> Option<&'static str> {
    if docker.split('.').next().and_then(|v| v.trim().parse::<u32>().ok()).is_none_or(|v| v < 27) {
        return Some("Docker 27 or newer is needed: update the server (System → Updates)");
    }
    if !ufw_defaults.lines().any(|l| l.trim() == "IPV6=yes") { return Some("The firewall has IPv6 turned off: set IPV6=yes in /etc/default/ufw"); }
    if !after6.contains("BEGIN TECHOMATO DOCKER") || ufw_active && !forward_chain.contains("ufw6-user-forward") {
        return Some("The IPv6 firewall protection for containers is missing: run sudo techomato-setup on the server first");
    }
    None
}

async fn check() -> Option<&'static str> {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let docker = run("docker", &["version", "--format", "{{.Server.Version}}"]).await.unwrap_or_default();
    let active = run("ufw", &["status"]).await.is_ok_and(|s| s.contains("Status: active"));
    let chain = run("ip6tables", &["-S", "DOCKER-USER"]).await.unwrap_or_default();
    blocker(&read("/etc/ufw/after6.rules"), &read("/etc/default/ufw"), &docker, active, &chain)
}

async fn enabled() -> bool {
    run("docker", &["network", "inspect", NET, "-f", "{{.EnableIPv6}}"]).await.is_ok_and(|s| s.trim() == "true")
}

pub async fn status() -> Json<Value> {
    let on = enabled().await;
    let (_, v6) = crate::dns::addresses().await;
    Json(json!({ "containers": on, "blocker": if on { None } else { check().await }, "public_ipv6": v6 }))
}

async fn connect(container: &str, aliases: &[String]) -> ApiResult<()> {
    let mut a = vec!["network", "connect"];
    for x in aliases { a.extend(["--alias", x]); }
    a.extend([NET, container]);
    run("docker", &a).await.map(|_| ())
}

/// Rebuilds the shared network with IPv6. Containers keep running; they lose the network for a few seconds.
pub async fn enable(State(s): State<Store>) -> ApiResult<Json<Value>> {
    // its own task: a caller that goes away must not stop the rebuild with containers disconnected
    tokio::spawn(rebuild(s)).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
}

async fn rebuild(s: Store) -> ApiResult<Json<Value>> {
    static RUN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = RUN.lock().await;
    if enabled().await { return Ok(Json(json!({ "ok": true }))); }
    if let Some(why) = check().await { return Err((StatusCode::BAD_REQUEST, why.into())); }
    if s.lock().await.apps.values().any(|a| a.deploys.iter().any(|d| d.status == "building")) {
        return Err((StatusCode::CONFLICT, "An app is deploying: try again when it has finished".into()));
    }
    // stopped containers too: they could not start again once the old network is gone
    let names = run("docker", &["ps", "-a", "--filter", &format!("network={NET}"), "--format", "{{.Names}}"]).await?;
    let format = format!("{{{{json (index .NetworkSettings.Networks \"{NET}\").Aliases}}}}");
    let mut members = Vec::new();
    for name in names.lines().filter(|n| !n.is_empty()) {
        let out = run("docker", &["inspect", "-f", &format, name]).await?;
        members.push((name.to_string(), serde_json::from_str::<Option<Vec<String>>>(out.trim()).ok().flatten().unwrap_or_default()));
    }
    let mut gone = 0;
    let mut result = Ok(());
    for (name, _) in &members {
        result = run("docker", &["network", "disconnect", "-f", NET, name]).await.map(|_| ());
        if result.is_err() { break; }
        gone += 1;
    }
    if result.is_ok() && run("docker", &["network", "inspect", NET]).await.is_ok() {
        result = run("docker", &["network", "rm", NET]).await.map(|_| ());
    }
    if result.is_ok() {
        result = run("docker", &["network", "create", "--ipv6", "--subnet", SUBNET, NET]).await.map(|_| ());
    }
    // whatever failed, put the containers back on a network under this name
    let _ = run("docker", &["network", "create", NET]).await; // already exists is fine
    let mut lost = Vec::new();
    for (name, aliases) in &members[..gone] {
        if connect(name, aliases).await.is_err() { lost.push(name.as_str()); }
    }
    if !lost.is_empty() {
        return Err((StatusCode::INTERNAL_SERVER_ERROR, format!("Could not reconnect {}: restart or redeploy them", lost.join(", "))));
    }
    result?;
    // the proxy came back with any address: restart it on its fixed one
    if members.iter().any(|(n, _)| n == crate::apps::PROXY) { crate::apps::ensure_proxy(&s, false).await?; }
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices() {
        assert!(["", "both", "ipv4", "ipv6"].iter().all(|r| valid_reach(r)) && !valid_reach("ipv5"));
        assert_eq!((source(""), source("both"), source("ipv4"), source("ipv6")), ("any", "any", "0.0.0.0/0", "::/0"));
    }

    #[test]
    fn published_ports_per_family() {
        assert_eq!((publish("", "80:80"), publish("both", "80:80")), ("80:80".into(), "80:80".into()));
        assert_eq!((publish("ipv4", "53:53/udp"), publish("ipv6", "80:80")), ("0.0.0.0:53:53/udp".into(), "[::]:80:80".into()));
        assert!(includes("", "ipv6") && includes("ipv4", "ipv4") && !includes("ipv4", "ipv6"));
    }

    #[test]
    fn ipv6_stays_off_without_its_firewall() {
        let (rules, ufw, chain) = ("# BEGIN TECHOMATO DOCKER", "IPV6=yes\n", "-A DOCKER-USER -j ufw6-user-forward");
        assert_eq!(blocker(rules, ufw, "28.2.2", true, chain), None);
        assert_eq!(blocker(rules, ufw, "28.2.2", false, ""), None); // firewall off: nothing is filtered either way
        assert!(blocker("", ufw, "28.2.2", true, chain).is_some());
        assert!(blocker("", ufw, "28.2.2", false, "").is_some());
        assert!(blocker(rules, ufw, "28.2.2", true, "-N DOCKER-USER").is_some()); // written but not loaded
        assert!(blocker(rules, "IPV6=no\n", "28.2.2", true, chain).is_some());
        assert!(blocker(rules, ufw, "26.1.3", true, chain).is_some());
        assert!(blocker(rules, ufw, "", true, chain).is_some());
    }
}
