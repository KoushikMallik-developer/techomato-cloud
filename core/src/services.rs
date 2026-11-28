//! systemd services and the journal.
use crate::cmd::{ApiResult, check_name, run};
use axum::{Json, extract::{Path, Query}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

pub async fn list() -> ApiResult<Json<Value>> {
    let out = run("systemctl", &["list-units", "--type=service", "--all", "--no-pager", "--output=json"]).await?;
    let units: Value = serde_json::from_str(&out).unwrap_or(json!([]));
    let files = run("systemctl", &["list-unit-files", "--type=service", "--no-pager", "--output=json"]).await.unwrap_or_default();
    let files: Value = serde_json::from_str(&files).unwrap_or(json!([]));
    Ok(Json(json!({ "units": units, "files": files })))
}

pub async fn action(Path((name, act)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    match act.as_str() {
        "start" | "stop" | "restart" | "reload" | "enable" | "disable" => {}
        _ => return Err((StatusCode::BAD_REQUEST, format!("unknown action: {act}"))),
    }
    run("systemctl", &[&act, &name]).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct LogQ {
    unit: Option<String>,
    lines: Option<u32>,
    priority: Option<u8>,
    grep: Option<String>,
}

/// Journal entries, newest last.
pub async fn logs(Query(q): Query<LogQ>) -> ApiResult<Json<Value>> {
    let lines = q.lines.unwrap_or(300).min(5000).to_string();
    let mut args = vec!["-o".to_string(), "json".into(), "--no-pager".into(), "-n".into(), lines];
    if let Some(u) = q.unit.as_deref().filter(|u| !u.is_empty()) {
        check_name(u)?;
        args.extend(["-u".into(), u.into()]);
    }
    if let Some(p) = q.priority.filter(|p| *p <= 7) {
        args.extend(["-p".into(), p.to_string()]);
    }
    if let Some(g) = q.grep.as_deref().filter(|g| !g.is_empty()) {
        args.push(format!("--grep={g}")); // single argv entry, so it cannot inject flags
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run("journalctl", &refs).await?;
    let entries: Vec<Value> = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .map(|e| json!({
            "ts": e["__REALTIME_TIMESTAMP"],
            "unit": e["_SYSTEMD_UNIT"].as_str().or(e["SYSLOG_IDENTIFIER"].as_str()),
            "priority": e["PRIORITY"],
            "message": e["MESSAGE"],
            "pid": e["_PID"],
        }))
        .collect();
    Ok(Json(json!(entries)))
}
