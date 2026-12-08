//! Managed databases, each a container with its own volume on the private `techomato` network.
use crate::apps::NET;
use crate::cmd::{ApiResult, run};
use crate::store::{Store, data_dir, now, random_secret};
use axum::{Json, extract::{Path, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::process::Stdio;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Database {
    pub name: String,
    pub engine: String,
    pub version: String,
    pub user: String,
    pub password: String,
    pub database: String,
    /// Host port published on 127.0.0.1 (or all interfaces when `public`); 0 = private network only.
    pub host_port: u16,
    pub public: bool,
    pub memory: String,
    pub created: u64,
    /// primary runs with binary logs / replica-set mode so read replicas can follow it
    pub replication: bool,
    /// when `public`: "ipv4", "ipv6" or "both". Empty is IPv4 only, as databases made public earlier were.
    pub reach: String,
    /// when `public`: refuse every network connection that is not encrypted, apps on this server included.
    /// False for databases made before there was a choice.
    pub require_tls: bool,
    /// other computers connect only through the VPN (the port is published on the VPN address, never with `public`)
    pub vpn_only: bool,
}

impl Database {
    /// Redis needs no switch: other computers only ever reach its TLS port.
    pub fn requires_tls(&self) -> bool { self.public && self.require_tls && self.engine != "redis" }

    /// Where the port is published on this server (`docker run -p` values).
    fn publications(&self) -> Vec<String> {
        if self.host_port == 0 { return vec![]; }
        let spec = format!("{}:{}", self.host_port, published_port(self));
        if self.public { vec![crate::ipv6::publish(self.families(), &spec)] }
        else if self.vpn_only { vec![format!("127.0.0.1:{spec}"), format!("{}:{spec}", crate::network::VPN_SERVER_IP)] }
        else { vec![format!("127.0.0.1:{spec}")] }
    }

    /// VPN only replaces "from other computers", and needs a port to publish.
    fn settle(&mut self) {
        if !self.vpn_only { return; }
        (self.public, self.require_tls) = (false, false);
        if self.host_port == 0 { self.host_port = engine(&self.engine).map(|e| e.port).unwrap_or(0); }
    }

    /// The address families other computers may use.
    pub fn families(&self) -> &str { if self.reach.is_empty() { "ipv4" } else { &self.reach } }
}

struct Engine { image: &'static str, port: u16, data: &'static str, versions: &'static [&'static str], ext: &'static str }

fn engine(e: &str) -> Option<Engine> {
    Some(match e {
        "postgres" => Engine { image: "postgres", port: 5432, data: "/var/lib/postgresql/data", versions: &["17", "16", "15", "14"], ext: "dump" },
        "mysql" => Engine { image: "mysql", port: 3306, data: "/var/lib/mysql", versions: &["8.4", "8.0"], ext: "sql" },
        "mariadb" => Engine { image: "mariadb", port: 3306, data: "/var/lib/mysql", versions: &["11.4", "10.11"], ext: "sql" },
        "mongo" => Engine { image: "mongo", port: 27017, data: "/data/db", versions: &["8.0", "7.0"], ext: "archive" },
        "redis" => Engine { image: "redis", port: 6379, data: "/data", versions: &["7.4", "7.2"], ext: "rdb" },
        _ => return None,
    })
}

fn cname(n: &str) -> String { format!("tc-db-{n}") }
fn err500(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }
fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }

/// `tls`: the client must encrypt (used for the address other computers connect to). The certificate is
/// self-signed, so clients encrypt without verifying it unless they pin the certificate shown in the app.
fn url(d: &Database, host: &str, port: u16, tls: bool) -> String {
    let (u, p, db) = (&d.user, &d.password, &d.database);
    match (d.engine.as_str(), tls) {
        ("postgres", false) => format!("postgresql://{u}:{p}@{host}:{port}/{db}"),
        ("postgres", true) => format!("postgresql://{u}:{p}@{host}:{port}/{db}?sslmode=require"),
        ("mysql" | "mariadb", false) => format!("mysql://{u}:{p}@{host}:{port}/{db}"),
        ("mysql" | "mariadb", true) => format!("mysql://{u}:{p}@{host}:{port}/{db}?ssl-mode=REQUIRED"),
        // directConnection: once it is a replica set, drivers would otherwise chase container hostnames
        ("mongo", false) => format!("mongodb://{u}:{p}@{host}:{port}/{db}?authSource=admin&directConnection=true"),
        ("mongo", true) => format!("mongodb://{u}:{p}@{host}:{port}/{db}?authSource=admin&directConnection=true&tls=true&tlsAllowInvalidCertificates=true"),
        (_, false) => format!("redis://:{p}@{host}:{port}/0"),
        (_, true) => format!("rediss://:{p}@{host}:{port}/0"),
    }
}

/// Redis serves TLS on its own port; the other engines accept TLS on their usual port.
const REDIS_TLS_PORT: u16 = 6380;

/// True when this database's internet rule names `port`.
pub fn publishes(d: &Database, port: u16) -> bool { d.public && d.host_port > 0 && published_port(d) == port }

/// Container-side port that a database publishes (what the firewall rule must name).
fn published_port(d: &Database) -> u16 {
    if d.engine == "redis" && d.public { REDIS_TLS_PORT } else { engine(&d.engine).map(|e| e.port).unwrap_or(0) }
}

fn tls_dir(name: &str) -> std::path::PathBuf { data_dir().join("db-tls").join(name) }

/// Self-signed certificate for a database reachable from other computers, readable only by the
/// database's own user inside the container (uid 999 in all five official images).
async fn ensure_tls(d: &Database) -> ApiResult<std::path::PathBuf> {
    let dir = tls_dir(&d.name);
    let (crt, key, pem) = (dir.join("server.crt"), dir.join("server.key"), dir.join("server.pem"));
    if !pem.exists() {
        crate::store::private_dir(&dir).map_err(err500)?;
        run("openssl", &["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "3650", "-subj", &format!("/CN={}", d.name),
            "-keyout", &key.to_string_lossy(), "-out", &crt.to_string_lossy()]).await?;
        let both = [std::fs::read(&crt).map_err(err500)?, std::fs::read(&key).map_err(err500)?].concat();
        crate::store::write_private(&pem, &both).map_err(err500)?;
    }
    let hba = dir.join("pg_hba.conf");
    if d.engine == "postgres" { std::fs::write(&hba, PG_HBA_TLS).map_err(err500)?; }
    #[cfg(unix)]
    for f in [&dir, &crt, &key, &pem].into_iter().chain(hba.exists().then_some(&hba)) {
        use std::os::unix::fs::PermissionsExt;
        std::os::unix::fs::chown(f, Some(999), Some(999)).map_err(err500)?;
        let mode = if *f == crt || *f == hba { 0o644 } else if *f == dir { 0o700 } else { 0o600 };
        std::fs::set_permissions(f, std::fs::Permissions::from_mode(mode)).map_err(err500)?;
    }
    Ok(dir)
}

/// PostgreSQL's access list while encryption is required: unencrypted only from inside its own container.
const PG_HBA_TLS: &str = "# Managed by Techomato Cloud: used while this database requires encryption
local all all trust
local replication all trust
host all all 127.0.0.1/32 trust
host all all ::1/128 trust
host replication all 127.0.0.1/32 trust
hostssl all all all scram-sha-256
hostssl replication all all scram-sha-256
";

/// Opens or closes the firewall for a public database's port. A port another public database
/// still uses stays open.
async fn sync_firewall(s: &Store, d: &Database, open: bool) {
    let port = published_port(d);
    if open { return crate::network::open_docker_port(port, &format!("techomato database {}", d.name)).await; }
    let shared = s.lock().await.databases.values().any(|x| x.name != d.name && x.public && x.host_port > 0 && published_port(x) == port);
    if !shared { crate::network::close_docker_port(s, port).await; }
}

/// Firewall rules for every public database; run at start so existing ones follow the Docker firewall hook.
pub async fn open_public_ports(s: &Store) {
    let dbs: Vec<Database> = s.lock().await.databases.values().filter(|d| d.public && d.host_port > 0).cloned().collect();
    for d in dbs { sync_firewall(s, &d, true).await; }
}

#[derive(PartialEq, Clone, Copy)]
enum Role { Primary, Replica }

fn key_file(name: &str) -> std::path::PathBuf { data_dir().join("db-keys").join(format!("{name}.key")) }

/// Extra server flags: binary logs / GTIDs (MySQL, MariaDB) or replica-set mode (MongoDB).
fn server_args(d: &Database, role: Role) -> Vec<String> {
    let mut a = replication_args(d, role);
    // MongoDB listens on IPv4 only unless told otherwise; the others listen on both already
    if d.engine == "mongo" && d.public && crate::ipv6::includes(d.families(), "ipv6") {
        a.push("--ipv6".into());
        if !a.iter().any(|x| x == "--bind_ip_all") { a.push("--bind_ip_all".into()); }
    }
    let v = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    // TLS whenever other computers can connect; certificates are mounted at /tls
    if d.public {
        a.extend(match d.engine.as_str() {
            "postgres" => {
                let mut p = v(&["-c", "ssl=on", "-c", "ssl_cert_file=/tls/server.crt", "-c", "ssl_key_file=/tls/server.key"]);
                if d.requires_tls() { p.extend(v(&["-c", "hba_file=/tls/pg_hba.conf"])); }
                p
            }
            "mysql" | "mariadb" => {
                let mut p = v(&["--ssl-cert=/tls/server.crt", "--ssl-key=/tls/server.key"]);
                // Core's own commands use the local socket, which counts as secure
                if d.requires_tls() { p.push("--require-secure-transport=ON".into()); }
                p
            }
            // preferTLS keeps Core's local mongosh calls working; members accept each other's self-signed certificate
            "mongo" => v(&["--tlsMode", if d.requires_tls() { "requireTLS" } else { "preferTLS" }, "--tlsCertificateKeyFile", "/tls/server.pem",
                // MongoDB refuses TLS without a certificate authority; clients still need no certificate of their own
                "--tlsCAFile", "/tls/server.crt", "--tlsAllowConnectionsWithoutCertificates", "--tlsAllowInvalidCertificates", "--tlsAllowInvalidHostnames"]),
            _ => vec!["--tls-port".into(), REDIS_TLS_PORT.to_string(), "--tls-cert-file".into(), "/tls/server.crt".into(),
                      "--tls-key-file".into(), "/tls/server.key".into(), "--tls-auth-clients".into(), "no".into()],
        });
    }
    a
}

/// Binary logs / GTIDs (MySQL, MariaDB) or replica-set mode (MongoDB) so read replicas can follow.
fn replication_args(d: &Database, role: Role) -> Vec<String> {
    if role == Role::Primary && !d.replication { return vec![]; }
    let id = if role == Role::Primary { "1" } else { "2" };
    let v = |a: &[&str]| a.iter().map(|x| x.to_string()).collect();
    match d.engine.as_str() {
        "mysql" => {
            let mut a: Vec<String> = v(&["--log-bin=mysql-bin", "--gtid-mode=ON", "--enforce-gtid-consistency=ON"]);
            a.push(format!("--server-id={id}"));
            if role == Role::Replica { a.push("--read-only=ON".into()); }
            a
        }
        "mariadb" => {
            let mut a: Vec<String> = v(&["--log-bin=mysql-bin", "--binlog-format=ROW", "--log-slave-updates=ON"]);
            a.push(format!("--server-id={id}"));
            if role == Role::Replica { a.push("--read-only=ON".into()); }
            a
        }
        "mongo" => v(&["--replSet", "rs0", "--keyFile", "/etc/mongo-keyfile", "--bind_ip_all"]),
        _ => vec![],
    }
}

/// VPN only drops a public database's TLS: what would break by that, and what to do first.
fn vpn_blocker(d: &Database, has_replica: bool) -> Option<&'static str> {
    if !d.public { return None; }
    if d.requires_tls() { return Some("Apps that use this database's address would stop connecting: VPN only switches TLS off. First choose \"Make optional\" under Encryption, give your apps the new \"From apps\" address, then make it VPN only."); }
    has_replica.then_some("Remove the read replica first, then make the database VPN only and add the replica again")
}

