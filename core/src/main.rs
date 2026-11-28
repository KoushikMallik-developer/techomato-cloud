mod apps;
mod auth;
mod backups;
mod cmd;
mod containers;
mod databases;
mod network;
mod scheduler;
mod services;
mod storage;
mod store;
mod system;
mod vms;

use axum::{Json, Router, extract::{FromRef, State}, routing::{delete, get, post}};
use serde_json::{Value, json};
use system::{Monitor, SharedMonitor};

#[derive(Clone, FromRef)]
struct AppState {
    mon: SharedMonitor,
    store: store::Store,
    alerts: scheduler::Alerts,
}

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

fn app(state: AppState) -> Router {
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
        .route("/api/apps", get(apps::list).post(apps::save))
        .route("/api/apps/status", get(apps::status))
        .route("/api/apps/{name}", get(apps::get))
        .route("/api/apps/{name}/logs", get(apps::logs))
        .route("/api/apps/{name}/rollback/{deploy}", post(apps::rollback))
        .route("/api/apps/{name}/{action}", post(apps::action))
        .route("/api/proxy", get(apps::proxy_status).post(apps::save_settings))
        .route("/api/connectivity", get(apps::connectivity))
        .route("/api/tunnel", get(apps::tunnel_status).post(apps::tunnel))
        .route("/api/databases", get(databases::list).post(databases::create))
        .route("/api/databases/engines", get(databases::engines))
        .route("/api/databases/{name}/logs", get(databases::logs))
        .route("/api/databases/{name}/backups", get(databases::backups).post(databases::backup))
        .route("/api/databases/{name}/restore", post(databases::restore))
        .route("/api/databases/{name}/users", post(databases::add_user))
        .route("/api/databases/{name}/{action}", post(databases::action))
        .route("/api/backups", get(backups::get).post(backups::configure))
        .route("/api/backups/run", post(backups::run))
        .route("/api/backups/check", post(backups::check))
        .route("/api/backups/restore", post(backups::restore))
        .route("/api/tasks", get(scheduler::list).post(scheduler::save))
        .route("/api/tasks/{id}", delete(scheduler::delete))
        .route("/api/tasks/{id}/run", post(scheduler::run_now))
        .route("/api/alerts", get(scheduler::alerts))
        .route("/api/storage", get(storage::overview))
        .route("/api/storage/lvs", post(storage::create_lv))
        .route("/api/storage/lvs/{vg}/{name}/resize", post(storage::resize_lv))
        .route("/api/storage/lvs/{vg}/{name}/snapshot", post(storage::snapshot_lv))
        .route("/api/firewall", get(network::firewall))
        .route("/api/firewall/rules", post(network::add_rule))
        .route("/api/firewall/rules/{n}", delete(network::delete_rule))
        .route("/api/firewall/{state}", post(network::firewall_toggle))
        .route("/api/vpn", get(network::vpn).post(network::vpn_setup))
        .route("/api/vpn/peers", post(network::vpn_add_peer))
        .route("/api/vpn/peers/{name}", delete(network::vpn_remove_peer))
        .route("/api/remote-desktop", get(network::remote_status))
        .route("/api/remote-desktop/enable", post(network::remote_enable))
        .route("/api/remote-desktop/disable", post(network::remote_disable))
        .route("/api/me", get(auth::me))
        .route("/api/audit", get(auth::audit_log))
        .route("/api/users", get(auth::users).post(auth::set_user))
        .route("/api/users/{name}", delete(auth::remove_user))
        .layer(axum::middleware::from_fn_with_state(state.store.clone(), auth::middleware))
        .with_state(state)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let state = AppState {
        mon: SharedMonitor::new(Monitor::default().into()),
        store: store::Store::load(),
        alerts: Default::default(),
    };
    system::spawn_sampler(state.mon.clone());
    tokio::spawn(apps::watch_git(state.store.clone()));
    tokio::spawn(scheduler::run_loop(state.store.clone(), state.mon.clone(), state.alerts.clone()));
    // a crash mid-backup leaves this flag set; clear it on start
    let _ = state.store.update(|d| d.backup.running = false).await;
    serve(app(state)).await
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
    axum::serve(listener, app.into_make_service_with_connect_info::<auth::Caller>()).await
}

/// Development on non-Unix hosts: loopback TCP.
#[cfg(not(unix))]
async fn serve(app: Router) -> std::io::Result<()> {
    let addr = std::env::var("TECHOMATO_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("techomato-core listening on {addr}");
    axum::serve(listener, app.into_make_service_with_connect_info::<auth::Caller>()).await
}
