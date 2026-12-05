//! Scheduled tasks, threshold alerts and webhook notifications.
use crate::auth::Identity;
use crate::cmd::{ApiResult, run};
use crate::store::{Store, now};
use crate::system::SharedMonitor;
use axum::{Extension, Json, extract::{Path, Query, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub name: String,
    /// backup | db-backup | app-deploy | app-restart | vm-start | vm-stop | container-restart | alert-cpu | alert-memory | alert-disk
    pub kind: String,
    pub target: String,
    pub every_minutes: u32,
    /// Percent, for alert-* kinds.
    pub threshold: f32,
    /// Called with a JSON body on alerts and on failures.
    pub webhook: String,
    /// Also email alerts and failures (uses the SMTP settings).
    pub email: bool,
    /// Recipients for this task; empty = the app's alert address (app tasks), else the default recipients.
    pub to: String,
    /// For uptime checks.
    pub url: String,
    pub enabled: bool,
    pub last_run: u64,
    pub last_result: String,
    pub history: Vec<(u64, bool, String)>,
    /// When this task last sent an alert; 0 after an edit, so the next check alerts again.
    pub alerted: u64,
}

#[derive(Serialize, Clone)]
pub struct Alert { pub ts: u64, pub level: String, pub title: String, pub message: String }

const KINDS: &[&str] = &["uptime", "system-update", "techomato-update", "backup", "db-backup", "app-deploy", "app-restart", "vm-start", "vm-stop", "container-restart", "alert-cpu", "alert-memory", "alert-disk"];
/// A CPU, memory or disk alert that stays high is repeated this often.
const ALERT_REPEAT: u64 = 60 * 60;

/// Run now always alerts; a scheduled check only when no alert went out in the last hour.
fn alert_due(manual: bool, alerted: u64, now: u64) -> bool { manual || now.saturating_sub(alerted) >= ALERT_REPEAT }

fn bad(m: &str) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }

pub async fn list(State(s): State<Store>, Extension(who): Extension<Identity>) -> Json<Value> {
    let mut tasks = s.lock().await.tasks.clone();
    if who.role == "viewer" {
        for t in &mut tasks {
            if !t.webhook.is_empty() { t.webhook = crate::report::MASK.into(); } // the address itself is the secret
            t.url = crate::report::mask_url(&t.url);
        }
    }
    Json(json!({ "tasks": tasks, "kinds": KINDS }))
}

/// These do what System and Backups reserve for administrators, so tasks of these kinds are theirs too.
fn admin_kind(kind: &str) -> bool { ["system-update", "techomato-update", "backup"].contains(&kind) }

async fn guard(s: &Store, who: &Identity, id: &str, new_kind: &str) -> ApiResult<()> {
    if who.role == "admin" { return Ok(()); }
    let existing = s.lock().await.tasks.iter().any(|t| t.id == id && admin_kind(&t.kind));
    if existing || admin_kind(new_kind) { return Err((StatusCode::FORBIDDEN, "Only administrators can manage update and backup tasks".into())); }
    Ok(())
}