async fn start_container(d: &Database) -> ApiResult<()> { start_as(d, Role::Primary).await }

async fn start_as(d: &Database, role: Role) -> ApiResult<()> {
    let e = engine(&d.engine).ok_or(bad("unknown engine"))?;
    let _ = run("docker", &["network", "create", NET]).await;
    let c = if role == Role::Primary { cname(&d.name) } else { replica(&d.name) };
    let label = if role == Role::Primary { format!("techomato.db={}", d.name) } else { format!("techomato.db-replica={}", d.name) };
    let mut args: Vec<String> = vec![
        "run".into(), "-d".into(), "--name".into(), c.clone(), "--restart".into(), "unless-stopped".into(), "--log-driver".into(), "local".into(),
        "--network".into(), NET.into(), "--label".into(), label,
        "-v".into(), format!("{c}:{}", e.data),
    ];
    if d.engine == "mongo" && (d.replication || role == Role::Replica) {
        args.extend(["-v".into(), format!("{}:/etc/mongo-keyfile:ro", key_file(&d.name).to_string_lossy())]);
    }
    if d.public {
        args.extend(["-v".into(), format!("{}:/tls:ro", ensure_tls(d).await?.to_string_lossy())]);
    }
    if role == Role::Primary {
        for bound in d.publications() { args.extend(["-p".into(), bound]); }
    }
    if !d.memory.is_empty() { args.extend(["--memory".into(), d.memory.clone()]); }
    let env: Vec<(&str, &str)> = match d.engine.as_str() {
        "postgres" => vec![("POSTGRES_USER", &d.user), ("POSTGRES_PASSWORD", &d.password), ("POSTGRES_DB", &d.database)],
        "mysql" => vec![("MYSQL_ROOT_PASSWORD", &d.password), ("MYSQL_USER", &d.user), ("MYSQL_PASSWORD", &d.password), ("MYSQL_DATABASE", &d.database)],
        "mariadb" => vec![("MARIADB_ROOT_PASSWORD", &d.password), ("MARIADB_USER", &d.user), ("MARIADB_PASSWORD", &d.password), ("MARIADB_DATABASE", &d.database)],
        "mongo" => vec![("MONGO_INITDB_ROOT_USERNAME", &d.user), ("MONGO_INITDB_ROOT_PASSWORD", &d.password), ("MONGO_INITDB_DATABASE", &d.database)],
        _ => vec![],
    };
    // a MongoDB secondary gets its users from the primary by initial sync, so it must not initialise itself
    let env = if d.engine == "mongo" && role == Role::Replica { vec![] } else { env };
    for (k, v) in env { args.extend(["-e".into(), format!("{k}={v}")]); }
    args.push(format!("{}:{}", e.image, d.version));
    if d.engine == "redis" { args.extend(["redis-server".into(), "--requirepass".into(), d.password.clone()]); }
    args.extend(server_args(d, role));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run("docker", &refs).await.map(|_| ())
}

