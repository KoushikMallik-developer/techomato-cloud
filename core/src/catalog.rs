//! One-click self-hosted services. Each is a compose project generated from a template, with
//! secrets generated here, data under /srv/apps/<name>, and an optional domain with automatic HTTPS.
use crate::cmd::{ApiResult, run};
use crate::store::random_secret;
use axum::{Json, extract::{Path, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    /// web UI port inside the container (the web service is the last one in the template)
    pub port: u16,
    /// suggested host port
    pub host_port: u16,
    /// other ports the service needs published as-is (sync, SSH, discovery)
    pub extra_ports: &'static [&'static str],
    /// runs on the host network (needs LAN discovery); no domain or port mapping
    pub host_network: bool,
    /// uid that must own the data folder
    pub owner: Option<u32>,
    pub notes: &'static str,
    /// placeholders: {{name}} {{data}} {{domain}} {{url}} {{host_ip}} {{host_ip6}} {{secret1..3}} {{secure}};
    /// LiveKit also {{rtc}} {{redis}} {{recording}}. The web service must come last and end with {{expose}}
    pub compose: &'static str,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "jellyfin", name: "Jellyfin", category: "Media", port: 8096, host_port: 8096, extra_ports: &[], host_network: false, owner: None,
        description: "Stream your movies, shows and music to any device.",
        notes: "Put media in {{data}}/media, then add it as a library in the setup wizard.",
        compose: "services:
  jellyfin:
    image: jellyfin/jellyfin:latest
    restart: unless-stopped
    volumes:
      - {{data}}/config:/config
      - {{data}}/cache:/cache
      - {{data}}/media:/media
{{expose}}",
    },
    Template {
        id: "nextcloud", name: "Nextcloud", category: "Files", port: 80, host_port: 8090, extra_ports: &[], host_network: false, owner: None,
        description: "Files, calendar, contacts and office in your own cloud.",
        notes: "Sign in as admin with the password below. The first start takes a minute or two. Without a domain, if your provider changes the server's IPv6 address, Nextcloud refuses the new one as untrusted: use a domain for lasting IPv6 access.",
        compose: "services:
  db:
    image: mariadb:11.4
    restart: unless-stopped
    command: --transaction-isolation=READ-COMMITTED --binlog-format=ROW
    environment:
      - MARIADB_ROOT_PASSWORD={{secret2}}
      - MARIADB_DATABASE=nextcloud
      - MARIADB_USER=nextcloud
      - MARIADB_PASSWORD={{secret1}}
    volumes:
      - {{data}}/db:/var/lib/mysql
  redis:
    image: redis:7.4-alpine
    restart: unless-stopped
  nextcloud:
    image: nextcloud:stable
    restart: unless-stopped
    depends_on: [db, redis]
    environment:
      - MYSQL_HOST=db
      - MYSQL_DATABASE=nextcloud
      - MYSQL_USER=nextcloud
      - MYSQL_PASSWORD={{secret1}}
      - REDIS_HOST=redis
      - NEXTCLOUD_ADMIN_USER=admin
      - NEXTCLOUD_ADMIN_PASSWORD={{secret3}}
      - NEXTCLOUD_TRUSTED_DOMAINS={{domain}} {{host_ip}} {{host_ip6}} localhost
      - OVERWRITEPROTOCOL={{scheme}}
    volumes:
      - {{data}}/html:/var/www/html
{{expose}}",
    },
    Template {
        id: "gitea", name: "Gitea", category: "Developer", port: 3000, host_port: 3000, extra_ports: &["2222:22"], host_network: false, owner: None,
        description: "Lightweight Git hosting with pull requests, issues and CI.",
        notes: "Finish the install page in your browser; the first account you register becomes the admin. Clone over SSH on port 2222.",
        compose: "services:
  gitea:
    image: gitea/gitea:1.22
    restart: unless-stopped
    environment:
      - USER_UID=1000
      - USER_GID=1000
      - GITEA__database__DB_TYPE=sqlite3
      - GITEA__server__ROOT_URL={{url}}
      - GITEA__server__SSH_PORT=2222
      - GITEA__security__SECRET_KEY={{secret1}}
    volumes:
      - {{data}}:/data
{{expose}}",
    },
    Template {
        id: "vaultwarden", name: "Vaultwarden", category: "Security", port: 80, host_port: 8222, extra_ports: &[], host_network: false, owner: None,
        description: "Password manager compatible with the Bitwarden apps.",
        notes: "The web vault needs HTTPS, so give it a domain. Admin page: /admin with the token below.",
        compose: "services:
  vaultwarden:
    image: vaultwarden/server:latest
    restart: unless-stopped
    environment:
      - DOMAIN={{url}}
      - ADMIN_TOKEN={{secret1}}
      - SIGNUPS_ALLOWED=true
    volumes:
      - {{data}}:/data
{{expose}}",
    },
    Template {
        id: "syncthing", name: "Syncthing", category: "Files", port: 8384, host_port: 8384, owner: None,
        extra_ports: &["22000:22000/tcp", "22000:22000/udp", "21027:21027/udp"], host_network: false,
        description: "Keep folders in sync between this server, laptops and phones.",
        notes: "Set a GUI username and password under Actions → Settings → GUI right away.",
        compose: "services:
  syncthing:
    image: syncthing/syncthing:latest
    restart: unless-stopped
    hostname: {{name}}
    environment:
      - PUID=1000
      - PGID=1000
    volumes:
      - {{data}}:/var/syncthing
{{expose}}",
    },
    Template {
        id: "homeassistant", name: "Home Assistant", category: "Home", port: 8123, host_port: 8123, extra_ports: &[], host_network: true, owner: None,
        description: "Home automation that finds the devices on your network.",
        notes: "Uses the host network so it can discover devices; open http://<server-ip>:8123. Domains are not supported for this one.",
        compose: "services:
  homeassistant:
    image: ghcr.io/home-assistant/home-assistant:stable
    restart: unless-stopped
    environment:
      - TZ=UTC
    volumes:
      - {{data}}:/config
{{expose}}",
    },
    Template {
        id: "n8n", name: "n8n", category: "Automation", port: 5678, host_port: 5678, extra_ports: &[], host_network: false, owner: Some(1000),
        description: "Visual workflow automation connecting hundreds of apps.",
        notes: "Create the owner account on first visit.",
        compose: "services:
  n8n:
    image: n8nio/n8n:latest
    restart: unless-stopped
    environment:
      - N8N_SECURE_COOKIE={{secure}}
      - N8N_ENCRYPTION_KEY={{secret1}}
      - WEBHOOK_URL={{url}}/
    volumes:
      - {{data}}:/home/node/.n8n
{{expose}}",
    },
    Template {
        id: LIVEKIT, name: "LiveKit", category: "Communication", port: 7880, host_port: 7880, extra_ports: &[], host_network: true, owner: None,
        description: "Video calls, huddles and screen sharing for your own applications, with optional recording.",
        notes: "Open media ports 7881 TCP and 7882 UDP under Network → Custom ports (and, without a domain, 7880 TCP). For IPv6 also allow them in the router's IPv6 firewall. Recording starts when your application asks LiveKit for it; files written under /out/ appear in {{data}}/recordings, which only an administrator can open.",
        compose: "services:
{{recording}}  livekit:
    image: livekit/livekit-server:latest
    restart: unless-stopped
    environment:
      LIVEKIT_CONFIG: |
        port: 7880
        rtc:
          tcp_port: 7881
          udp_port: 7882
{{rtc}}        keys:
          techomato: {{secret1}}
{{redis}}{{expose}}",
    },
];

