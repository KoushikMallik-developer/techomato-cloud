//! Docker and Podman share a CLI, so both are driven through the same commands.
use crate::cmd::{ApiResult, check_name, run};
use axum::{Json, extract::{Path, Query}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct EngineQ {
    engine: Option<String>,
    tail: Option<u32>,
}

fn engine(q: &EngineQ) -> ApiResult<&'static str> {
    match q.engine.as_deref().unwrap_or("docker") {
        "docker" => Ok("docker"),
        "podman" => Ok("podman"),
        e => Err((StatusCode::BAD_REQUEST, format!("unknown engine: {e}"))),
    }
}

/// `--format '{{json .}}'` prints one JSON object per line.
fn json_lines(s: &str) -> Vec<Value> {
    s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub async fn engines() -> Json<Value> {
    let docker = run("docker", &["version", "--format", "{{.Server.Version}}"]).await.ok();
    let podman = run("podman", &["version", "--format", "{{.Version}}"]).await.ok();
    Json(json!({
        "docker": docker.map(|v| v.trim().to_string()),
        "podman": podman.map(|v| v.trim().to_string()),
    }))
}

pub async fn list(Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    let out = run(e, &["ps", "-a", "--no-trunc", "--format", "{{json .}}"]).await?;
    let stats = run(e, &["stats", "--no-stream", "--format", "{{json .}}"]).await.unwrap_or_default();
    Ok(Json(json!({ "containers": json_lines(&out), "stats": json_lines(&stats) })))
}

pub async fn action(Path((id, act)): Path<(String, String)>, Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    check_name(&id)?;
    let args: &[&str] = match act.as_str() {
        "start" | "stop" | "restart" | "pause" | "unpause" | "kill" => &[act.as_str(), id.as_str()],
        "remove" => &["rm", "-f", id.as_str()],
        _ => return Err((StatusCode::BAD_REQUEST, format!("unknown action: {act}"))),
    };
    run(e, args).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn logs(Path(id): Path<String>, Query(q): Query<EngineQ>) -> ApiResult<String> {
    let e = engine(&q)?;
    check_name(&id)?;
    let tail = q.tail.unwrap_or(500).to_string();
    // container output goes to both streams; merge them
    let out = tokio::process::Command::new(e)
        .args(["logs", "--timestamps", "--tail", &tail, &id])
        .output()
        .await
        .map_err(|err| (StatusCode::SERVICE_UNAVAILABLE, err.to_string()))?;
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(s)
}

pub async fn inspect(Path(id): Path<String>, Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    check_name(&id)?;
    let out = run(e, &["inspect", &id]).await?;
    Ok(Json(serde_json::from_str(&out).unwrap_or(Value::Null)))
}

pub async fn images(Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    Ok(Json(json!(json_lines(&run(e, &["images", "--format", "{{json .}}"]).await?))))
}

pub async fn pull(Query(q): Query<EngineQ>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    let image = b["image"].as_str().unwrap_or_default();
    check_name(image)?;
    run(e, &["pull", image]).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn remove_image(Path(id): Path<String>, Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    check_name(&id)?;
    run(e, &["rmi", &id]).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct RunReq {
    image: String,
    name: Option<String>,
    #[serde(default)]
    ports: Vec<String>,
    #[serde(default)]
    env: Vec<String>,
    #[serde(default)]
    volumes: Vec<String>,
    restart: Option<String>,
    cpus: Option<String>,
    memory: Option<String>,
}

/// Values like `8080:80`, `/data:/data`, `2g` — checked so they can never become flags.
fn check_arg(s: &str) -> ApiResult<()> {
    if s.is_empty() || s.starts_with('-') || s.contains('\n') {
        Err((StatusCode::BAD_REQUEST, format!("invalid value: {s}")))
    } else {
        Ok(())
    }
}

pub async fn create(Query(q): Query<EngineQ>, Json(r): Json<RunReq>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    check_name(&r.image)?;
    let mut args: Vec<String> = vec!["run".into(), "-d".into()];
    if let Some(n) = r.name.as_deref().filter(|n| !n.is_empty()) {
        check_name(n)?;
        args.extend(["--name".into(), n.into()]);
    }
    for (flag, vals) in [("-p", &r.ports), ("-e", &r.env), ("-v", &r.volumes)] {
        for v in vals.iter().filter(|v| !v.is_empty()) {
            check_arg(v)?;
            args.extend([flag.into(), v.clone()]);
        }
    }
    for (flag, val) in [("--restart", &r.restart), ("--cpus", &r.cpus), ("--memory", &r.memory)] {
        if let Some(v) = val.as_deref().filter(|v| !v.is_empty()) {
            check_arg(v)?;
            args.extend([flag.into(), v.into()]);
        }
    }
    args.push(r.image);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let id = run(e, &refs).await?;
    Ok(Json(json!({ "id": id.trim() })))
}

pub async fn volumes(Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    Ok(Json(json!(json_lines(&run(e, &["volume", "ls", "--format", "{{json .}}"]).await?))))
}

pub async fn networks(Query(q): Query<EngineQ>) -> ApiResult<Json<Value>> {
    let e = engine(&q)?;
    Ok(Json(json!(json_lines(&run(e, &["network", "ls", "--format", "{{json .}}"]).await?))))
}