pub async fn list(State(s): State<Store>, axum::Extension(id): axum::Extension<crate::auth::Identity>) -> Json<Value> {
    let st = run("docker", &["ps", "-a", "--filter", "label=techomato.db", "--format", "{{.Label \"techomato.db\"}}\t{{.State}}\t{{.Status}}"]).await.unwrap_or_default();
    let stats = run("docker", &["stats", "--no-stream", "--format", "{{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}"]).await.unwrap_or_default();
    let host = crate::network::local_ip().await.unwrap_or_else(|| "this-server".into());
    let host6 = crate::dns::addresses().await.1.map(|ip| format!("[{ip}]"));
    let d = s.lock().await;
    let viewer = id.role == "viewer";
    Json(json!(d.databases.values().map(|db| {
        let masked = Database { password: "••••••".into(), ..db.clone() };
        let db = if viewer { &masked } else { db };
        let line = st.lines().find(|l| l.split('\t').next() == Some(&db.name)).unwrap_or("");
        let mut p = line.split('\t').skip(1);
        let stat = stats.lines().find(|l| l.split('\t').next() == Some(&cname(&db.name)));
        let port = engine(&db.engine).map(|e| e.port).unwrap_or(0);
        json!({
            "db": db,
            "state": p.next().unwrap_or("missing"),
            "status": p.next().unwrap_or(""),
            "stats": stat.map(|l| l.split('\t').skip(1).collect::<Vec<_>>().join(" · ")),
            "internal_url": url(db, &cname(&db.name), port, db.requires_tls()),
            "external_url": (db.host_port > 0 && (!db.public || crate::ipv6::includes(db.families(), "ipv4")))
                .then(|| if db.public { url(db, &host, db.host_port, true) }
                    else { url(db, if db.vpn_only { crate::network::VPN_SERVER_IP } else { "localhost" }, db.host_port, false) }),
            "external_url_ipv6": host6.as_ref().filter(|_| db.public && db.host_port > 0 && crate::ipv6::includes(db.families(), "ipv6"))
                .map(|h| url(db, h, db.host_port, true)),
            "tls_cert": if db.public { std::fs::read_to_string(tls_dir(&db.name).join("server.crt")).ok() } else { None },
            "versions": engine(&db.engine).map(|e| e.versions).unwrap_or(&[]),
        })
    }).collect::<Vec<_>>()))
}

pub async fn engines() -> Json<Value> {
    Json(json!(["postgres", "mysql", "mariadb", "mongo", "redis"].iter()
        .map(|n| json!({ "id": n, "versions": engine(n).unwrap().versions, "port": engine(n).unwrap().port }))
        .collect::<Vec<_>>()))
}

#[derive(Deserialize)]
pub struct CreateReq { name: String, engine: String, version: Option<String>, host_port: Option<u16>, public: Option<bool>, memory: Option<String>, reach: Option<String>, require_tls: Option<bool>, vpn_only: Option<bool> }

/// The database's first user, named after it unless the engine would refuse that name and never start.
fn user_name(engine: &str, name: &str) -> String {
    if name.len() > 16 { return "app".into(); }
    let u = name.replace('-', "_");
    let reserved = match engine {
        "postgres" => u.starts_with("pg_") || u == "public" || u == "none",
        "mysql" | "mariadb" => u == "root",
        _ => false,
    };
    if reserved { format!("db_{u}") } else { u }
}

/// Databases the engine keeps for itself: one of these is either unusable or holds the engine's own tables.
fn reserved_database(engine: &str, database: &str) -> bool {
    match engine {
        "postgres" => ["template0", "template1"].contains(&database),
        "mysql" | "mariadb" => ["mysql", "sys", "information_schema", "performance_schema"].contains(&database),
        _ => false,
    }
}

pub async fn create(State(s): State<Store>, Json(r): Json<CreateReq>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&r.name) { return Err(bad("Name: lowercase letters, digits and dashes")); }
    let e = engine(&r.engine).ok_or(bad("unknown engine"))?;
    if reserved_database(&r.engine, &r.name.replace('-', "_")) { return Err(bad(format!("{} is a name the database engine uses itself. Choose another.", r.name))); }
    let version = r.version.filter(|v| e.versions.contains(&v.as_str())).unwrap_or(e.versions[0].to_string());
    let memory = r.memory.unwrap_or_default();
    if memory.starts_with('-') || memory.contains(char::is_whitespace) { return Err(bad("invalid memory")); }
    let reach = r.reach.unwrap_or_else(|| "both".into());
    if !crate::ipv6::valid_reach(&reach) { return Err(bad("Choose IPv4, IPv6 or both")); }
    if s.lock().await.databases.contains_key(&r.name) { return Err((StatusCode::CONFLICT, "a database with that name exists".into())); }
    let mut d = Database {
        name: r.name.clone(), user: user_name(&r.engine, &r.name), engine: r.engine, version,
        password: random_secret(24),
        database: r.name.replace('-', "_"),
        host_port: r.host_port.unwrap_or(0), public: r.public.unwrap_or(false), memory, created: now(), replication: false, reach,
        require_tls: r.public.unwrap_or(false) && r.require_tls.unwrap_or(true),
        vpn_only: r.vpn_only.unwrap_or(false),
    };
    d.settle();
    if d.vpn_only { crate::network::require_vpn(&s).await?; }
    if let Err(e) = start_container(&d).await {
        // a container that could not start (port taken) would hold the name; without -f a running one is never touched
        let _ = run("docker", &["rm", &cname(&d.name)]).await;
        return Err(e);
    }
    if d.public && d.host_port > 0 { sync_firewall(&s, &d, true).await; }
    s.update(|x| x.databases.insert(d.name.clone(), d)).await.map_err(err500)?;
    Ok(Json(json!({ "ok": true })))
}

/// The options of a database action. The app and scripts may send nothing at all, even while saying it is JSON.
fn options(body: &[u8]) -> ApiResult<Value> {
    if body.is_empty() { return Ok(Value::Null); }
    serde_json::from_slice(body).map_err(|e| bad(format!("invalid options: {e}")))
}

