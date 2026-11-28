mod cmd;
mod containers;
mod services;
mod system;
mod vms;

use axum::{Json, Router, extract::State, routing::{delete, get, post}};
use serde_json::{Value, json};
use system::{Monitor, SharedMonitor};

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}

async fn info() -> Json<Value> {
    Json(tokio::task::spawn_blocking(system::info).await.unwrap_or(Value::Null))
}

async fn metrics(State(m): State<SharedMonitor>) -> Json<Value> {
    Json(json!(m.lock().unwrap().history.back()))
}

async fn history(State(m): State<SharedMonitor>) -> Json<Value> {
    Json(json!(m.lock().unwrap().history))
}

async fn processes(State(m): State<SharedMonitor>) -> Json<Value> {
    Json(json!(m.lock().unwrap().processes))
}

fn app(mon: SharedMonitor) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/system/info", get(info))
        .route("/api/system/metrics", get(metrics))
        .route("/api/system/history", get(history))
        .route("/api/system/processes", get(processes))
        .route("/api/containers/engines", get(containers::engines))
        .route("/api/containers", get(containers::list).post(containers::create))
        .route("/api/containers/{id}/logs", get(containers::logs))
        .route("/api/containers/{id}/inspect", get(containers::inspect))
        .route("/api/containers/{id}/{action}", post(containers::action))
        .route("/api/images", get(containers::images).post(containers::pull))
        .route("/api/images/{id}", delete(containers::remove_image))
        .route("/api/volumes", get(containers::volumes))
        .route("/api/networks", get(containers::networks))
        .route("/api/vms", get(vms::list).post(vms::create))
        .route("/api/vms/isos", get(vms::isos))
        .route("/api/vms/os-variants", get(vms::os_variants))
        .route("/api/vms/{name}/clone", post(vms::clone))
        .route("/api/vms/{name}/snapshots", get(vms::snapshots))
        .route("/api/vms/{name}/snapshots/{snap}/{action}", post(vms::snapshot_action))
        .route("/api/vms/{name}/{action}", post(vms::action))
        .route("/api/services", get(services::list))
        .route("/api/services/{name}/{action}", post(services::action))
        .route("/api/logs", get(services::logs))
        .with_state(mon)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mon = SharedMonitor::new(Monitor::default().into());
    system::spawn_sampler(mon.clone());
    serve(app(mon)).await
}

/// Production: a Unix socket only local members of the `techomato` group can open.
#[cfg(unix)]
async fn serve(app: Router) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var("TECHOMATO_SOCKET").unwrap_or_else(|_| "/run/techomato/core.sock".into());
    if let Some(dir) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let _ = std::fs::remove_file(&path);
    let listener = tokio::net::UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o660))?;
    // fails harmlessly when the group doesn't exist (e.g. a dev run without the installer)
    let _ = std::process::Command::new("chgrp").args(["techomato", &path]).status();
    println!("techomato-core listening on {path}");
    axum::serve(listener, app).await
}

/// Development on non-Unix hosts: loopback TCP.
#[cfg(not(unix))]
async fn serve(app: Router) -> std::io::Result<()> {
    let addr = std::env::var("TECHOMATO_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("techomato-core listening on {addr}");
    axum::serve(listener, app).await
}