const LIVEKIT: &str = "livekit";
/// LiveKit runs on the host network yet can have a domain: the proxy reaches it on the server itself.
fn takes_domain(t: &Template) -> bool { !t.host_network || t.id == LIVEKIT }

/// Redis and LiveKit's recording service. Redis listens on this server only.
const RECORDING: &str = "  redis:
    image: redis:7.4-alpine
    restart: unless-stopped
    command: redis-server --requirepass {{secret2}}
    ports:
      - \"127.0.0.1:7879:6379\"
  egress:
    image: livekit/egress:latest
    restart: unless-stopped
    network_mode: host
    depends_on: [redis]
    environment:
      EGRESS_CONFIG_BODY: |
        api_key: techomato
        api_secret: {{secret1}}
        ws_url: ws://127.0.0.1:7880
        insecure: true
        redis:
          address: 127.0.0.1:7879
          password: {{secret2}}
    volumes:
      - {{data}}/recordings:/out
";
const LIVEKIT_REDIS: &str = "        redis:\n          address: 127.0.0.1:7879\n          password: {{secret2}}\n";
/// the user the recording container runs as
const EGRESS_UID: u32 = 1001;

/// Which addresses LiveKit offers callers. It lists the server's own addresses (LAN IPv4 and public IPv6);
/// only behind a router that has a real public IPv4 does it have to ask the internet what that address is.
fn rtc(reach: &str, public_ipv4: bool) -> String {
    let mut s = if public_ipv4 && crate::ipv6::includes(reach, "ipv4") {
        "          use_external_ip: true\n          advertise_internal_ip: true\n".to_string()
    } else {
        "          use_external_ip: false\n".to_string()
    };
    if let Some(other) = match reach { "ipv4" => Some("::/0"), "ipv6" => Some("0.0.0.0/0"), _ => None } {
        s.push_str(&format!("          ips:\n            excludes: [\"{other}\"]\n"));
    }
    s
}

#[derive(Deserialize)]
pub struct InstallReq {
    name: String, #[serde(default)] domain: String, #[serde(default)] https: bool, port: Option<u16>,
    /// "ipv4", "ipv6", or "both" / ""
    #[serde(default)] reach: String,
    /// DNS records for the domain: "a", "aaaa", "both", or "" (managed by hand)
    #[serde(default)] dns: String,
    #[serde(default)] recording: bool,
    /// recordings older than this are deleted; 0 keeps them all
    #[serde(default)] keep_days: u32,
    #[serde(default)] backup_recordings: bool,
    #[serde(default)] vpn_only: bool,
    #[serde(default)] vpn_https: bool,
    #[serde(default)] dns_off: bool,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Marker { template: String, domain: String, https: bool, port: u16, reach: String, dns: String, recording: bool, keep_days: u32, backup_recordings: bool, vpn_only: bool, vpn_https: bool, dns_off: bool }

impl Marker {
    /// A VPN-only service keeps its own DNS choice for later, but points at the VPN address meanwhile.
    fn dns_choice(&self) -> &str { if !self.vpn_only { &self.dns } else if self.dns_off { "vpn-manual" } else { "vpn" } }
}

/// A host-network service listens where it likes.
fn vpn_capable(t: &Template) -> bool { !t.host_network }

/// Vaultwarden's web vault and the Bitwarden apps work only over HTTPS, so VPN only needs HTTPS over the VPN there.
fn lacks_https(t: &Template, domain: &str, vpn_only: bool, vpn_https: bool) -> bool { t.id == "vaultwarden" && vpn_only && !secured(domain, false, true, vpn_https) }

const VAULT_NEEDS_HTTPS: &str = "A VPN only Vaultwarden needs a domain and HTTPS over the VPN: it works only over HTTPS";

/// A VPN-only service has its own HTTPS switch: its certificate comes another way.
fn secured(domain: &str, https: bool, vpn_only: bool, vpn_https: bool) -> bool { !domain.is_empty() && if vpn_only { vpn_https } else { https } }

fn scheme(domain: &str, https: bool, vpn_only: bool, vpn_https: bool) -> &'static str { if secured(domain, https, vpn_only, vpn_https) { "https" } else { "http" } }

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }
fn err(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

/// Lines inserted at the end of the web service, plus the top-level networks block when routed by domain.
fn expose(t: &Template, o: &Options) -> String {
    if t.host_network { return "    network_mode: host\n".into(); }
    let (name, domain) = (o.name, o.domain);
    let https = secured(domain, o.https, o.vpn_only, o.vpn_https);
    let mut s = String::from("    ports:\n");
    let web = format!("{}:{}", o.port, t.port);
    for p in std::iter::once(web.as_str()).chain(t.extra_ports.iter().copied()) {
        let bound = if o.vpn_only { format!("{}:{p}", crate::network::VPN_SERVER_IP) } else { crate::ipv6::publish(o.reach, p) };
        s.push_str(&format!("      - \"{bound}\"\n"));
    }
    if !domain.is_empty() {
        let r = format!("cat-{name}");
        s.push_str("    networks: [default, techomato]\n    labels:\n");
        let mut l = vec![
            "traefik.enable=true".to_string(),
            "traefik.docker.network=techomato".into(),
            format!("traefik.http.services.{r}.loadbalancer.server.port={}", t.port),
            format!("traefik.http.routers.{r}.rule=Host(`{domain}`)"),
            format!("traefik.http.routers.{r}.entrypoints=web"),
            format!("traefik.http.routers.{r}.service={r}"),
        ];
        if o.vpn_only {
            l.push(format!("traefik.http.middlewares.{r}-vpn.ipallowlist.sourcerange={}", crate::network::VPN_RANGES.join(",")));
        }
        let chain: Vec<String> = o.vpn_only.then(|| format!("{r}-vpn")).into_iter().chain(https.then(|| "tc-https@docker".to_string())).collect();
        if !chain.is_empty() { l.push(format!("traefik.http.routers.{r}.middlewares={}", chain.join(","))); }
        // port 443 is open to the internet: the VPN restriction must be on that router too
        if https && o.vpn_only { l.push(format!("traefik.http.routers.{r}-tls.middlewares={r}-vpn")); }
        if https {
            l.extend([
                format!("traefik.http.routers.{r}-tls.rule=Host(`{domain}`)"),
                format!("traefik.http.routers.{r}-tls.entrypoints=websecure"),
                format!("traefik.http.routers.{r}-tls.service={r}"),
                format!("traefik.http.routers.{r}-tls.tls.certresolver={}", if o.vpn_only { "ledns" } else { "le" }),
            ]);
        }
        for x in l { s.push_str(&format!("      - \"{x}\"\n")); }
        s.push_str("networks:\n  techomato:\n    external: true\n");
    }
    s
}

/// What an installation was asked for.
#[derive(Default, Clone, Copy)]
pub struct Options<'a> {
    pub name: &'a str,
    pub data: &'a str,
    pub domain: &'a str,
    pub https: bool,
    pub port: u16,
    pub reach: &'a str,
    pub host_ip: &'a str,
    /// the server's public IPv6, if it has one
    pub host_ip6: &'a str,
    /// the router holds a real public IPv4
    pub public_ipv4: bool,
    pub recording: bool,
    pub vpn_only: bool,
    pub vpn_https: bool,
}

