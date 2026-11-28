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
    /// placeholders: {{name}} {{data}} {{domain}} {{url}} {{host_ip}} {{secret1..3}} {{secure}}; the web service
    /// must come last and end with {{expose}}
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
        notes: "Sign in as admin with the password below. The first start takes a minute or two.",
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
      - NEXTCLOUD_TRUSTED_DOMAINS={{domain}} {{host_ip}} localhost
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
        notes: "Browsers only allow the web vault over HTTPS, so give it a domain (or use it at http://localhost on this server). Admin page: /admin with the token below.",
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
];

#[derive(Deserialize)]
pub struct InstallReq { name: String, #[serde(default)] domain: String, #[serde(default)] https: bool, port: Option<u16> }

#[derive(Serialize, Deserialize)]
struct Marker { template: String, domain: String, https: bool, port: u16 }

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }
fn err(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

/// Lines inserted at the end of the web service, plus the top-level networks block when routed by domain.
fn expose(t: &Template, name: &str, host_port: u16, domain: &str, https: bool) -> String {
    if t.host_network { return "    network_mode: host\n".into(); }
    let mut s = String::from("    ports:\n");
    s.push_str(&format!("      - \"{host_port}:{}\"\n", t.port));
    for p in t.extra_ports { s.push_str(&format!("      - \"{p}\"\n")); }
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
        if https {
            l.extend([
                format!("traefik.http.routers.{r}.middlewares=tc-https@docker"),
                format!("traefik.http.routers.{r}-tls.rule=Host(`{domain}`)"),
                format!("traefik.http.routers.{r}-tls.entrypoints=websecure"),
                format!("traefik.http.routers.{r}-tls.service={r}"),
                format!("traefik.http.routers.{r}-tls.tls.certresolver=le"),
            ]);
        }
        for x in l { s.push_str(&format!("      - \"{x}\"\n")); }
        s.push_str("networks:\n  techomato:\n    external: true\n");
    }
    s
}

pub fn render(t: &Template, name: &str, data: &str, domain: &str, https: bool, host_port: u16, host_ip: &str, secrets: &[String; 3]) -> String {
    let scheme = if https && !domain.is_empty() { "https" } else { "http" };
    let url = if domain.is_empty() { format!("http://{host_ip}:{host_port}") } else { format!("{scheme}://{domain}") };
    let mut s = t.compose.to_string();
    for (k, v) in [
        ("{{expose}}", expose(t, name, host_port, domain, https)), ("{{name}}", name.into()), ("{{data}}", data.into()),
        ("{{domain}}", domain.into()), ("{{url}}", url), ("{{scheme}}", scheme.into()), ("{{host_ip}}", host_ip.into()),
        ("{{secure}}", (scheme == "https").to_string()),
        ("{{secret1}}", secrets[0].clone()), ("{{secret2}}", secrets[1].clone()), ("{{secret3}}", secrets[2].clone()),
    ] { s = s.replace(k, &v); }
    s
}

fn marker_path(name: &str) -> std::path::PathBuf { crate::containers::compose_dir(name).join("catalog.json") }

pub async fn list() -> Json<Value> {
    let installed: Vec<Value> = std::fs::read_dir(crate::store::data_dir().join("compose")).map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let m: Marker = serde_json::from_str(&std::fs::read_to_string(marker_path(&name)).ok()?).ok()?;
        Some(json!({ "name": name, "template": m.template, "domain": m.domain, "https": m.https, "port": m.port }))
    }).collect()).unwrap_or_default();
    Json(json!({
        "templates": TEMPLATES.iter().map(|t| json!({ "id": t.id, "name": t.name, "category": t.category, "description": t.description,
            "port": t.host_port, "domains": !t.host_network })).collect::<Vec<_>>(),
        "installed": installed,
    }))
}

async fn host_ip() -> String {
    let route = run("ip", &["-4", "route", "get", "1.1.1.1"]).await.unwrap_or_default();
    route.split_whitespace().skip_while(|w| *w != "src").nth(1).unwrap_or("localhost").to_string()
}

