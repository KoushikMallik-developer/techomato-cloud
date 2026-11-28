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

fn url(d: &Database, host: &str, port: u16) -> String {
    let (u, p, db) = (&d.user, &d.password, &d.database);
    match d.engine.as_str() {
        "postgres" => format!("postgresql://{u}:{p}@{host}:{port}/{db}"),
        "mysql" | "mariadb" => format!("mysql://{u}:{p}@{host}:{port}/{db}"),
        "mongo" => format!("mongodb://{u}:{p}@{host}:{port}/{db}?authSource=admin"),
        _ => format!("redis://:{p}@{host}:{port}/0"),
    }
}

async fn start_container(d: &Database) -> ApiResult<()> {
    let e = engine(&d.engine).ok_or(bad("unknown engine"))?;
    let _ = run("docker", &["network", "create", NET]).await;
    let c = cname(&d.name);
    let mut args: Vec<String> = vec![
        "run".into(), "-d".into(), "--name".into(), c.clone(), "--restart".into(), "unless-stopped".into(),
        "--network".into(), NET.into(), "--label".into(), format!("techomato.db={}", d.name),
        "-v".into(), format!("{c}:{}", e.data),
    ];
    if d.host_port > 0 {
        let bind = if d.public { "0.0.0.0" } else { "127.0.0.1" };
        args.extend(["-p".into(), format!("{bind}:{}:{}", d.host_port, e.port)]);
    }
    if !d.memory.is_empty() { args.extend(["--memory".into(), d.memory.clone()]); }
    let env: Vec<(&str, &str)> = match d.engine.as_str() {
        "postgres" => vec![("POSTGRES_USER", &d.user), ("POSTGRES_PASSWORD", &d.password), ("POSTGRES_DB", &d.database)],
        "mysql" => vec![("MYSQL_ROOT_PASSWORD", &d.password), ("MYSQL_USER", &d.user), ("MYSQL_PASSWORD", &d.password), ("MYSQL_DATABASE", &d.database)],
        "mariadb" => vec![("MARIADB_ROOT_PASSWORD", &d.password), ("MARIADB_USER", &d.user), ("MARIADB_PASSWORD", &d.password), ("MARIADB_DATABASE", &d.database)],
        "mongo" => vec![("MONGO_INITDB_ROOT_USERNAME", &d.user), ("MONGO_INITDB_ROOT_PASSWORD", &d.password), ("MONGO_INITDB_DATABASE", &d.database)],
        _ => vec![],
    };
    for (k, v) in env { args.extend(["-e".into(), format!("{k}={v}")]); }
    args.push(format!("{}:{}", e.image, d.version));
    if d.engine == "redis" { args.extend(["redis-server".into(), "--requirepass".into(), d.password.clone()]); }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run("docker", &refs).await.map(|_| ())
}