pub fn render(t: &Template, o: &Options, secrets: &[String; 3]) -> String {
    let (name, data, domain, host_ip) = (o.name, o.data, o.domain, o.host_ip);
    let scheme = scheme(domain, o.https, o.vpn_only, o.vpn_https);
    let url = if domain.is_empty() { format!("http://{host_ip}:{}", o.port) } else { format!("{scheme}://{domain}") };
    let host_ip6 = if o.host_ip6.is_empty() { String::new() } else { format!("[{}]", o.host_ip6) };
    let mut s = t.compose.to_string();
    // first: they contain placeholders of their own
    if t.id == LIVEKIT {
        s = s.replace("{{recording}}", if o.recording { RECORDING } else { "" })
            .replace("{{redis}}", if o.recording { LIVEKIT_REDIS } else { "" })
            .replace("{{rtc}}", &rtc(o.reach, o.public_ipv4));
    }
    for (k, v) in [
        ("{{expose}}", expose(t, o)), ("{{name}}", name.into()), ("{{data}}", data.into()), ("{{host_ip6}}", host_ip6),
        ("{{domain}}", domain.into()), ("{{url}}", url), ("{{scheme}}", scheme.into()), ("{{host_ip}}", host_ip.into()),
        ("{{secure}}", (scheme == "https").to_string()),
        ("{{secret1}}", secrets[0].clone()), ("{{secret2}}", secrets[1].clone()), ("{{secret3}}", secrets[2].clone()),
    ] { s = s.replace(k, &v); }
    s
}

/// `yaml`, an installed service's compose file, with its published part changed from `old` to `new`, and the
/// settings that repeat its address rewritten. Passwords and data settings are not touched. None when the
/// published part is not as Techomato wrote it.
fn retarget(t: &Template, name: &str, yaml: &str, old: &Marker, new: &Marker, host_ip: &str, host_ip6: &str) -> Option<String> {
    let block = |m: &Marker| expose(t, &Options { name, domain: &m.domain, https: m.https, port: m.port, reach: &m.reach, vpn_only: m.vpn_only, vpn_https: m.vpn_https, ..Default::default() });
    let was = block(old);
    if !yaml.contains(&was) { return None; }
    let mut out = yaml.replacen(&was, &block(new), 1);
    let address = |m: &Marker| (m.domain.clone(), scheme(&m.domain, m.https, m.vpn_only, m.vpn_https), m.port, m.vpn_only);
    if address(old) == address(new) { return Some(out); }
    let (s, domain) = (scheme(&new.domain, new.https, new.vpn_only, new.vpn_https), new.domain.as_str());
    let url = if domain.is_empty() { format!("http://{host_ip}:{}", new.port) } else { format!("{s}://{domain}") };
    let ip6 = if host_ip6.is_empty() { String::new() } else { format!("[{host_ip6}]") };
    // such as Gitea's ROOT_URL: each is the one line starting with the template's text before its first placeholder
    for line in t.compose.lines().filter(|l| ["{{url}}", "{{scheme}}", "{{secure}}", "{{domain}}"].iter().any(|k| l.contains(k))) {
        let start = &line[..line.find("{{").unwrap_or(0)];
        let filled = line.replace("{{url}}", &url).replace("{{scheme}}", s).replace("{{secure}}", &(s == "https").to_string())
            .replace("{{domain}}", domain).replace("{{host_ip}}", host_ip).replace("{{host_ip6}}", &ip6);
        out = out.split('\n').map(|l| if l.starts_with(start) { filled.as_str() } else { l }).collect::<Vec<_>>().join("\n");
    }
    Some(out)
}

/// The passwords, tokens and keys in a service's compose file, which is where they live.
fn credentials(template: &str, yaml: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in yaml.lines().map(str::trim) {
        if template == LIVEKIT {
            // under `keys:`, "<API key>: <API secret>"
            if let Some(secret) = line.strip_prefix("techomato: ") {
                found.push(("API key".into(), "techomato".into()));
                found.push(("API secret".into(), secret.into()));
            }
            continue;
        }
        let Some((key, value)) = line.strip_prefix("- ").and_then(|l| l.split_once('=')) else { continue };
        if value.is_empty() || !["PASSWORD", "SECRET", "TOKEN", "KEY"].iter().any(|k| key.contains(k)) { continue; }
        let label = match key {
            "NEXTCLOUD_ADMIN_PASSWORD" => { found.push(("Admin user".into(), "admin".into())); "Admin password" }
            "ADMIN_TOKEN" => "Admin token",
            _ => key,
        };
        found.push((label.into(), value.into()));
    }
    found
}

pub async fn get_credentials(Path(name): Path<String>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&name) { return Err(bad("invalid name")); }
    let m = marker(&name).ok_or((StatusCode::NOT_FOUND, "no such service".to_string()))?;
    let yaml = std::fs::read_to_string(crate::containers::compose_dir(&name).join("compose.yaml")).map_err(err)?;
    Ok(Json(json!(credentials(&m.template, &yaml).into_iter().map(|(label, value)| json!({ "label": label, "value": value })).collect::<Vec<_>>())))
}

/// What can be changed after installing; anything left out stays as it is.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Change {
    domain: Option<String>, https: Option<bool>, port: Option<u16>, reach: Option<String>, dns: Option<String>,
    vpn_only: Option<bool>, vpn_https: Option<bool>, dns_off: Option<bool>, keep_days: Option<u32>, backup_recordings: Option<bool>,
}