pub async fn save(State(s): State<Store>, Extension(who): Extension<Identity>, Json(mut t): Json<Task>) -> ApiResult<Json<Value>> {
    guard(&s, &who, &t.id, &t.kind).await?;
    if !KINDS.contains(&t.kind.as_str()) { return Err(bad("unknown task kind")); }
    if !t.target.is_empty() && !crate::cmd::valid_name(&t.target) { return Err(bad("invalid target")); }
    if t.kind == "uptime" && !(t.url.starts_with("http://") || t.url.starts_with("https://")) { return Err(bad("uptime checks need an http(s) URL")); }
    if !t.webhook.is_empty() && !(t.webhook.starts_with("https://") || t.webhook.starts_with("http://")) { return Err(bad("webhook must be an http(s) URL")); }
    if t.every_minutes == 0 { t.every_minutes = if t.kind.starts_with("alert-") || t.kind == "uptime" { 1 } else { 1440 }; }
    if t.id.is_empty() { t.id = format!("{}{}", now(), crate::store::random_secret(4)); }
    if !crate::ops::valid_recipients(&t.to) { return Err(bad("enter email addresses separated by commas")); }
    t.alerted = 0;
    s.update(|d| {
        if let Some(old) = d.tasks.iter_mut().find(|x| x.id == t.id) {
            (t.last_run, t.last_result, t.history) = (old.last_run, old.last_result.clone(), old.history.clone());
            *old = t;
        } else {
            d.tasks.push(t);
        }
    }).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete(State(s): State<Store>, Extension(who): Extension<Identity>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    guard(&s, &who, &id, "").await?;
    s.update(|d| d.tasks.retain(|t| t.id != id)).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn run_now(State(s): State<Store>, State(m): State<SharedMonitor>, State(a): State<Alerts>, Extension(who): Extension<Identity>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    guard(&s, &who, &id, "").await?;
    let t = s.lock().await.tasks.iter().find(|t| t.id == id).cloned().ok_or((StatusCode::NOT_FOUND, "no such task".to_string()))?;
    tokio::spawn(execute(s, m, a, t, true));
    Ok(Json(json!({ "started": true })))
}

pub type Alerts = std::sync::Arc<std::sync::Mutex<Vec<Alert>>>;

pub fn push_alert(alerts: &Alerts, level: &str, title: &str, message: &str) {
    let mut a = alerts.lock().unwrap();
    a.push(Alert { ts: now(), level: level.into(), title: title.into(), message: message.into() });
    let excess = a.len().saturating_sub(200);
    a.drain(..excess);
}

#[derive(Deserialize)]
pub struct Since { since: Option<u64> }

pub async fn alerts(State(a): State<Alerts>, Query(q): Query<Since>) -> Json<Value> {
    let since = q.since.unwrap_or(0);
    Json(json!(a.lock().unwrap().iter().filter(|x| x.ts > since).cloned().collect::<Vec<_>>()))
}

/// Sends an alert by webhook and, when enabled, email; a failed email shows up in the alerts list.
async fn notify(s: &Store, alerts: &Alerts, t: &Task, subject: &str, body: Value, reason: &str) {
    let recovered = body["up"] == true;
    webhook(&t.webhook, body.clone()).await;
    if t.email {
        let mut to = t.to.clone();
        if to.is_empty() && t.kind.starts_with("app-") {
            to = s.lock().await.apps.get(&t.target).filter(|a| a.email_alerts).map(|a| a.alert_to.clone()).unwrap_or_default();
        }
        if let Err(e) = crate::ops::alert_mail(s, &to, subject, &crate::report::task(s, t, subject, reason, recovered).await).await {
            push_alert(alerts, "error", &format!("Email for \"{}\" was not sent", t.name), &format!("{e}. Check System → Email alerts and send a test email."));
        }
    }
}

async fn webhook(url: &str, body: Value) {
    if url.is_empty() { return; }
    let _ = run("curl", &["-fsS", "--max-time", "10", "-X", "POST", "-H", "Content-Type: application/json", "-d", &body.to_string(), "--", url]).await;
}

/// Returns the current value of a metric as a percentage.
fn metric(m: &SharedMonitor, kind: &str) -> Option<f32> {
    let mon = m.lock().unwrap();
    let s = mon.history.back()?;
    match kind {
        "alert-cpu" => Some(s.cpu),
        "alert-memory" => Some(s.mem_used as f32 / s.mem_total.max(1) as f32 * 100.0),
        _ => None,
    }
}

async fn execute(s: Store, m: SharedMonitor, alerts: Alerts, mut t: Task, manual: bool) {
    let everything = crate::ops::tells_everything(&s).await;
    // "everything" includes the alerts and failures of tasks without their own email tick
    if everything && !t.email {
        t.to.clear(); // addresses left behind an unticked box are not used
        t.email = forced_email(&t.kind, manual, t.history.last().map(|h| h.1));
    }
    let started = now();
    let mut alerted = None;
    let target = t.target.as_str();
    let result: Result<String, String> = match t.kind.as_str() {
        "backup" => crate::backups::run_backup(s.clone()).await,
        "db-backup" => match s.lock().await.databases.get(target).cloned() {
            Some(d) => crate::databases::dump(&d).await,
            None => Err(format!("database {target} no longer exists")),
        },
        "app-deploy" => match crate::apps::start_deploy(&s, target, None, "scheduled").await {
            Ok(id) => crate::apps::wait_deploy(&s, target, &id).await,
            Err(e) => Err(e.1),
        },
        "app-restart" => {
            let ids = run("docker", &["ps", "-q", "--filter", &format!("label=techomato.app={target}")]).await.unwrap_or_default();
            let mut args = vec!["restart"];
            args.extend(ids.split_whitespace());
            if args.len() == 1 { Err("no running replicas".into()) } else { run("docker", &args).await.map_err(|e| e.1) }
        }
        // Ubuntu packages; --wait so a failed upgrade is reported as a failed run
        "system-update" => run("systemd-run", &["--unit=techomato-os-update", "--collect", "--wait", "--quiet", "--setenv=DEBIAN_FRONTEND=noninteractive",
            "sh", "-c", "apt-get update -q && apt-get -y -q -o Dpkg::Options::=--force-confold upgrade"]).await.map(|_| "Ubuntu packages upgraded".into()).map_err(|e| e.1),
        "techomato-update" => run("systemd-run", &["--unit=techomato-update", "--collect", "/usr/sbin/techomato-update"]).await.map(|_| "update started".into()).map_err(|e| e.1),
        "uptime" => {
            let out = run("curl", &["-sS", "-o", "/dev/null", "-L", "--max-time", "10", "-w", "%{http_code} %{time_total}", "--", &t.url]).await;
            let (code, secs) = out.as_deref().unwrap_or("000 0").split_once(' ').unwrap_or(("000", "0"));
            let ms = (secs.trim().parse::<f64>().unwrap_or(0.0) * 1000.0) as u64;
            let was_up = t.history.last().is_none_or(|h| h.1);
            if code.starts_with('2') || code.starts_with('3') {
                if !was_up { push_alert(&alerts, "info", &format!("{} is back up", t.name), &crate::report::mask_url(&t.url)); notify(&s, &alerts, &t, &format!("{} is back up", t.name), json!({ "check": t.name, "url": t.url, "up": true }), "answering again").await; }
                Ok(format!("HTTP {code} in {ms} ms"))
            } else {
                let msg = match out { Ok(_) => format!("HTTP {code}"), Err(e) => e.1 };
                if was_up || manual || t.alerted == 0 { alerted = Some(started); push_alert(&alerts, "error", &format!("{} is down", t.name), &msg); notify(&s, &alerts, &t, &format!("{} is down", t.name), json!({ "check": t.name, "url": t.url, "up": false, "error": msg }), &msg).await; }
                Err(msg)
            }
        }
        "vm-start" => run("virsh", &["-c", "qemu:///system", "start", target]).await.map_err(|e| e.1),
        "vm-stop" => run("virsh", &["-c", "qemu:///system", "shutdown", target]).await.map_err(|e| e.1),
        "container-restart" => run("docker", &["restart", target]).await.map_err(|e| e.1),
        k => {
            let v = if k == "alert-disk" { crate::monitoring::root_disk() } else { metric(&m, k) };
            match v {
                Some(v) if v >= t.threshold => {
                    let what = k.trim_start_matches("alert-");
                    let msg = format!("{what} at {v:.0}% (threshold {:.0}%)", t.threshold);
                    if alert_due(manual, t.alerted, started) {
                        alerted = Some(started);
                        push_alert(&alerts, "warning", &t.name, &msg);
                        notify(&s, &alerts, &t, &format!("Alert: {}", t.name), json!({ "alert": t.name, "message": msg, "ts": started }), &msg).await;
                    }
                    Err(msg)
                }
                Some(v) => Ok(format!("{v:.0}%, below {:.0}%: no alert sent", t.threshold)),
                None => Ok("no data yet".into()),
            }
        }
    };
    let (ok, full) = match result { Ok(m) => (true, m), Err(e) => (false, e) };
    let msg: String = full.trim().chars().take(300).collect(); // the history keeps it short; the email gets all of it
    if !ok && !t.kind.starts_with("alert-") && t.kind != "uptime" {
        push_alert(&alerts, "error", &format!("{} failed", t.name), &msg);
        notify(&s, &alerts, &t, &format!("{} failed", t.name), json!({ "task": t.name, "kind": t.kind, "ok": false, "message": msg, "ts": started }), &full).await;
    }
    // not for checks that run every few minutes and find nothing; a redeploy emails its own result
    if ok && everything && !t.kind.starts_with("alert-") && t.kind != "uptime" && t.kind != "app-deploy" {
        crate::ops::tell(&s, &t.to, format!("{} succeeded", t.name), format!("Task \"{}\" ({}) succeeded.\n\n{msg}", t.name, t.kind)).await;
    }
    let _ = s.update(|d| if let Some(x) = d.tasks.iter_mut().find(|x| x.id == t.id) {
        x.last_run = started;
        if let Some(a) = alerted { x.alerted = a; }
        x.last_result = msg.clone();
        x.history.push((started, ok, msg));
        let excess = x.history.len().saturating_sub(50);
        x.history.drain(..excess);
    }).await;
}

/// Whether "everything" emails a task that has no email tick: not each repeat of the same failure, which would
/// use up the mail limit. Checks space their own alerts, and must still say when a site is back.
fn forced_email(kind: &str, manual: bool, last_ok: Option<bool>) -> bool {
    manual || kind == "uptime" || kind.starts_with("alert-") || last_ok != Some(false)
}

/// Runs due tasks; checked every 30 seconds.
pub async fn run_loop(s: Store, m: SharedMonitor, alerts: Alerts) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        let due: Vec<Task> = s.lock().await.tasks.iter()
            .filter(|t| t.enabled && now().saturating_sub(t.last_run) >= t.every_minutes as u64 * 60)
            .cloned().collect();
        for t in due {
            // mark first so a slow task isn't started twice
            let _ = s.update(|d| if let Some(x) = d.tasks.iter_mut().find(|x| x.id == t.id) { x.last_run = now() }).await;
            tokio::spawn(execute(s.clone(), m.clone(), alerts.clone(), t, false));
        }
    }
}

#[cfg(test)]
mod alert_tests {
    #[test]
    fn unticked_tasks_email_a_failure_once() {
        use super::forced_email as f;
        assert!(f("app-restart", false, None) && f("app-restart", false, Some(true)));
        assert!(!f("app-restart", false, Some(false)));
        assert!(f("app-restart", true, Some(false))); // Run now
        assert!(f("uptime", false, Some(false)) && f("alert-cpu", false, Some(false)));
    }

    #[test]
    fn when_alerts_are_due() {
        use super::alert_due;
        assert!(alert_due(false, 0, 10_000)); // never alerted, or edited since
        assert!(!alert_due(false, 10_000, 10_060));
        assert!(alert_due(true, 10_000, 10_060)); // Run now
        assert!(alert_due(false, 10_000, 13_600));
    }
}