pub async fn list(State(s): State<Store>, axum::Extension(id): axum::Extension<crate::auth::Identity>) -> Json<Value> {
    let st = run("docker", &["ps", "-a", "--filter", "label=techomato.db", "--format", "{{.Label \"techomato.db\"}}\t{{.State}}\t{{.Status}}"]).await.unwrap_or_default();
    let stats = run("docker", &["stats", "--no-stream", "--format", "{{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}"]).await.unwrap_or_default();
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
            "internal_url": url(db, &cname(&db.name), port),
            "external_url": (db.host_port > 0).then(|| url(db, "localhost", db.host_port)),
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
pub struct CreateReq { name: String, engine: String, version: Option<String>, host_port: Option<u16>, public: Option<bool>, memory: Option<String> }

pub async fn create(State(s): State<Store>, Json(r): Json<CreateReq>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&r.name) { return Err(bad("Name: lowercase letters, digits and dashes")); }
    let e = engine(&r.engine).ok_or(bad("unknown engine"))?;
    let version = r.version.filter(|v| e.versions.contains(&v.as_str())).unwrap_or(e.versions[0].to_string());
    let memory = r.memory.unwrap_or_default();
    if memory.starts_with('-') || memory.contains(char::is_whitespace) { return Err(bad("invalid memory")); }
    if s.lock().await.databases.contains_key(&r.name) { return Err((StatusCode::CONFLICT, "a database with that name exists".into())); }
    let d = Database {
        name: r.name.clone(), engine: r.engine, version,
        user: if r.name.len() > 16 { "app".into() } else { r.name.replace('-', "_") },
        password: random_secret(24),
        database: r.name.replace('-', "_"),
        host_port: r.host_port.unwrap_or(0), public: r.public.unwrap_or(false), memory, created: now(),
    };
    start_container(&d).await?;
    s.update(|x| x.databases.insert(d.name.clone(), d)).await.map_err(err500)?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn action(State(s): State<Store>, Path((name, act)): Path<(String, String)>, body: Option<Json<Value>>) -> ApiResult<Json<Value>> {
    let d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    let c = cname(&name);
    match act.as_str() {
        "start" | "stop" | "restart" => { run("docker", &[act.as_str(), &c]).await?; }
        "delete" => {
            let _ = run("docker", &["rm", "-f", &c]).await;
            let _ = run("docker", &["volume", "rm", &c]).await;
            let r = replica(&name);
            let _ = run("docker", &["rm", "-f", &r]).await;
            let _ = run("docker", &["volume", "rm", &r]).await;
            s.update(|x| x.databases.remove(&name)).await.map_err(err500)?;
        }
        // change version or exposure: recreate the container on the same volume
        "update" => {
            let b = body.map(|b| b.0).unwrap_or_default();
            let mut nd = d.clone();
            if let Some(v) = b["version"].as_str() {
                if !engine(&d.engine).is_some_and(|e| e.versions.contains(&v)) { return Err(bad("unsupported version")); }
                nd.version = v.into();
            }
            if let Some(p) = b["host_port"].as_u64() { nd.host_port = p as u16; }
            if let Some(p) = b["public"].as_bool() { nd.public = p; }
            let _ = run("docker", &["rm", "-f", &c]).await;
            if let Err(e) = start_container(&nd).await {
                let _ = start_container(&d).await; // put the old one back
                return Err(e);
            }
            s.update(|x| x.databases.insert(name.clone(), nd)).await.map_err(err500)?;
        }
        _ => return Err(bad(format!("unknown action: {act}"))),
    }
    Ok(Json(json!({ "ok": true })))
}

fn backup_dir(name: &str) -> std::path::PathBuf { data_dir().join("db-backups").join(name) }

/// Dumps a database to /var/lib/techomato/db-backups/<name>/<timestamp>.<ext>.
pub async fn dump(d: &Database) -> Result<String, String> {
    let e = engine(&d.engine).ok_or("unknown engine")?;
    let dir = backup_dir(&d.name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.{}", now(), e.ext));
    let c = cname(&d.name);
    let pw = format!("MYSQL_PWD={}", d.password);
    let args: Vec<&str> = match d.engine.as_str() {
        "postgres" => vec!["exec", &c, "pg_dump", "-U", &d.user, "-Fc", &d.database],
        "mysql" => vec!["exec", "-e", &pw, &c, "mysqldump", "-uroot", "--single-transaction", "--databases", &d.database],
        "mariadb" => vec!["exec", "-e", &pw, &c, "mariadb-dump", "-uroot", "--single-transaction", "--databases", &d.database],
        "mongo" => vec!["exec", &c, "mongodump", "--archive", "-u", &d.user, "-p", &d.password, "--authenticationDatabase", "admin"],
        _ => {
            run("docker", &["exec", "-e", &format!("REDISCLI_AUTH={}", d.password), &c, "redis-cli", "SAVE"]).await.map_err(|e| e.1)?;
            run("docker", &["cp", &format!("{c}:/data/dump.rdb"), &file.to_string_lossy()]).await.map_err(|e| e.1)?;
            return Ok(file.to_string_lossy().into());
        }
    };
    let out = std::fs::File::create(&file).map_err(|e| e.to_string())?;
    let st = tokio::process::Command::new("docker").args(&args).stdout(Stdio::from(out)).stderr(Stdio::piped()).output().await.map_err(|e| e.to_string())?;
    if !st.status.success() {
        let _ = std::fs::remove_file(&file);
        return Err(String::from_utf8_lossy(&st.stderr).into());
    }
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
    let c = cname(&name);
    let pw = format!("MYSQL_PWD={}", d.password);
    let args: Vec<&str> = match d.engine.as_str() {
        "postgres" => vec!["exec", "-i", &c, "pg_restore", "-U", &d.user, "-d", &d.database, "--clean", "--if-exists", "--no-owner"],
        "mysql" => vec!["exec", "-i", "-e", &pw, &c, "mysql", "-uroot"],
        "mariadb" => vec!["exec", "-i", "-e", &pw, &c, "mariadb", "-uroot"],
        "mongo" => vec!["exec", "-i", &c, "mongorestore", "--archive", "--drop", "-u", &d.user, "-p", &d.password, "--authenticationDatabase", "admin"],
        _ => {
            run("docker", &["stop", &c]).await?;
            run("docker", &["cp", &path.to_string_lossy(), &format!("{c}:/data/dump.rdb")]).await?;
            run("docker", &["start", &c]).await?;
            return Ok(Json(json!({ "ok": true })));
        }
    };
    let input = std::fs::File::open(&path).map_err(|e| bad(e.to_string()))?;
    let out = tokio::process::Command::new("docker").args(&args).stdin(Stdio::from(input)).output().await.map_err(err500)?;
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
            let js = format!("db.getSiblingDB('admin').createUser({{user:'{user}',pwd:'{pass}',roles:[{{role:'{role}',db:'{db}'}}]}})");
            run("docker", &["exec", &c, "mongosh", "--quiet", "-u", &d.user, "-p", &d.password, "--authenticationDatabase", "admin", "--eval", &js]).await?;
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

/// Creates a streaming read replica (PostgreSQL or Redis) on its own volume, reachable at tc-db-<name>-replica.
pub async fn add_replica(State(s): State<Store>, Path(name): Path<String>) -> ApiResult<Json<Value>> {
    let d = s.lock().await.databases.get(&name).cloned().ok_or((StatusCode::NOT_FOUND, "no such database".to_string()))?;
    let (c, r) = (cname(&name), replica(&name));
    let image = format!("{}:{}", engine(&d.engine).ok_or(bad("unknown engine"))?.image, d.version);
    let base = ["run", "-d", "--name", r.as_str(), "--restart", "unless-stopped", "--network", NET, "--label"];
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
            let mut args = base.to_vec();
            args.extend([label.as_str(), "-v", &vol, &image]);
            run("docker", &args).await?;
        }
        "redis" => {
            let vol = format!("{r}:/data");
            let mut args = base.to_vec();
            args.extend([label.as_str(), "-v", &vol, &image, "redis-server", "--replicaof", &c, "6379", "--masterauth", &d.password, "--requirepass", &d.password]);
            run("docker", &args).await?;
        }
        _ => return Err(bad("Read replicas are available for PostgreSQL and Redis")),
    }
    Ok(Json(json!({ "ok": true, "host": r })))
}

pub async fn remove_replica(Path(name): Path<String>) -> ApiResult<Json<Value>> {
    if !crate::apps::valid_app_name(&name) { return Err(bad("invalid name")); }
    let r = replica(&name);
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
        }
        "mongo" => {
            let js = "const s=db.serverStatus();JSON.stringify({connections:s.connections.current,uptime:s.uptime,inserts:s.opcounters.insert,queries:s.opcounters.query,updates:s.opcounters.update})";
            let out = run("docker", &["exec", &c, "mongosh", "--quiet", "-u", &d.user, "-p", &d.password, "--authenticationDatabase", "admin", "--eval", js]).await.unwrap_or_default();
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