/// Changes an installed service's address and exposure; its containers are recreated on the same data and passwords.
pub async fn change(State(s): State<crate::store::Store>, Path(name): Path<String>, Json(c): Json<Change>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&name) { return Err(bad("invalid name")); }
    let old = marker(&name).ok_or((StatusCode::NOT_FOUND, "no such service".to_string()))?;
    let t = TEMPLATES.iter().find(|t| t.id == old.template).ok_or(bad("unknown template"))?;
    let domain = c.domain.map(|d| d.trim().to_lowercase()).unwrap_or_else(|| old.domain.clone());
    let new = Marker {
        template: old.template.clone(), domain, https: c.https.unwrap_or(old.https), port: c.port.unwrap_or(old.port),
        reach: c.reach.unwrap_or_else(|| old.reach.clone()), dns: c.dns.unwrap_or_else(|| old.dns.clone()), recording: old.recording,
        keep_days: c.keep_days.unwrap_or(old.keep_days), backup_recordings: c.backup_recordings.unwrap_or(old.backup_recordings),
        vpn_only: c.vpn_only.unwrap_or(old.vpn_only), vpn_https: c.vpn_https.unwrap_or(old.vpn_https), dns_off: c.dns_off.unwrap_or(old.dns_off),
    };
    if !new.domain.is_empty() && new.domain != old.domain && (!takes_domain(t) || !crate::apps::valid_domain(&new.domain)) { return Err(bad(if !takes_domain(t) { "This service can't use a domain" } else { "Invalid domain" })); }
    if !["", "a", "aaaa", "both"].contains(&new.dns.as_str()) { return Err(bad("DNS: a, aaaa, both or by hand")); }
    // LiveKit tells callers its addresses in its own settings, which are not rewritten here
    if new.reach != old.reach && (t.host_network || !crate::ipv6::valid_reach(&new.reach)) { return Err(bad("Addresses can't be changed for this service")); }
    if new.vpn_only && !vpn_capable(t) { return Err(bad("This service can't be VPN only")); }
    if lacks_https(t, &new.domain, new.vpn_only, new.vpn_https) { return Err(bad(VAULT_NEEDS_HTTPS)); }
    if new.vpn_only { crate::network::require_vpn(&s).await?; }
    if secured(&new.domain, false, new.vpn_only, new.vpn_https) { crate::dns::require_token(&s).await?; }
    if new.port != old.port {
        if t.host_network { return Err(bad("This service's port is fixed")); }
        if new.port < 1024 || new.port == 8082 { return Err(bad("Choose a port from 1024 up (not 8082)")); }
        if std::net::TcpListener::bind(("0.0.0.0", new.port)).is_err() { return Err((StatusCode::CONFLICT, format!("Port {} is already in use — choose another", new.port))); }
    }
    let host_ip6 = crate::dns::addresses().await.1.unwrap_or_default();
    if new.reach == "ipv6" && old.reach != "ipv6" && host_ip6.is_empty() { return Err(bad("This server has no public IPv6 address: choose IPv4 or both")); }
    let host_ip = if new.vpn_only { crate::network::VPN_SERVER_IP.to_string() } else { crate::network::local_ip().await.unwrap_or_else(|| "localhost".into()) };
    let file = crate::containers::compose_dir(&name).join("compose.yaml");
    let before = std::fs::read_to_string(&file).map_err(err)?;
    let after = retarget(t, &name, &before, &old, &new, &host_ip, if new.vpn_only { "" } else { &host_ip6 }).ok_or((StatusCode::CONFLICT,
        "Its compose file was changed by hand (or written by an older version), so nothing was touched. Change it in Containers → Compose.".to_string()))?;
    if !new.domain.is_empty() { crate::apps::ensure_proxy(&s, false).await?; }
    let f = file.to_string_lossy().into_owned();
    // a service that was stopped is recreated with the new settings, but stays stopped
    let stopped = run("docker", &["compose", "-p", &name, "-f", &f, "ps", "-q", "--status", "running", "--status", "restarting"]).await.is_ok_and(|ids| ids.trim().is_empty());
    let mut up = vec!["compose", "-p", &name, "-f", &f, "up"];
    up.push(if stopped { "--no-start" } else { "-d" });
    if after != before {
        crate::store::write_private(&file, after.as_bytes()).map_err(err)?;
        if let Err(e) = run("docker", &up).await {
            crate::store::write_private(&file, before.as_bytes()).map_err(err)?;
            let _ = run("docker", &up).await;
            return Err(e);
        }
    }
    // a host-network service is routed by a proxy file rather than by its compose file
    if t.host_network && (new.domain != old.domain || new.https != old.https) {
        if !old.domain.is_empty() { unroute(&name, t.port).await; }
        if !new.domain.is_empty() { route(&name, &new.domain, new.https, t.port).await?; }
    }
    std::fs::write(marker_path(&name), serde_json::to_vec(&new).map_err(err)?).map_err(err)?;
    ipv6_firewall(t, &name, &old, true).await;
    ipv6_firewall(t, &name, &new, false).await;
    let mut note = String::new();
    // Nextcloud reads its trusted addresses from the environment only when first installed
    if t.id == "nextcloud" && after != before {
        let mut missed = Vec::new();
        for (i, address) in [new.domain.as_str(), host_ip.as_str()].into_iter().enumerate().filter(|(_, a)| !a.is_empty()) {
            let (key, value) = ((10 + i).to_string(), format!("--value={address}"));
            if run("docker", &["compose", "-p", &name, "-f", &f, "exec", "-T", "-u", "www-data", "nextcloud", "php", "occ", "config:system:set", "trusted_domains", &key, &value]).await.is_err() {
                missed.push(address);
            }
        }
        if !missed.is_empty() {
            note = format!("If Nextcloud says \"untrusted domain\", add {} to trusted_domains in {}/html/config/config.php.", missed.join(" and "), data_folder(&name));
        }
    }
    if !new.domain.is_empty() && !new.dns_choice().is_empty() { tokio::spawn(async move { crate::dns::sync(&s).await }); }
    Ok(Json(json!({ "ok": true, "note": note })))
}

fn marker_path(name: &str) -> std::path::PathBuf { crate::containers::compose_dir(name).join("catalog.json") }

fn read_marker(path: &std::path::Path) -> Option<Marker> { serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok() }
fn marker(name: &str) -> Option<Marker> { read_marker(&marker_path(name)) }

fn installed() -> Vec<(String, Marker)> {
    std::fs::read_dir(crate::store::data_dir().join("compose")).map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let m = marker(&name)?;
        Some((name, m))
    }).collect()).unwrap_or_default()
}

/// (name, DNS choice, domain) of installed services with a domain.
pub fn domains() -> Vec<(String, String, String)> {
    installed().into_iter().filter(|(_, m)| !m.domain.is_empty()).map(|(n, m)| { let dns = m.dns_choice().to_string(); (n, dns, m.domain) }).collect()
}

fn data_folder(name: &str) -> String { format!("/srv/apps/{name}") }

/// Recording settings of removed installations: their files stay, so "delete after" and "no backups" must too.
fn retired_dir() -> std::path::PathBuf { crate::store::data_dir().join("removed-recordings") }

/// Every recordings folder with the settings that apply to it.
fn recordings() -> Vec<(String, Marker)> {
    let retired = std::fs::read_dir(retired_dir()).into_iter().flatten().flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.strip_suffix(".json")?.to_string(), read_marker(&e.path())?)));
    with_retired(installed(), retired.collect())
}

/// A new installation recording into the same folder brings its own settings.
fn with_retired(installed: Vec<(String, Marker)>, retired: Vec<(String, Marker)>) -> Vec<(String, Marker)> {
    let mut all: Vec<_> = installed.into_iter().filter(|(_, m)| m.recording).collect();
    for r in retired { if !all.iter().any(|(n, _)| *n == r.0) { all.push(r); } }
    all
}

/// Recording folders the owner chose to leave out of backups.
pub fn unbacked_recordings() -> Vec<String> {
    recordings().into_iter().filter(|(_, m)| !m.backup_recordings).map(|(n, _)| format!("{}/recordings", data_folder(&n))).collect()
}

/// Deletes files last written before `before`, and folders left empty below `dir`.
fn delete_older(dir: &std::path::Path, before: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.filter_map(|e| e.ok()) {
        // the entry's own type: a link is removed or left, never followed out of the folder
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            delete_older(&e.path(), before);
            let _ = std::fs::remove_dir(e.path()); // only succeeds when empty
        } else if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < before) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Applies each recordings folder's "delete recordings after" setting, hourly.