pub async fn action(State(s): State<Store>, Path((name, act)): Path<(String, String)>, body: axum::body::Bytes) -> ApiResult<Json<Value>> {
    let d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    let c = cname(&name);
    match act.as_str() {
        "start" | "stop" | "restart" => { run("docker", &[act.as_str(), &c]).await?; }
        "delete" => {
            // -f: something already gone is fine; anything else keeps the database listed, so nothing is left behind unseen
            let r = replica(&name);
            for x in [&c, &r] { run("docker", &["rm", "-f", x]).await?; }
            for x in [&c, &r] { run("docker", &["volume", "rm", "-f", x]).await?; }
            s.update(|x| x.databases.remove(&name)).await.map_err(err500)?;
            if d.public && d.host_port > 0 { sync_firewall(&s, &d, false).await; }
            let _ = std::fs::remove_dir_all(tls_dir(&name));
        }
        // change version or exposure: recreate the container on the same volume
        "update" => {
            let b = options(&body)?;
            let mut nd = d.clone();
            if let Some(v) = b["version"].as_str() {
                if !engine(&d.engine).is_some_and(|e| e.versions.contains(&v)) { return Err(bad("unsupported version")); }
                // PostgreSQL cannot open another major version's files; only going back to the files' own version helps
                if d.engine == "postgres" && v != d.version {
                    let data = run("docker", &["run", "--rm", "-v", &format!("{c}:/d:ro"), &format!("postgres:{}", d.version), "cat", "/d/PG_VERSION"]).await?;
                    if data.trim() != v { return Err(bad(format!("This data belongs to PostgreSQL {}. To change major version, create a new database and move the data with a dump.", data.trim()))); }
                }
                nd.version = v.into();
            }
            if let Some(p) = b["host_port"].as_u64() { nd.host_port = p as u16; }
            if let Some(p) = b["public"].as_bool() { nd.public = p; }
            if let Some(x) = b["reach"].as_str() {
                if !crate::ipv6::valid_reach(x) { return Err(bad("Choose IPv4, IPv6 or both")); }
                nd.reach = x.into();
            }
            if let Some(x) = b["require_tls"].as_bool() { nd.require_tls = x; }
            // the two exposures exclude each other: whichever was asked for now wins
            if b["public"].as_bool() == Some(true) { nd.vpn_only = false; }
            if let Some(x) = b["vpn_only"].as_bool() { nd.vpn_only = x; }
            if nd.vpn_only && !d.vpn_only && let Some(why) = vpn_blocker(&d, run("docker", &["inspect", &replica(&name)]).await.is_ok()) {
                return Err(bad(why));
            }
            nd.settle();
            if nd.vpn_only { crate::network::require_vpn(&s).await?; }
            // an existing replica was set up to follow without encryption and would stop following
            if nd.requires_tls() && !d.requires_tls() && run("docker", &["inspect", &replica(&name)]).await.is_ok() {
                return Err(bad("Remove the read replica first, then require encryption and add the replica again"));
            }
            // one stopped on purpose is recreated, then stopped again
            let stopped = run("docker", &["inspect", "-f", "{{.State.Running}}", &c]).await.is_ok_and(|s| s.trim() == "false");
            let _ = run("docker", &["rm", "-f", &c]).await;
            let started = start_container(&nd).await;
            if started.is_err() { let _ = start_container(&d).await; } // put the old one back
            if stopped { let _ = run("docker", &["stop", &c]).await; }
            started?;
            s.update(|x| x.databases.insert(name.clone(), nd.clone())).await.map_err(err500)?;
            let (was, open) = (d.public && d.host_port > 0, nd.public && nd.host_port > 0);
            if was && (!open || published_port(&d) != published_port(&nd)) { sync_firewall(&s, &d, false).await; }
            if open { sync_firewall(&s, &nd, true).await; }
        }
        _ => return Err(bad(format!("unknown action: {act}"))),
    }
    Ok(Json(json!({ "ok": true })))
}

fn backup_dir(name: &str) -> std::path::PathBuf { data_dir().join("db-backups").join(name) }

/// Dumps kept per database on this disk; Restic keeps the longer history.
const KEEP_DUMPS: usize = 14;

/// The dumps to delete: all but the newest. Only names Techomato writes (`<time>.<ext>`), never imported files.
fn old_dumps(names: Vec<String>, ext: &str) -> Vec<String> {
    let mut ours: Vec<(u64, String)> = names.into_iter().filter_map(|n| {
        let t = n.strip_suffix(ext)?.strip_suffix('.')?;
        let at = t.parse::<u64>().ok().filter(|_| t.len() >= 10)?;
        Some((at, n))
    }).collect();
    ours.sort_by(|a, b| b.cmp(a));
    ours.into_iter().skip(KEEP_DUMPS).map(|(_, n)| n).collect()
}

fn prune_dumps(dir: &std::path::Path, ext: &str) {
    let names = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    for n in old_dumps(names, ext) { let _ = std::fs::remove_file(dir.join(n)); }
}

/// `docker exec` arguments for mongodump / mongorestore as the admin user. The password travels in the environment
/// and reaches the tool as a config file: argv is readable by every user of this server.
fn mongo_tool(d: &Database, container: &str, tool: &str, args: &[&str]) -> Vec<String> {
    const WITH_PASSWORD: &str = "exec \"$0\" --config=/dev/fd/3 \"$@\" 3<<END\npassword: \"$TECHOMATO_PW\"\nEND";
    let pw = format!("TECHOMATO_PW={}", d.password);
    // the certificate is self-signed and names the database, not "localhost"
    let tls: &[&str] = if d.requires_tls() { &["--ssl", "--tlsInsecure"] } else { &[] };
    ["exec", "-i", "-e", &pw, container, "sh", "-c", WITH_PASSWORD, tool, "-u", &d.user, "--authenticationDatabase", "admin"]
        .iter().chain(tls).chain(args).map(|s| s.to_string()).collect()
}

/// `docker exec` arguments for mongosh running `js` as the admin user, logging in from the environment (see `mongo_tool`).
fn mongosh(d: &Database, container: &str, env: &[String], js: &str) -> Vec<String> {
    let mut a: Vec<String> = vec!["exec".into(), "-e".into(), format!("TECHOMATO_PW={}", d.password)];
    for e in env { a.extend(["-e".into(), e.clone()]); }
    let login = format!("db.getSiblingDB('admin').auth('{}', process.env.TECHOMATO_PW)", d.user);
    a.extend([container, "mongosh", "--quiet"].map(String::from));
    if d.requires_tls() { a.extend(["--tls", "--tlsAllowInvalidCertificates", "--tlsAllowInvalidHostnames"].map(String::from)); }
    a.extend(["--eval", &login, "--eval", js].map(String::from));
    a
}

/// Runs a command with its output written to `file`; a failed run leaves no file behind.
/// Not `Command::output`: tokio's replaces the redirect with a pipe, and the file stays empty.
async fn into_file(program: &str, args: &[&str], file: &std::path::Path) -> Result<(), String> {
    let out = std::fs::File::create(file).map_err(|e| e.to_string())?;
    let run = async { crate::cmd::command(program, args).stdin(Stdio::null()).stdout(out).stderr(Stdio::piped()).spawn()?.wait_with_output().await };
    let error = match run.await {
        Ok(o) if o.status.success() => return Ok(()),
        Ok(o) => String::from_utf8_lossy(&o.stderr).into_owned(),
        Err(e) => e.to_string(),
    };
    let _ = std::fs::remove_file(file);
    Err(error)
}