/// Generates the compose project, creates the data folder and starts it. Returns credentials once.
pub async fn install(State(s): State<crate::store::Store>, Path(id): Path<String>, Json(r): Json<InstallReq>) -> ApiResult<Json<Value>> {
    let t = TEMPLATES.iter().find(|t| t.id == id).ok_or((StatusCode::NOT_FOUND, "no such template".to_string()))?;
    if !crate::apps::valid_app_name(&r.name) { return Err(bad("Name: lowercase letters, digits and dashes")); }
    let dir = crate::containers::compose_dir(&r.name);
    if dir.exists() { return Err((StatusCode::CONFLICT, "a project with that name already exists".into())); }
    let domain = r.domain.trim().to_lowercase();
    if !domain.is_empty() && (t.host_network || !crate::apps::valid_domain(&domain)) { return Err(bad(if t.host_network { "This service can't use a domain" } else { "Invalid domain" })); }
    let port = r.port.unwrap_or(t.host_port);
    if port < 1024 || [80, 443, 8082].contains(&port) { return Err(bad("Choose a port from 1024 up (not 8082)")); }
    let mut needed: Vec<u16> = if t.host_network { vec![t.port] } else { vec![port] };
    needed.extend(t.extra_ports.iter().filter(|p| p.ends_with("/tcp") || !p.contains('/')).filter_map(|p| p.split(':').next()?.parse::<u16>().ok()));
    for p in needed {
        if std::net::TcpListener::bind(("0.0.0.0", p)).is_err() { return Err((StatusCode::CONFLICT, format!("Port {p} is already in use — choose another"))); }
    }

    let data = format!("/srv/apps/{}", r.name);
    std::fs::create_dir_all(&data).map_err(err)?;
    if let Some(uid) = t.owner { run("chown", &["-R", &format!("{uid}:{uid}"), &data]).await?; }
    if !domain.is_empty() { crate::apps::ensure_proxy(&s, false).await?; }
    let secrets = [random_secret(32), random_secret(32), random_secret(20)];
    let yaml = render(t, &r.name, &data, &domain, r.https, port, &host_ip().await, &secrets);
    std::fs::create_dir_all(&dir).map_err(err)?;
    let file = dir.join("compose.yaml");
    crate::store::write_private(&file, yaml.as_bytes()).map_err(err)?;
    let marker = Marker { template: t.id.into(), domain: domain.clone(), https: r.https, port };
    std::fs::write(marker_path(&r.name), serde_json::to_vec(&marker).map_err(err)?).map_err(err)?;
    let f = file.to_string_lossy().into_owned();
    if let Err(e) = run("docker", &["compose", "-p", &r.name, "-f", &f, "up", "-d"]).await {
        let _ = std::fs::remove_dir_all(&dir); // keep the data folder; nothing in it is lost
        return Err(e);
    }
    let mut creds = serde_json::Map::new();
    match t.id {
        "nextcloud" => { creds.insert("Admin user".into(), json!("admin")); creds.insert("Admin password".into(), json!(secrets[2])); }
        "vaultwarden" => { creds.insert("Admin token".into(), json!(secrets[0])); }
        _ => {}
    }
    let url = if domain.is_empty() { format!("http://<server-ip>:{}", if t.host_network { t.port } else { port }) } else { format!("{}://{domain}", if r.https { "https" } else { "http" }) };
    Ok(Json(json!({ "url": url, "data": data, "credentials": creds, "notes": t.notes.replace("{{data}}", &data) })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_render() {
        let s = [String::from("s1"), String::from("s2"), String::from("s3")];
        for t in TEMPLATES {
            assert!(t.compose.trim_end().ends_with("{{expose}}"), "{} must end with expose", t.id);
            let y = render(t, "x", "/srv/apps/x", "", false, t.host_port, "10.0.0.2", &s);
            assert!(!y.contains("{{"), "{} leaves a placeholder", t.id);
        }
        let jf = TEMPLATES.iter().find(|t| t.id == "jellyfin").unwrap();
        let y = render(jf, "media", "/srv/apps/media", "tv.example.com", true, 8096, "10.0.0.2", &s);
        assert!(y.contains("      - \"8096:8096\"\n"));
        assert!(y.contains("traefik.http.routers.cat-media-tls.tls.certresolver=le"));
        assert!(y.contains("networks:\n  techomato:\n    external: true"));
        let nc = TEMPLATES.iter().find(|t| t.id == "nextcloud").unwrap();
        let y = render(nc, "cloud", "/d", "", false, 8090, "10.0.0.2", &s);
        assert!(y.contains("OVERWRITEPROTOCOL=http") && y.contains("NEXTCLOUD_ADMIN_PASSWORD=s3"));
        let ha = TEMPLATES.iter().find(|t| t.id == "homeassistant").unwrap();
        assert!(render(ha, "home", "/d", "", false, 8123, "h", &s).contains("network_mode: host"));
    }
}