pub async fn prune_recordings() {
    loop {
        for (name, m) in recordings() {
            if m.keep_days == 0 { continue; }
            if let Some(before) = std::time::SystemTime::now().checked_sub(std::time::Duration::from_secs(u64::from(m.keep_days) * 86400)) {
                delete_older(std::path::Path::new(&format!("{}/recordings", data_folder(&name))), before);
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    }
}

/// The proxy reaches a host-network service from a container network, which the firewall has to allow.
async fn proxy_rules(port: u16, delete: bool) -> ApiResult<()> {
    let port = port.to_string();
    for from in ["172.16.0.0/12", "fc00::/7"] {
        let mut a: Vec<&str> = if delete { vec!["delete"] } else { vec![] };
        a.extend(["allow", "proto", "tcp", "from", from, "to", "any", "port", &port]);
        if !delete { a.extend(["comment", "techomato proxy"]); }
        let done = run("ufw", &a).await;
        // a firewall with IPv6 turned off refuses the IPv6 rule, and has nothing to block over IPv6
        if from.contains('.') { done?; }
    }
    Ok(())
}

async fn unroute(name: &str, port: u16) {
    let _ = std::fs::remove_file(route_path(name));
    let _ = proxy_rules(port, true).await;
}

/// Lets the proxy serve a domain for a host-network service.
async fn route(name: &str, domain: &str, https: bool, port: u16) -> ApiResult<()> {
    proxy_rules(port, false).await?;
    std::fs::create_dir_all(crate::lb::DYNAMIC_DIR).map_err(err)?;
    std::fs::write(route_path(name), serde_json::to_vec_pretty(&host_route(name, domain, https, port)).map_err(err)?).map_err(err)
}

/// Every address on the public IPv6 internet. Naming it keeps these rules apart from custom ports on the same
/// number ("from anywhere"), so removing one leaves the other.
const PUBLIC6: &str = "2000::/3";

/// (outside, inside, protocol) of the published ports to let in over IPv6. With a domain the web port is left to it.
fn ipv6_published(t: &Template, m: &Marker) -> Vec<(u16, u16, &'static str)> {
    // "" marks an installation from before there was a choice: its firewall was never touched
    if t.host_network || m.vpn_only || m.reach.is_empty() || !crate::ipv6::includes(&m.reach, "ipv6") { return vec![]; }
    let web = m.domain.is_empty().then_some((m.port, t.port, "tcp"));
    web.into_iter().chain(t.extra_ports.iter().filter_map(|p| {
        let (ports, proto) = match p.split_once('/') { Some((ports, "udp")) => (ports, "udp"), Some((ports, _)) => (ports, "tcp"), None => (*p, "tcp") };
        let (outside, inside) = ports.split_once(':')?;
        Some((outside.parse().ok()?, inside.parse().ok()?, proto))
    })).collect()
}

/// ufw arguments for those ports. Without a domain the service's network has no IPv6, so the server itself answers
/// on the outside number. With one it is on the shared network too, where the rule is on containers, by the number inside.
// shortcut: that second rule also lets in other containers there listening on the same number (Gitea: 22); give the
// service a fixed address if that matters
fn ipv6_rules(t: &Template, name: &str, m: &Marker, delete: bool) -> Vec<Vec<String>> {
    let rule = |route: bool, proto: &str, port: u16| {
        let mut a: Vec<String> = if route { vec!["route".into()] } else { vec![] };
        if delete { a.push("delete".into()); }
        a.extend(["allow", "proto", proto, "from", PUBLIC6, "to", "any", "port", &port.to_string()].map(String::from));
        if !delete { a.extend(["comment".into(), format!("techomato app {name}")]); }
        a
    };
    ipv6_published(t, m).into_iter().flat_map(|(outside, inside, proto)| {
        let on_network = (!m.domain.is_empty()).then(|| rule(true, proto, inside));
        std::iter::once(rule(false, proto, outside)).chain(on_network)
    }).collect()
}

/// A firewall with IPv6 turned off refuses these, and has nothing to block over IPv6.
async fn ipv6_firewall(t: &Template, name: &str, m: &Marker, delete: bool) {
    for a in ipv6_rules(t, name, m, delete) {
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        let _ = run("ufw", &refs).await;
    }
}

/// Ports of installed services the router's IPv6 firewall has to allow.
pub fn ipv6_open() -> Vec<(u16, &'static str)> {
    installed().iter().filter_map(|(_, m)| Some((TEMPLATES.iter().find(|t| t.id == m.template)?, m)))
        .flat_map(|(t, m)| ipv6_published(t, m)).map(|(outside, _, proto)| (outside, if proto == "udp" { "UDP" } else { "TCP" })).collect()
}

fn route_path(name: &str) -> String { format!("{}/cat-{name}.yaml", crate::lb::DYNAMIC_DIR) }

fn host_route(name: &str, domain: &str, https: bool, port: u16) -> Value {
    let id = format!("cat-{name}");
    let rule = format!("Host(`{domain}`)");
    let mut routers = serde_json::Map::new();
    routers.insert(id.clone(), json!({ "rule": rule, "entryPoints": ["web"], "service": &id,
        "middlewares": if https { vec!["tc-https@docker"] } else { vec![] } }));
    if https { routers.insert(format!("{id}-tls"), json!({ "rule": rule, "entryPoints": ["websecure"], "service": &id, "tls": { "certResolver": "le" } })); }
    json!({ "http": { "routers": routers, "services": { &id: { "loadBalancer": { "servers": [{ "url": format!("http://host.docker.internal:{port}") }] } } } } })
}

/// Cleans up what an installation added outside its compose project. Call before the project folder is removed.
pub async fn removed(name: &str) -> ApiResult<()> {
    let Some(m) = marker(name) else { return Ok(()) };
    if m.recording {
        crate::store::write_private(&retired_dir().join(format!("{name}.json")), &serde_json::to_vec(&m).map_err(err)?).map_err(err)?;
    }
    if let Some(t) = TEMPLATES.iter().find(|t| t.id == m.template) {
        ipv6_firewall(t, name, &m, true).await;
        if t.host_network && !m.domain.is_empty() { unroute(name, t.port).await; }
    }
    Ok(())
}

/// What an installation is doing, from the services its compose file names and the containers Docker has for it
/// (service, state, status).
fn state(expected: &[&str], found: &[(String, String, String)]) -> &'static str {
    if found.is_empty() { return "removed"; }
    if found.iter().any(|c| c.1 == "restarting") { return "restarting"; }
    if found.iter().all(|c| c.1 != "running") { return "stopped"; }
    if found.iter().any(|c| c.1 != "running") || expected.iter().any(|s| !found.iter().any(|c| c.0 == *s)) { return "partly running"; }
    if found.iter().any(|c| c.2.contains("(unhealthy)")) { return "unhealthy"; }
    "running"
}

pub async fn list() -> Json<Value> {
    let format = "{{.Label \"com.docker.compose.project\"}}\t{{.Label \"com.docker.compose.service\"}}\t{{.State}}\t{{.Status}}";
    // None: Docker does not answer, which says nothing about the containers
    let containers = run("docker", &["ps", "-a", "--filter", "label=com.docker.compose.project", "--format", format]).await.ok();
    let mut services = Vec::new();
    for (name, m) in installed() {
        let now = match &containers {
            None => "unknown",
            Some(out) => {
                let file = crate::containers::compose_dir(&name).join("compose.yaml").to_string_lossy().into_owned();
                let expected = run("docker", &["compose", "-p", &name, "-f", &file, "config", "--services"]).await.unwrap_or_default();
                let found: Vec<(String, String, String)> = out.lines().filter_map(|l| {
                    let mut f = l.split('\t');
                    (f.next()? == name).then_some(())?;
                    Some((f.next()?.into(), f.next()?.into(), f.next()?.into()))
                }).collect();
                state(&expected.lines().collect::<Vec<_>>(), &found)
            }
        };
        let yaml = std::fs::read_to_string(crate::containers::compose_dir(&name).join("compose.yaml")).unwrap_or_default();
        let has_credentials = !credentials(&m.template, &yaml).is_empty();
        services.push(json!({ "name": name, "template": m.template, "has_credentials": has_credentials, "domain": m.domain, "https": m.https, "port": m.port, "reach": m.reach, "recording": m.recording, "vpn_only": m.vpn_only, "vpn_https": m.vpn_https, "dns_off": m.dns_off, "dns": m.dns, "keep_days": m.keep_days, "backup_recordings": m.backup_recordings, "vpn_capable": TEMPLATES.iter().any(|t| t.id == m.template && vpn_capable(t)), "state": now }));
    }
    Json(json!({
        "templates": TEMPLATES.iter().map(|t| json!({ "id": t.id, "name": t.name, "category": t.category, "description": t.description,
            "port": t.host_port, "domains": takes_domain(t), "host_network": t.host_network, "recording": t.id == LIVEKIT, "vpn_capable": vpn_capable(t) })).collect::<Vec<_>>(),
        "installed": services,
    }))
}

/// Generates the compose project, creates the data folder and starts it. Returns credentials once.
pub async fn install(State(s): State<crate::store::Store>, Path(id): Path<String>, Json(r): Json<InstallReq>) -> ApiResult<Json<Value>> {
    let t = TEMPLATES.iter().find(|t| t.id == id).ok_or((StatusCode::NOT_FOUND, "no such template".to_string()))?;
    if !crate::apps::valid_app_name(&r.name) { return Err(bad("Name: lowercase letters, digits and dashes")); }
    let dir = crate::containers::compose_dir(&r.name);
    if dir.exists() { return Err((StatusCode::CONFLICT, "a project with that name already exists".into())); }
    let domain = r.domain.trim().to_lowercase();
    if !domain.is_empty() && (!takes_domain(t) || !crate::apps::valid_domain(&domain)) { return Err(bad(if !takes_domain(t) { "This service can't use a domain" } else { "Invalid domain" })); }
    if !crate::ipv6::valid_reach(&r.reach) { return Err(bad("Choose IPv4, IPv6 or both")); }
    if !["", "a", "aaaa", "both"].contains(&r.dns.as_str()) { return Err(bad("DNS: a, aaaa, both or by hand")); }
    // a host-network service listens as it likes; only LiveKit is told which addresses to offer
    let reach = if t.host_network && t.id != LIVEKIT { String::new() } else if r.reach.is_empty() { "both".into() } else { r.reach.clone() };
    let recording = r.recording && t.id == LIVEKIT;
    if r.vpn_only && !vpn_capable(t) { return Err(bad("This service can't be VPN only")); }
    if lacks_https(t, &domain, r.vpn_only, r.vpn_https) { return Err(bad(VAULT_NEEDS_HTTPS)); }
    if r.vpn_only { crate::network::require_vpn(&s).await?; }
    if secured(&domain, false, r.vpn_only, r.vpn_https) { crate::dns::require_token(&s).await?; }
    let host_ip6 = crate::dns::addresses().await.1.unwrap_or_default();
    if reach == "ipv6" && host_ip6.is_empty() { return Err(bad("This server has no public IPv6 address: choose IPv4 or both")); }
    let port = r.port.unwrap_or(t.host_port);
    if port < 1024 || [80, 443, 8082].contains(&port) { return Err(bad("Choose a port from 1024 up (not 8082)")); }
    let mut needed: Vec<u16> = if t.host_network { vec![t.port] } else { vec![port] };
    if t.id == LIVEKIT { needed.push(7881); }
    if recording { needed.push(7879); }
    needed.extend(t.extra_ports.iter().filter(|p| p.ends_with("/tcp") || !p.contains('/')).filter_map(|p| p.split(':').next()?.parse::<u16>().ok()));
    for p in needed {
        if std::net::TcpListener::bind(("0.0.0.0", p)).is_err() { return Err((StatusCode::CONFLICT, format!("Port {p} is already in use — choose another"))); }
    }

    let data = data_folder(&r.name);
    std::fs::create_dir_all(&data).map_err(err)?;
    if let Some(uid) = t.owner { run("chown", &["-R", &format!("{uid}:{uid}"), &data]).await?; }
    if recording {
        let out = format!("{data}/recordings");
        std::fs::create_dir_all(&out).map_err(err)?;
        run("chown", &["-R", &format!("{EGRESS_UID}:0"), &out]).await?;
        // recordings of people are not for every account on the server, and the recorder's user number may belong
        // to a real login here: only root gets past the folder above (the container has the folder mounted directly)
        run("chmod", &["750", &out]).await?;
        run("chmod", &["700", &data]).await?;
    }
    if !domain.is_empty() { crate::apps::ensure_proxy(&s, false).await?; }
    let secrets = [random_secret(32), random_secret(32), random_secret(20)];
    // a VPN-only service is opened at the VPN address, which Nextcloud and others must know as their own
    let host_ip = if r.vpn_only { crate::network::VPN_SERVER_IP.to_string() } else { crate::network::local_ip().await.unwrap_or_else(|| "localhost".into()) };
    let public_ipv4 = t.id == LIVEKIT && crate::apps::router_has_public_ipv4().await;
    let yaml = render(t, &Options { name: &r.name, data: &data, domain: &domain, https: r.https, port, reach: &reach, host_ip: &host_ip, host_ip6: if r.vpn_only { "" } else { &host_ip6 }, public_ipv4, recording, vpn_only: r.vpn_only, vpn_https: r.vpn_https }, &secrets);
    std::fs::create_dir_all(&dir).map_err(err)?;
    let file = dir.join("compose.yaml");
    crate::store::write_private(&file, yaml.as_bytes()).map_err(err)?;
    let marker = Marker { template: t.id.into(), domain: domain.clone(), https: r.https, port, reach: reach.clone(),
        dns: if domain.is_empty() { String::new() } else { r.dns.clone() }, recording, keep_days: r.keep_days, backup_recordings: r.backup_recordings, vpn_only: r.vpn_only, vpn_https: r.vpn_https, dns_off: r.dns_off };
    std::fs::write(marker_path(&r.name), serde_json::to_vec(&marker).map_err(err)?).map_err(err)?;
    let f = file.to_string_lossy().into_owned();
    // the firewall and route first: once the service runs, nothing may fail before its secrets are returned
    let routed = t.host_network && !domain.is_empty();
    let mut started = if routed { route(&r.name, &domain, r.https, t.port).await } else { Ok(()) };
    ipv6_firewall(t, &r.name, &marker, false).await;
    if started.is_ok() { started = run("docker", &["compose", "-p", &r.name, "-f", &f, "up", "-d"]).await.map(|_| ()); }
    if let Err(e) = started {
        ipv6_firewall(t, &r.name, &marker, true).await;
        if routed { unroute(&r.name, t.port).await; }
        let _ = std::fs::remove_dir_all(&dir); // keep the data folder; nothing in it is lost
        return Err(e);
    }
    if !domain.is_empty() && !marker.dns_choice().is_empty() { let s = s.clone(); tokio::spawn(async move { crate::dns::sync(&s).await }); }
    let mut creds = serde_json::Map::new();
    match t.id {
        "nextcloud" => { creds.insert("Admin user".into(), json!("admin")); creds.insert("Admin password".into(), json!(secrets[2])); }
        "vaultwarden" => { creds.insert("Admin token".into(), json!(secrets[0])); }
        LIVEKIT => { creds.insert("API key".into(), json!("techomato")); creds.insert("API secret".into(), json!(secrets[0])); }
        _ => {}
    }
    let open = if t.host_network { t.port } else { port };
    let url = if !domain.is_empty() { format!("{}://{domain}", scheme(&domain, r.https, r.vpn_only, r.vpn_https)) }
        else if r.vpn_only { format!("http://{host_ip}:{open}") }
        else if crate::ipv6::includes(&reach, "ipv4") { format!("http://{host_ip}:{open}") }
        else { format!("http://[{host_ip6}]:{open}") };
    let url6 = (!r.vpn_only && domain.is_empty() && reach != "ipv4" && reach != "ipv6" && !host_ip6.is_empty()).then(|| format!("http://[{host_ip6}]:{open}"));
    let mut notes = t.notes.replace("{{data}}", &data);
    if r.vpn_only {
        notes.push_str(" VPN only: switch the VPN on to open it.");
        if !domain.is_empty() { notes.push_str(&format!(" The domain needs an A record to {}, DNS only.", crate::network::VPN_SERVER_IP)); }
    }
    let open6: Vec<String> = ipv6_published(t, &marker).iter().map(|(outside, _, proto)| format!("{} {outside}", proto.to_uppercase())).collect();
    if !open6.is_empty() {
        notes.push_str(&format!(" Over IPv6 the server's firewall now lets in {}: allow the same in your router's IPv6 firewall.", open6.join(", ")));
    }
    Ok(Json(json!({ "url": url, "url_ipv6": url6, "data": data, "credentials": creds, "notes": notes })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secrets() -> [String; 3] { [String::from("s1"), String::from("s2"), String::from("s3")] }
    fn template(id: &str) -> &'static Template { TEMPLATES.iter().find(|t| t.id == id).unwrap() }
    fn options(port: u16) -> Options<'static> { Options { name: "x", data: "/srv/apps/x", port, host_ip: "10.0.0.2", ..Default::default() } }

    #[test]
    fn vpn_only_can_be_switched_on_and_off_without_touching_passwords() {
        let t = template("gitea");
        let open = Marker { template: "gitea".into(), domain: "git.example.com".into(), https: true, port: 3000, reach: "both".into(), ..Default::default() };
        let shut = Marker { vpn_only: true, domain: open.domain.clone(), reach: open.reach.clone(), template: "gitea".into(), https: true, port: 3000, ..Default::default() };
        let yaml = render(t, &Options { domain: &open.domain, https: true, reach: "both", ..options(3000) }, &secrets());
        let closed = retarget(t, "x", &yaml, &open, &shut, "10.0.0.2", "").unwrap();
        for line in ["- \"10.88.0.1:3000:3000\"", "- \"10.88.0.1:2222:22\"", "routers.cat-x.middlewares=cat-x-vpn", "ROOT_URL=http://git.example.com"] {
            assert!(closed.contains(line), "{line}\n{closed}");
        }
        assert!(!closed.contains("certresolver") && !closed.contains("https://"));
        // with HTTPS over the VPN: redirect, the restriction on 443 too, the DNS-proved certificate, and the way back
        let safe = Marker { vpn_https: true, vpn_only: true, domain: open.domain.clone(), reach: open.reach.clone(), template: "gitea".into(), https: true, port: 3000, ..Default::default() };
        let secure = retarget(t, "x", &closed, &shut, &safe, "10.88.0.1", "").unwrap();
        for line in ["routers.cat-x.middlewares=cat-x-vpn,tc-https@docker", "routers.cat-x-tls.middlewares=cat-x-vpn", "routers.cat-x-tls.tls.certresolver=ledns", "ROOT_URL=https://git.example.com"] {
            assert!(secure.contains(line), "{line}\n{secure}");
        }
        assert_eq!(retarget(t, "x", &secure, &safe, &shut, "10.88.0.1", "").unwrap(), closed);
        // the same as installing it VPN only, and the way back restores the file exactly
        assert_eq!(closed, render(t, &Options { domain: &open.domain, https: true, reach: "both", vpn_only: true, ..options(3000) }, &secrets()));
        assert_eq!(retarget(t, "x", &closed, &shut, &open, "10.0.0.2", "").unwrap(), yaml);
        assert!(retarget(t, "x", "services: {}", &open, &shut, "10.0.0.2", "").is_none());
        assert!(ipv6_published(t, &shut).is_empty() && shut.dns_choice() == "vpn");
        assert!(!vpn_capable(template("homeassistant")));
        let vault = template("vaultwarden");
        assert!(vpn_capable(vault) && !lacks_https(vault, "v.example.com", true, true) && !lacks_https(vault, "", false, false) && !lacks_https(t, "", true, false));
        assert!(lacks_https(vault, "v.example.com", true, false) && lacks_https(vault, "", true, true));
    }

    #[test]
    fn settings_change_after_install_and_credentials_can_be_read() {
        let t = template("nextcloud");
        let old = Marker { template: "nextcloud".into(), port: 8090, reach: "both".into(), ..Default::default() };
        let new = Marker { template: "nextcloud".into(), domain: "files.example.com".into(), https: true, port: 8091, reach: "both".into(), ..Default::default() };
        let yaml = render(t, &options(8090), &secrets());
        let changed = retarget(t, "x", &yaml, &old, &new, "10.0.0.2", "").unwrap();
        // exactly what installing with these settings would have written, passwords included
        assert_eq!(changed, render(t, &Options { domain: &new.domain, https: true, reach: "both", ..options(8091) }, &secrets()));
        assert_eq!(credentials("nextcloud", &changed).iter().find(|c| c.0 == "Admin password").map(|c| c.1.as_str()), Some("s3"));
        let live = render(template(LIVEKIT), &options(7880), &secrets());
        assert!(credentials(LIVEKIT, &live).contains(&("API secret".to_string(), "s1".to_string())));
        assert!(credentials("jellyfin", &render(template("jellyfin"), &options(8096), &secrets())).is_empty());
    }

    #[test]
    fn installed_state() {
        let want = ["db", "web"];
        let c = |service: &str, state: &str, status: &str| (service.to_string(), state.to_string(), status.to_string());
        let (db, web) = (c("db", "running", "Up 1 hour"), c("web", "running", "Up 1 hour (healthy)"));
        assert_eq!(state(&want, &[db.clone(), web.clone()]), "running");
        assert_eq!(state(&want, &[]), "removed");
        assert_eq!(state(&want, &[db.clone()]), "partly running"); // one container deleted
        assert_eq!(state(&want, &[db.clone(), c("web", "exited", "Exited (0)")]), "partly running");
        assert_eq!(state(&want, &[c("db", "exited", "Exited (0)"), c("web", "exited", "Exited (137)")]), "stopped");
        assert_eq!(state(&want, &[db.clone(), c("web", "restarting", "Restarting (1)")]), "restarting");
        assert_eq!(state(&want, &[db, c("web", "running", "Up 1 hour (unhealthy)")]), "unhealthy");
    }

    #[test]
    fn templates_render() {
        let s = secrets();
        for t in TEMPLATES {
            assert!(t.compose.trim_end().ends_with("{{expose}}"), "{} must end with expose", t.id);
            for recording in [false, true] {
                let y = render(t, &Options { recording, ..options(t.host_port) }, &s);
                assert!(!y.contains("{{"), "{} leaves a placeholder", t.id);
            }
        }
        let y = render(template("jellyfin"), &Options { name: "media", domain: "tv.example.com", https: true, ..options(8096) }, &s);
        assert!(y.contains("      - \"8096:8096\"\n"));
        assert!(y.contains("traefik.http.routers.cat-media-tls.tls.certresolver=le"));
        assert!(y.contains("networks:\n  techomato:\n    external: true"));
        let y = render(template("nextcloud"), &Options { host_ip6: "2405::1", ..options(8090) }, &s);
        assert!(y.contains("OVERWRITEPROTOCOL=http") && y.contains("NEXTCLOUD_ADMIN_PASSWORD=s3"));
        assert!(y.contains("NEXTCLOUD_TRUSTED_DOMAINS= 10.0.0.2 [2405::1] localhost"));
        assert!(render(template("homeassistant"), &options(8123), &s).contains("network_mode: host"));
    }

    #[test]
    fn every_published_port_follows_the_choice() {
        let y = render(template("syncthing"), &Options { reach: "ipv6", ..options(8384) }, &secrets());
        for line in ["\"[::]:8384:8384\"", "\"[::]:22000:22000/tcp\"", "\"[::]:22000:22000/udp\"", "\"[::]:21027:21027/udp\""] {
            assert!(y.contains(line), "{line} missing in {y}");
        }
        let y = render(template("gitea"), &Options { reach: "ipv4", ..options(3000) }, &secrets());
        assert!(y.contains("\"0.0.0.0:3000:3000\"") && y.contains("\"0.0.0.0:2222:22\""));
    }

    #[test]
    fn livekit() {
        let lk = template("livekit");
        let y = render(lk, &options(7880), &secrets());
        assert!(y.contains("use_external_ip: false") && !y.contains("egress") && !y.contains("redis") && !y.contains("excludes"));
        assert!(y.contains("techomato: s1") && y.contains("network_mode: host"));
        let y = render(lk, &Options { recording: true, ..options(7880) }, &secrets());
        assert!(y.contains("livekit/egress") && y.contains("127.0.0.1:7879:6379") && y.contains("- /srv/apps/x/recordings:/out"));
        assert_eq!(y.matches("password: s2").count(), 2);
        // a real public IPv4 behind the router is looked up, unless IPv4 was not chosen
        assert!(rtc("both", true).contains("use_external_ip: true") && rtc("ipv6", true).contains("use_external_ip: false"));
        assert!(rtc("ipv4", false).contains("::/0") && rtc("ipv6", false).contains("0.0.0.0/0") && !rtc("", false).contains("excludes"));
        let r = host_route("lk", "lk.example.com", true, 7880);
        assert_eq!(r["http"]["services"]["cat-lk"]["loadBalancer"]["servers"][0]["url"], "http://host.docker.internal:7880");
        assert_eq!(r["http"]["routers"]["cat-lk"]["middlewares"][0], "tc-https@docker");
        assert_eq!(r["http"]["routers"]["cat-lk-tls"]["tls"]["certResolver"], "le");
    }

    #[test]
    fn old_recordings_are_deleted() {
        let dir = std::env::temp_dir().join(format!("tc-rec-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("exam/anna")).unwrap();
        std::fs::write(dir.join("exam/anna/cam.webm"), "x").unwrap();
        let now = std::time::SystemTime::now();
        delete_older(&dir, now - std::time::Duration::from_secs(60));
        assert!(dir.join("exam/anna/cam.webm").exists());
        delete_older(&dir, now + std::time::Duration::from_secs(60));
        assert!(!dir.join("exam").exists() && dir.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn removed_recordings_keep_their_settings() {
        let m = |recording, keep_days| Marker { recording, keep_days, ..Default::default() };
        let all = with_retired(vec![("a".into(), m(true, 1)), ("b".into(), m(false, 0))], vec![("a".into(), m(true, 9)), ("b".into(), m(true, 7)), ("c".into(), m(true, 5))]);
        assert_eq!(all.iter().map(|(n, x)| (n.as_str(), x.keep_days)).collect::<Vec<_>>(), [("a", 1), ("b", 7), ("c", 5)]);
    }

    #[test]
    fn catalog_ports_over_ipv6() {
        let m = |domain: &str, reach: &str| Marker { port: 3000, domain: domain.into(), reach: reach.into(), ..Default::default() };
        let rules = |domain, reach| ipv6_rules(template("gitea"), "g", &m(domain, reach), true).iter().map(|a| a.join(" ")).collect::<Vec<_>>();
        let host = |port| format!("delete allow proto tcp from 2000::/3 to any port {port}");
        assert_eq!(rules("", "both"), [host(3000), host(2222)]);
        // with a domain the web port stays shut, and SSH never opens the server's own port 22
        assert_eq!(rules("git.example.com", "ipv6"), [host(2222), "route delete allow proto tcp from 2000::/3 to any port 22".into()]);
        assert!(rules("", "ipv4").is_empty() && rules("", "").is_empty());
        let sync = ipv6_published(template("syncthing"), &Marker { port: 8384, reach: "both".into(), ..Default::default() });
        assert_eq!(sync, [(8384, 8384, "tcp"), (22000, 22000, "tcp"), (22000, 22000, "udp"), (21027, 21027, "udp")]);
    }

    /// writes the compose files the local end-to-end check starts: cargo test dump_livekit -- --ignored
    #[test]
    #[ignore]
    fn dump_livekit() {
        let out = std::env::var("TC_OUT").unwrap();
        let data = std::env::var("TC_DATA").unwrap();
        for reach in ["both", "ipv6"] {
            let y = render(template("livekit"), &Options { data: &data, recording: true, reach, ..options(7880) }, &secrets_long());
            std::fs::write(format!("{out}/livekit-{reach}.yaml"), y).unwrap();
        }
    }
    fn secrets_long() -> [String; 3] { ["secretsecretsecretsecretsecret12".into(), "redispass0123456789".into(), "x".into()] }
}