/// Dumps a database to /var/lib/techomato/db-backups/<name>/<timestamp>.<ext>.
pub async fn dump(d: &Database) -> Result<String, String> {
    let e = engine(&d.engine).ok_or("unknown engine")?;
    let dir = backup_dir(&d.name);
    crate::store::private_dir(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.{}", now(), e.ext));
    let c = cname(&d.name);
    let pw = format!("MYSQL_PWD={}", d.password);
    let mongo = mongo_tool(d, &c, "mongodump", &["--archive"]);
    let args: Vec<&str> = match d.engine.as_str() {
        "postgres" => vec!["exec", &c, "pg_dump", "-U", &d.user, "-Fc", &d.database],
        // no replication position in a backup: a server that has had a replica refuses to load its own
        "mysql" => vec!["exec", "-e", &pw, &c, "mysqldump", "-uroot", "--single-transaction", "--set-gtid-purged=OFF", "--databases", &d.database],
        "mariadb" => vec!["exec", "-e", &pw, &c, "mariadb-dump", "-uroot", "--single-transaction", "--databases", &d.database],
        "mongo" => mongo.iter().map(String::as_str).collect(),
        _ => {
            run("docker", &["exec", "-e", &format!("REDISCLI_AUTH={}", d.password), &c, "redis-cli", "SAVE"]).await.map_err(|e| e.1)?;
            run("docker", &["cp", &format!("{c}:/data/dump.rdb"), &file.to_string_lossy()]).await.map_err(|e| e.1)?;
            prune_dumps(&dir, e.ext);
            return Ok(file.to_string_lossy().into());
        }
    };
    into_file("docker", &args, &file).await?;
    prune_dumps(&dir, e.ext);
    Ok(file.to_string_lossy().into())
}

pub async fn backup(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    Ok(Json(json!({ "file": dump(&d).await.map_err(err500)? })))
}

pub async fn backups(Path(name): Path<String>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&name) { return Err(bad("invalid name")); }
    let mut files: Vec<Value> = std::fs::read_dir(backup_dir(&name)).map(|d| d.filter_map(|e| e.ok()).map(|e| {
        json!({ "file": e.file_name().to_string_lossy(), "size": e.metadata().map(|m| m.len()).unwrap_or(0) })
    }).collect()).unwrap_or_default();
    files.sort_by(|a, b| b["file"].as_str().cmp(&a["file"].as_str()));
    Ok(Json(json!({ "dir": backup_dir(&name), "files": files })))
}

/// Restores a dump from this database's backup folder (copy files there to import them).
pub async fn restore(State(s): State<Store>, Path(name): Path<String>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    let f = b["file"].as_str().unwrap_or_default();
    if f.is_empty() || f.contains('/') || f.contains('\\') || f.starts_with('.') { return Err(bad("pick a file from the backup list")); }
    let path = backup_dir(&name).join(f);
    if path.metadata().is_ok_and(|m| m.len() == 0) { return Err(bad("This dump is empty: earlier versions saved empty files. Make a new dump.")); }
    let c = cname(&name);
    let pw = format!("MYSQL_PWD={}", d.password);
    let mongo = mongo_tool(&d, &c, "mongorestore", &["--archive", "--drop"]);
    let args: Vec<&str> = match d.engine.as_str() {
        "postgres" => vec!["exec", "-i", &c, "pg_restore", "-U", &d.user, "-d", &d.database, "--clean", "--if-exists", "--no-owner"],
        "mysql" => vec!["exec", "-i", "-e", &pw, &c, "mysql", "-uroot"],
        "mariadb" => vec!["exec", "-i", "-e", &pw, &c, "mariadb", "-uroot"],
        "mongo" => mongo.iter().map(String::as_str).collect(),
        _ => {
            run("docker", &["stop", &c]).await?;
            let copied = run("docker", &["cp", &path.to_string_lossy(), &format!("{c}:/data/dump.rdb")]).await;
            run("docker", &["start", &c]).await?; // also when the copy failed: never leave the cache down
            copied?;
            return Ok(Json(json!({ "ok": true })));
        }
    };
    let input = std::fs::File::open(&path).map_err(|e| bad(e.to_string()))?;
    let out = crate::cmd::command("docker", &args).stdin(Stdio::from(input)).output().await.map_err(err500)?;
    if !out.status.success() { return Err(err500(String::from_utf8_lossy(&out.stderr))); }
    Ok(Json(json!({ "ok": true })))
}

/// Adds a database user with a generated password (and, for SQL engines, its own database).
pub async fn add_user(State(s): State<Store>, Path(name): Path<String>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    let user = b["username"].as_str().unwrap_or_default();
    let readonly = b["readonly"].as_bool().unwrap_or(false);
    // identifiers are spliced into SQL, so only plain lowercase identifiers are accepted
    if user.is_empty() || user.len() > 32 || !user.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') || user.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(bad("Username: lowercase letters, digits and underscores"));
    }
    let pass = random_secret(24);
    let c = cname(&name);
    let db = &d.database;
    match d.engine.as_str() {
        "postgres" => {
            let grant = if readonly {
                format!("GRANT CONNECT ON DATABASE {db} TO {user}; GRANT USAGE ON SCHEMA public TO {user}; GRANT SELECT ON ALL TABLES IN SCHEMA public TO {user}; ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT ON TABLES TO {user};")
            } else {
                format!("GRANT ALL PRIVILEGES ON DATABASE {db} TO {user}; GRANT ALL ON SCHEMA public TO {user};")
            };
            let sql = format!("CREATE USER {user} WITH PASSWORD '{pass}'; {grant}");
            run("docker", &["exec", &c, "psql", "-U", &d.user, "-d", db, "-v", "ON_ERROR_STOP=1", "-c", &sql]).await?;
        }
        "mysql" | "mariadb" => {
            let privs = if readonly { "SELECT" } else { "ALL PRIVILEGES" };
            let sql = format!("CREATE USER '{user}'@'%' IDENTIFIED BY '{pass}'; GRANT {privs} ON `{db}`.* TO '{user}'@'%'; FLUSH PRIVILEGES;");
            let cli = if d.engine == "mysql" { "mysql" } else { "mariadb" };
            run("docker", &["exec", "-e", &format!("MYSQL_PWD={}", d.password), &c, cli, "-uroot", "-e", &sql]).await?;
        }
        "mongo" => {
            let role = if readonly { "read" } else { "readWrite" };
            let js = format!("db.getSiblingDB('admin').createUser({{user:'{user}',pwd:process.env.TECHOMATO_NEW_PW,roles:[{{role:'{role}',db:'{db}'}}]}})");
            let args = mongosh(&d, &c, &[format!("TECHOMATO_NEW_PW={pass}")], &js);
            run("docker", &args.iter().map(String::as_str).collect::<Vec<_>>()).await?;
        }
        _ => return Err(bad("Redis has a single password; use the main connection string")),
    }
    Ok(Json(json!({ "username": user, "password": pass })))
}

