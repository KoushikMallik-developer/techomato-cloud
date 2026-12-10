mod apps;
mod runtimes;
mod auth;
mod backups;
mod catalog;
mod cmd;
mod containers;
mod databases;
mod dns;
mod ipv6;
mod lb;
mod monitoring;
mod network;
mod ops;
mod report;
mod scheduler;
mod services;
mod shares;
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

async fn details(State(m): State<SharedMonitor>) -> Json<Value> {
    Json(m.lock().unwrap().details.clone())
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
        .route("/api/system/details", get(details))
        .route("/api/containers/engines", get(containers::engines))
        .route("/api/containers", get(containers::list).post(containers::create))
        .route("/api/containers/{id}/logs", get(containers::logs))
        .route("/api/containers/{id}/inspect", get(containers::inspect))
        .route("/api/containers/{id}/update", post(containers::update_container))
        .route("/api/containers/{id}/backup", post(containers::backup_container))
        .route("/api/containers/{id}/{action}", post(containers::action))
        .route("/api/images", get(containers::images).post(containers::pull))
        .route("/api/images/{id}", delete(containers::remove_image))
        .route("/api/volumes", get(containers::volumes))
        .route("/api/networks", get(containers::networks))
        .route("/api/catalog", get(catalog::list))
        .route("/api/catalog/{id}", post(catalog::install))
        .route("/api/catalog/{id}/settings", post(catalog::change))
        // under /api/compose/, which viewers may not read: it returns passwords
        .route("/api/compose/{name}/credentials", get(catalog::get_credentials))
        .route("/api/compose", get(containers::compose_list).post(containers::compose_save))
        .route("/api/compose/{name}", get(containers::compose_get))
        .route("/api/compose/{name}/logs", get(containers::compose_logs))
        .route("/api/compose/{name}/{action}", post(containers::compose_action))
        .route("/api/registries", get(containers::registries).post(containers::registry_login))
        .route("/api/registries/{server}", delete(containers::registry_logout))
        .route("/api/container-updates", post(containers::check_updates))
        .route("/api/container-backups", get(containers::container_backups))
        .route("/api/container-backups/{name}/restore", post(containers::restore_container))
        .route("/api/vms", get(vms::list).post(vms::create))
        .route("/api/vms/isos", get(vms::isos).post(vms::iso_download))
        .route("/api/vms/isos/status", get(vms::iso_status))
        .route("/api/vms/isos/{file}", delete(vms::iso_delete))
        .route("/api/vms/stats", get(vms::stats))
        .route("/api/vms/gpus", get(vms::gpus))
        .route("/api/vms/{name}/gpu/{action}", post(vms::gpu))
        .route("/api/vms/{name}/migrate", get(vms::migrate_status).post(vms::migrate))
        .route("/api/vms/{name}/template", post(vms::set_template))
        .route("/api/vms/os-variants", get(vms::os_variants))
        .route("/api/vms/{name}/clone", post(vms::clone))
        .route("/api/vms/{name}/snapshots", get(vms::snapshots))
        .route("/api/vms/{name}/snapshots/{snap}/{action}", post(vms::snapshot_action))
        .route("/api/vms/{name}/{action}", post(vms::action))
        .route("/api/services", get(services::list))
        .route("/api/services/{name}/{action}", post(services::action))
        .route("/api/logs", get(services::logs))
        .route("/api/runtimes", get(runtimes::list))
        .route("/api/apps", get(apps::list).post(apps::save))
        .route("/api/apps/status", get(apps::status))
        .route("/api/apps/{name}", get(apps::get))
        .route("/api/apps/{name}/logs", get(apps::logs))
        .route("/api/apps/{name}/errors", get(apps::errors))
        .route("/api/apps/{name}/overview", get(apps::overview))
        .route("/api/apps/{name}/traffic", get(lb::app_traffic))
        .route("/api/apps/{name}/preview", post(apps::preview))
        .route("/api/hooks/deploy/{name}/{token}", post(apps::hook_deploy))
        .route("/api/apps/{name}/rollback/{deploy}", post(apps::rollback))
        .route("/api/apps/{name}/{action}", post(apps::action))
        .route("/api/proxy", get(apps::proxy_status).post(apps::save_settings))
        .route("/api/connectivity", get(apps::connectivity))
        .route("/api/dns", get(dns::get).post(dns::save))
        .route("/api/dns/sync", post(dns::sync_now))
        .route("/api/tunnel", get(apps::tunnel_status).post(apps::tunnel))
        .route("/api/databases", get(databases::list).post(databases::create))
        .route("/api/databases/engines", get(databases::engines))
        .route("/api/databases/{name}/logs", get(databases::logs))
        .route("/api/databases/{name}/backups", get(databases::backups).post(databases::backup))
        .route("/api/databases/{name}/restore", post(databases::restore))
        .route("/api/databases/{name}/users", post(databases::add_user))
        .route("/api/databases/{name}/metrics", get(databases::metrics))
        .route("/api/databases/{name}/replica", post(databases::add_replica).delete(databases::remove_replica))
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
        .route("/api/ipv6", get(ipv6::status).post(ipv6::enable))
        .route("/api/custom-ports", get(network::custom_ports).post(network::add_custom_port))
        .route("/api/custom-ports/{proto}/{port}", delete(network::delete_custom_port))
        .route("/api/vpn", get(network::vpn).post(network::vpn_setup))
        .route("/api/router-ports", get(network::router_ports).post(network::router_ports_set))
        .route("/api/reachability", get(network::reachability).post(network::reachability_test))
        .route("/api/vpn/peers", post(network::vpn_add_peer))
        .route("/api/vpn/peers/{name}", delete(network::vpn_remove_peer))
        .route("/api/remote-desktop", get(network::remote_status))
        .route("/api/remote-desktop/enable", post(network::remote_enable))
        .route("/api/remote-desktop/disable", post(network::remote_disable))
        .route("/api/me", get(auth::me))
        .route("/api/audit", get(auth::audit_log))
        .route("/api/users", get(auth::users).post(auth::set_user))
        .route("/api/users/{name}", delete(auth::remove_user))
        .route("/api/users/{name}/mfa", delete(auth::mfa_reset))
        .route("/api/mfa/setup", post(auth::mfa_setup))
        .route("/api/mfa/enable", post(auth::mfa_enable))
        .route("/api/mfa/unlock", post(auth::mfa_unlock))
        .route("/api/mfa/disable", post(auth::mfa_disable))
        .route("/api/keys", get(auth::keys).post(auth::create_key))
        .route("/api/keys/remote", post(auth::set_remote))
        .route("/api/keys/{name}", delete(auth::delete_key))
        .route("/api/groups", get(auth::groups).post(auth::set_group))
        .route("/api/access", get(auth::access_log))
        .route("/api/system/updates", get(ops::updates))
        .route("/api/system/update", post(ops::update))
        .route("/api/system/updates/check", post(ops::check_updates))
        .route("/api/system/rollback", post(ops::rollback))
        .route("/api/system/repair", post(ops::repair))
        .route("/api/security", get(ops::security))
        .route("/api/security/unban", post(ops::unban))
        .route("/api/security/upgrade", post(ops::os_upgrade))
        .route("/api/security/scan", post(ops::scan))
        .route("/api/smtp", get(ops::get_smtp).post(ops::set_smtp))
        .route("/api/smtp/test", post(ops::test_smtp))
        .route("/api/files", get(ops::list_dir).post(ops::file_op))
        .route("/api/files/read", get(ops::read_file))
        .route("/api/metrics/history", get(monitoring::history))
        .route("/api/metrics/report", get(monitoring::report))
        .route("/api/lb", get(lb::list).post(lb::save))
        .route("/api/lb/metrics", get(lb::metrics))
        .route("/api/lb/{name}", delete(lb::delete))
        .route("/api/shares", get(shares::list).post(shares::save))
        .route("/api/shares/smb-password", post(shares::smb_password))
        .route("/api/shares/{name}", delete(shares::delete))
        .route("/api/s3", get(shares::s3_status).post(shares::s3_enable))
        .route("/api/s3/buckets", post(shares::s3_bucket))
        .route("/api/s3/keys", post(shares::s3_key))
        .route("/api/s3/keys/{name}", delete(shares::s3_delete_key))
        .route("/api/s3/{action}", post(shares::s3_action))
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
    apps::fail_interrupted(&state.store).await;
    tokio::spawn(apps::watch_git(state.store.clone()));
    tokio::spawn(dns::sync_loop(state.store.clone()));
    tokio::spawn(apps::run_cron(state.store.clone()));
    tokio::spawn(scheduler::run_loop(state.store.clone(), state.mon.clone(), state.alerts.clone()));
    // a crash mid-backup leaves this flag set; clear it on start
    let _ = state.store.update(|d| d.backup.running = false).await;
    tokio::spawn(monitoring::record(state.mon.clone()));
    tokio::spawn(lb::sample_traffic());
    tokio::spawn(shares::repair_include());
    tokio::spawn(network::router_loop(state.store.clone()));
    tokio::spawn(catalog::prune_recordings());
    tokio::spawn(containers::watch_crashes(state.store.clone()));
    {
        let s = state.store.clone();
        tokio::spawn(async move {
            let tcp = lb::tcp_ports(&s.lock().await.load_balancers.values().cloned().collect::<Vec<_>>());
            for p in [80, 443].into_iter().chain(tcp) { network::open_proxy_port(&s, p, "techomato web").await; }
            databases::open_public_ports(&s).await;
        });
    }
    let store = state.store.clone();
    let router = app(state);
    #[cfg(unix)]
    tokio::spawn(auth::remote_listener(store, router.clone()));
    #[cfg(not(unix))]
    let _ = store;
    serve(router).await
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