pub async fn logs(Path(name): Path<String>) -> ApiResult<String> {
    if !crate::apps::valid_app_name(&name) { return Err(bad("invalid name")); }
    let o = tokio::process::Command::new("docker").args(["logs", "--timestamps", "--tail", "500", &cname(&name)]).output().await.map_err(err500)?;
    Ok(format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

// ---------- Read replicas ----------

fn replica(n: &str) -> String { format!("tc-db-{n}-replica") }

/// Creates a streaming read replica on its own volume, reachable from apps at tc-db-<name>-replica.
/// MySQL, MariaDB and MongoDB primaries are restarted once with replication turned on (a few seconds of downtime).
pub async fn add_replica(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let mut d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    let (c, r) = (cname(&name), replica(&name));
    if run("docker", &["inspect", &r]).await.is_ok() { return Err((StatusCode::CONFLICT, "this database already has a replica".into())); }
    let image = format!("{}:{}", engine(&d.engine).ok_or(bad("unknown engine"))?.image, d.version);
    let base = ["run", "-d", "--name", r.as_str(), "--restart", "unless-stopped", "--log-driver", "local", "--network", NET, "--label"];
    let label = format!("techomato.db-replica={name}");
    match d.engine.as_str() {
        "postgres" => {
            // allow replication connections from the private network, then clone the primary
            let hba = "grep -q '^host replication all all' \"$PGDATA/pg_hba.conf\" || echo 'host replication all all scram-sha-256' >> \"$PGDATA/pg_hba.conf\"";
            run("docker", &["exec", &c, "sh", "-c", hba]).await?;
            run("docker", &["exec", &c, "psql", "-U", &d.user, "-d", &d.database, "-c", "SELECT pg_reload_conf()"]).await?;
            let data = "/var/lib/postgresql/data";
            let vol = format!("{r}:{data}");
            let pw = format!("PGPASSWORD={}", d.password);
            let script = format!("pg_basebackup -h {c} -U {} -D {data} -R -X stream && chown -R postgres:postgres {data} && chmod 700 {data}", d.user);
            run("docker", &["run", "--rm", "--network", NET, "-v", &vol, "-e", &pw, &image, "sh", "-c", &script]).await?;
            start_as(&d, Role::Replica).await?;
        }
        "redis" => {
            let vol = format!("{r}:/data");
            let mut args = base.to_vec();
            args.extend([label.as_str(), "-v", &vol, &image, "redis-server", "--replicaof", &c, "6379", "--masterauth", &d.password, "--requirepass", &d.password]);
            run("docker", &args).await?;
        }
        "mysql" | "mariadb" | "mongo" => {
            enable_replication(&s, &mut d).await?;
            let res = if d.engine == "mongo" { mongo_replica(&d).await } else { sql_replica(&d).await };
            if let Err(e) = res {
                // leave no half-built replica behind; the primary keeps running with replication on
                let _ = run("docker", &["rm", "-f", &r]).await;
                let _ = run("docker", &["volume", "rm", &r]).await;
                return Err(e);
            }
        }
        _ => return Err(bad("unknown engine")),
    }
    Ok(Json(json!({ "ok": true, "host": r })))
}

/// Restarts the primary with binary logs / replica-set mode, once.
async fn enable_replication(s: &Store, d: &mut Database) -> ApiResult<()> {
    let c = cname(&d.name);
    if !d.replication {
        if d.engine == "mongo" {
            let k = key_file(&d.name);
            std::fs::create_dir_all(k.parent().unwrap()).map_err(err500)?;
            crate::store::write_private(&k, random_secret(64).as_bytes()).map_err(err500)?;
            // mongod runs as uid 999 in the official image and refuses group/world-readable key files
            run("chown", &["999:999", &k.to_string_lossy()]).await?;
        }
        let old = d.clone();
        d.replication = true;
        let _ = run("docker", &["rm", "-f", &c]).await;
        if let Err(e) = start_container(d).await {
            let _ = start_container(&old).await;
            return Err(e);
        }
        let nd = d.clone();
        s.update(|x| x.databases.insert(nd.name.clone(), nd)).await.map_err(err500)?;
    }
    if d.engine == "mongo" { wait_mongo(d, &c).await } else { wait_sql(d, &c).await }
}

fn sql_cli(d: &Database) -> (&'static str, &'static str, &'static str) {
    if d.engine == "mysql" { ("mysql", "mysqladmin", "mysqldump") } else { ("mariadb", "mariadb-admin", "mariadb-dump") }
}

async fn sql_exec(d: &Database, container: &str, sql: &str) -> ApiResult<String> {
    run("docker", &["exec", "-e", &format!("MYSQL_PWD={}", d.password), container, sql_cli(d).0, "-uroot", "-e", sql]).await
}

/// Waits for the real server (not the entrypoint's temporary init server, which has no TCP port).
async fn wait_sql(d: &Database, container: &str) -> ApiResult<()> {
    for _ in 0..120 {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        let logs = tokio::process::Command::new("docker").args(["logs", container]).output().await.map_err(err500)?;
        let text = format!("{}{}", String::from_utf8_lossy(&logs.stdout), String::from_utf8_lossy(&logs.stderr));
        let up = run("docker", &["exec", "-e", &format!("MYSQL_PWD={}", d.password), container, sql_cli(d).1, "-uroot", "ping"]).await.is_ok();
        if text.contains("port: 3306") && up { return Ok(()); }
    }
    Err((StatusCode::GATEWAY_TIMEOUT, format!("{container} did not become ready")))
}

/// Seeds the replica from a consistent dump that records the GTID position, then starts replication.
async fn sql_replica(d: &Database) -> ApiResult<()> {
    let (c, r) = (cname(&d.name), replica(&d.name));
    let pw = &d.password; // generated: letters and digits only, safe inside SQL quotes
    sql_exec(d, &c, &format!("CREATE USER IF NOT EXISTS 'repl'@'%' IDENTIFIED BY '{pw}'; GRANT REPLICATION SLAVE ON *.* TO 'repl'@'%';")).await?;
    let dir = backup_dir(&d.name);
    crate::store::private_dir(&dir).map_err(err500)?;
    let seed = dir.join("replica-seed.sql");
    let env = format!("MYSQL_PWD={pw}");
    let mut args = vec!["exec", "-e", &env, &c, sql_cli(d).2, "-uroot", "--all-databases", "--single-transaction", "--triggers", "--routines", "--events"];
    args.extend(if d.engine == "mysql" { vec!["--set-gtid-purged=ON"] } else { vec!["--gtid", "--master-data=1"] });
    into_file("docker", &args, &seed).await.map_err(err500)?;

    let result = async {
        start_as(d, Role::Replica).await?;
        wait_sql(d, &r).await?;
        if d.engine == "mysql" {
            // the dump sets GTID_PURGED, which needs an empty GTID history
            sql_exec(d, &r, if d.version.starts_with("8.4") { "RESET BINARY LOGS AND GTIDS" } else { "RESET MASTER" }).await?;
        }
        let input = std::fs::File::open(&seed).map_err(err500)?;
        let imp = crate::cmd::command("docker", &["exec", "-i", "-e", &env, &r, sql_cli(d).0, "-uroot"])
            .stdin(Stdio::from(input)).output().await.map_err(err500)?;
        if !imp.status.success() { return Err(err500(String::from_utf8_lossy(&imp.stderr))); }
        let tls = match (d.requires_tls(), d.engine.as_str()) {
            (false, _) => "",
            (true, "mysql") => ", SOURCE_SSL=1",
            (true, _) => ", MASTER_SSL=1, MASTER_SSL_VERIFY_SERVER_CERT=0",
        };
        let start = if d.engine == "mysql" {
            format!("CHANGE REPLICATION SOURCE TO SOURCE_HOST='{c}', SOURCE_USER='repl', SOURCE_PASSWORD='{pw}', SOURCE_AUTO_POSITION=1, GET_SOURCE_PUBLIC_KEY=1{tls}; START REPLICA;")
        } else {
            format!("CHANGE MASTER TO MASTER_HOST='{c}', MASTER_USER='repl', MASTER_PASSWORD='{pw}', MASTER_USE_GTID=slave_pos{tls}; START SLAVE;")
        };
        sql_exec(d, &r, &start).await.map(|_| ())
    }.await;
    let _ = std::fs::remove_file(&seed);
    result
}

async fn mongo_eval(d: &Database, container: &str, js: &str) -> ApiResult<String> {
    let args = mongosh(d, container, &[], js);
    run("docker", &args.iter().map(String::as_str).collect::<Vec<_>>()).await
}

async fn wait_mongo(d: &Database, container: &str) -> ApiResult<()> {
    for _ in 0..90 {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        if mongo_eval(d, container, "db.adminCommand('ping').ok").await.is_ok_and(|o| o.trim() == "1") { return Ok(()); }
    }
    Err((StatusCode::GATEWAY_TIMEOUT, format!("{container} did not become ready")))
}

/// Turns the primary into a one-member replica set (if needed) and adds a non-voting secondary,
/// which copies everything by initial sync.
async fn mongo_replica(d: &Database) -> ApiResult<()> {
    let (c, r) = (cname(&d.name), replica(&d.name));
    mongo_eval(d, &c, &format!("try {{ rs.status().ok }} catch (e) {{ rs.initiate({{ _id: 'rs0', members: [{{ _id: 0, host: '{c}:27017' }}] }}).ok }}")).await?;
    let mut primary = false;
    for _ in 0..60 {
        if mongo_eval(d, &c, "db.hello().isWritablePrimary").await.is_ok_and(|o| o.trim() == "true") { primary = true; break; }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    if !primary { return Err((StatusCode::GATEWAY_TIMEOUT, "the primary did not finish forming its replica set".into())); }
    start_as(d, Role::Replica).await?;
    // votes 0 / priority 0: never becomes primary, so a two-member set can't lose its primary to an election
    mongo_eval(d, &c, &format!("rs.add({{ host: '{r}:27017', priority: 0, votes: 0 }}).ok")).await?;
    Ok(())
}

pub async fn remove_replica(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&name) { return Err(bad("invalid name")); }
    let r = replica(&name);
    if let Some(d) = s.lock().await.databases.get(&name).cloned().filter(|d| d.engine == "mongo") {
        let _ = mongo_eval(&d, &cname(&name), &format!("rs.remove('{r}:27017')")).await;
    }
    let _ = run("docker", &["rm", "-f", &r]).await;
    let _ = run("docker", &["volume", "rm", &r]).await;
    Ok(Json(json!({ "ok": true })))
}


// ---------- Monitoring ----------

/// Engine-level health: connections, size, activity, replication state and lag.
pub async fn metrics(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    let (c, r) = (cname(&name), replica(&name));
    let has_replica = run("docker", &["inspect", "-f", "{{.State.Status}}", &r]).await.ok().map(|x| x.trim().to_string());
    let mut m = serde_json::Map::new();
    match d.engine.as_str() {
        "postgres" => {
            let q = |sql: &'static str, host: String| { let d = d.clone(); async move {
                run("docker", &["exec", &host, "psql", "-U", &d.user, "-d", &d.database, "-tAF", "|", "-c", sql]).await.unwrap_or_default()
            }};
            let row = q("SELECT numbackends, xact_commit, xact_rollback, blks_hit, blks_read, deadlocks, pg_database_size(datname) FROM pg_stat_database WHERE datname = current_database()", c.clone()).await;
            let f: Vec<&str> = row.trim().split('|').collect();
            for (i, k) in ["connections", "commits", "rollbacks", "cache_hits", "disk_reads", "deadlocks", "size_bytes"].iter().enumerate() {
                m.insert(k.to_string(), json!(f.get(i).and_then(|v| v.parse::<u64>().ok())));
            }
            let slow = q("SELECT count(*) FROM pg_stat_activity WHERE state = 'active' AND now() - query_start > interval '5 seconds'", c.clone()).await;
            m.insert("slow_queries".into(), json!(slow.trim().parse::<u64>().ok()));
            let repl = q("SELECT client_addr || ' ' || state || ' ' || coalesce(replay_lag::text, '0') FROM pg_stat_replication", c.clone()).await;
            m.insert("replication".into(), json!(repl.lines().filter(|l| !l.is_empty()).collect::<Vec<_>>()));
            if has_replica.is_some() {
                let lag = q("SELECT coalesce(extract(epoch FROM now() - pg_last_xact_replay_timestamp()), 0)::int", r.clone()).await;
                m.insert("replica_lag_seconds".into(), json!(lag.trim().parse::<i64>().ok()));
            }
        }
        "mysql" | "mariadb" => {
            let cli = if d.engine == "mysql" { "mysqladmin" } else { "mariadb-admin" };
            let out = run("docker", &["exec", "-e", &format!("MYSQL_PWD={}", d.password), &c, cli, "-uroot", "status"]).await.unwrap_or_default();
            // "Uptime: 10  Threads: 2  Questions: 5  Slow queries: 0  Opens: ..."
            for part in out.split("  ") {
                if let Some((k, v)) = part.split_once(':') { m.insert(k.trim().to_lowercase().replace(' ', "_"), json!(v.trim())); }
            }
            if has_replica.is_some() {
                let (sql, lag, io) = if d.engine == "mysql" { ("SHOW REPLICA STATUS\\G", "Seconds_Behind_Source", "Replica_IO_Running") } else { ("SHOW SLAVE STATUS\\G", "Seconds_Behind_Master", "Slave_IO_Running") };
                let st = sql_exec(&d, &r, sql).await.unwrap_or_default();
                let field = |k: &str| st.lines().find_map(|l| l.trim().strip_prefix(&format!("{k}:")).map(|v| v.trim().to_string()));
                m.insert("replica_lag_seconds".into(), json!(field(lag)));
                m.insert("replica_connected".into(), json!(field(io)));
                m.insert("replica_error".into(), json!(field("Last_Error").filter(|e| !e.is_empty())));
            }
        }
        "mongo" => {
            let js = "const s=db.serverStatus();let r={};try{const st=rs.status();const p=st.members.find(x=>x.state===1);r={replica_set:st.set,members:st.members.map(x=>x.name+' '+x.stateStr+(p&&x.state===2?' lag '+Math.round((p.optimeDate-x.optimeDate)/1000)+'s':''))}}catch(e){};JSON.stringify(Object.assign({connections:s.connections.current,uptime:s.uptime,inserts:s.opcounters.insert,queries:s.opcounters.query,updates:s.opcounters.update},r))";
            let out = mongo_eval(&d, &c, js).await.unwrap_or_default();
            if let Ok(Value::Object(o)) = serde_json::from_str(out.trim()) { m = o; }
        }
        _ => {
            let out = run("docker", &["exec", "-e", &format!("REDISCLI_AUTH={}", d.password), &c, "redis-cli", "INFO"]).await.unwrap_or_default();
            for l in out.lines() {
                if let Some((k, v)) = l.trim().split_once(':') {
                    if ["connected_clients", "used_memory_human", "total_commands_processed", "keyspace_hits", "keyspace_misses", "role", "connected_slaves", "uptime_in_seconds", "evicted_keys"].contains(&k) {
                        m.insert(k.into(), json!(v));
                    }
                }
            }
        }
    }
    m.insert("replica".into(), json!(has_replica));
    Ok(Json(Value::Object(m)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn dumps_reach_the_file() {
        let p = std::env::temp_dir().join(format!("tc-dump-{}", std::process::id()));
        into_file("sh", &["-c", "echo rows"], &p).await.unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "rows\n");
        assert_eq!(into_file("sh", &["-c", "echo half; echo broke >&2; exit 1"], &p).await.unwrap_err(), "broke\n");
        assert!(!p.exists());
    }

    #[test]
    fn vpn_only_never_pulls_tls_from_under_apps_or_a_replica() {
        let d = |public: bool, require_tls: bool| Database { engine: "postgres".into(), public, require_tls, ..Default::default() };
        assert!(vpn_blocker(&d(true, true), false).is_some() && vpn_blocker(&d(true, false), true).is_some());
        assert!(vpn_blocker(&d(true, false), false).is_none() && vpn_blocker(&d(false, false), true).is_none());
    }

    #[test]
    fn vpn_only_publishes_on_the_vpn_and_this_server_only() {
        let mut d = Database { engine: "postgres".into(), public: true, require_tls: true, vpn_only: true, ..Default::default() };
        d.settle();
        assert!(!d.public && !d.require_tls);
        assert_eq!(d.publications(), ["127.0.0.1:5432:5432", "10.88.0.1:5432:5432"]);
        d.vpn_only = false;
        assert_eq!(d.publications(), ["127.0.0.1:5432:5432"]);
    }

    #[test]
    fn user_names_the_engine_accepts() {
        for (engine, name, user) in [("postgres", "pg-main", "db_pg_main"), ("postgres", "public", "db_public"), ("mysql", "root", "db_root"),
            ("postgres", "my-shop", "my_shop"), ("mysql", "pg-main", "pg_main"), ("postgres", "pgadmin", "pgadmin"), ("postgres", "pg-a-very-long-name", "app")] {
            assert_eq!(user_name(engine, name), user, "{engine} {name}");
        }
    }

    #[test]
    fn engine_database_names_are_refused() {
        for (engine, name) in [("postgres", "template0"), ("mysql", "mysql"), ("mariadb", "performance_schema")] { assert!(reserved_database(engine, name), "{engine} {name}"); }
        for (engine, name) in [("postgres", "mysql"), ("mysql", "template0"), ("postgres", "postgres_app"), ("mongo", "mysql")] { assert!(!reserved_database(engine, name), "{engine} {name}"); }
    }

    #[test]
    fn actions_need_no_body() {
        assert!(options(b"").unwrap()["version"].is_null());
        assert_eq!(options(br#"{"require_tls":true}"#).unwrap()["require_tls"], true);
        assert!(options(b"{oops").is_err());
    }

    #[test]
    fn required_encryption_reaches_every_engine() {
        let db = |engine: &str, public: bool, require_tls: bool| Database { engine: engine.into(), user: "u".into(), password: "p".into(), public, require_tls, ..Default::default() };
        let flags = |d: &Database| server_args(d, Role::Primary).join(" ");
        for (engine, flag) in [("postgres", "hba_file=/tls/pg_hba.conf"), ("mysql", "--require-secure-transport=ON"), ("mariadb", "--require-secure-transport=ON"), ("mongo", "--tlsMode requireTLS")] {
            assert!(flags(&db(engine, true, true)).contains(flag), "{engine}");
            // earlier databases and private ones stay as they were
            assert!(!flags(&db(engine, true, false)).contains(flag) && !flags(&db(engine, false, true)).contains(flag), "{engine}");
        }
        assert!(mongosh(&db("mongo", true, true), "c", &[], "1").iter().any(|a| a == "--tls"));
        assert!(mongo_tool(&db("mongo", true, true), "c", "mongodump", &[]).iter().any(|a| a == "--ssl"));
        assert!(!db("redis", true, true).requires_tls());
        assert!(PG_HBA_TLS.lines().all(|l| !l.starts_with("host ") || l.contains("127.0.0.1") || l.contains("::1")));
    }

    #[test]
    fn mongo_passwords_leave_argv() {
        let d = Database { engine: "mongo".into(), user: "shop".into(), password: "s3cretADMIN".into(), ..Default::default() };
        for a in [mongo_tool(&d, "c", "mongodump", &["--archive"]), mongosh(&d, "c", &["TECHOMATO_NEW_PW=s3cretNEW".into()], "1")] {
            let c = crate::cmd::command("docker", &a);
            assert!(c.as_std().get_args().all(|x| !x.to_string_lossy().contains("s3cret")), "{a:?}");
            assert!(c.as_std().get_envs().any(|(k, v)| k == "TECHOMATO_PW" && v.is_some_and(|v| v == "s3cretADMIN")));
        }
    }

    #[test]
    fn only_old_dumps_of_ours_are_pruned() {
        let mut names: Vec<String> = (0..16).map(|i| format!("{}.dump", 1_700_000_000u64 + i)).collect();
        names.extend(["mine.dump".into(), "2024.dump".into(), "1600000000.sql".into()]);
        assert_eq!(old_dumps(names, "dump"), ["1700000001.dump", "1700000000.dump"]);
    }

    #[test]
    fn public_databases_use_tls() {
        let pg = Database { name: "shop".into(), engine: "postgres".into(), user: "u".into(), password: "p".into(), database: "d".into(), public: true, ..Default::default() };
        assert_eq!(url(&pg, "192.168.1.5", 5432, true), "postgresql://u:p@192.168.1.5:5432/d?sslmode=require");
        assert!(server_args(&pg, Role::Primary).contains(&"ssl=on".to_string()));
        let redis = Database { engine: "redis".into(), ..pg.clone() };
        assert_eq!(published_port(&redis), REDIS_TLS_PORT);
        assert!(url(&redis, "h", 6379, true).starts_with("rediss://"));
        let private = Database { public: false, ..redis };
        assert_eq!(published_port(&private), 6379);
        assert!(server_args(&private, Role::Primary).is_empty());
    }
}
