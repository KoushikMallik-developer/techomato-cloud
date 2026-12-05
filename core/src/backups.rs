//! Encrypted, deduplicated, incremental server backups with Restic.
use crate::cmd::ApiResult;
use crate::store::{Store, now};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const DEFAULT_PATHS: &[&str] = &["/etc", "/var/lib/techomato", "/var/lib/docker/volumes", "/var/lib/libvirt/images", "/srv", "/home"];

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct BackupConfig {
    /// Local path or any Restic backend: s3:…, b2:…, sftp:…, rest:…
    pub repo: String,
    pub password: String,
    /// Backend credentials, e.g. AWS_ACCESS_KEY_ID / AWS_SECRET_ACCESS_KEY.
    pub env: BTreeMap<String, String>,
    pub paths: Vec<String>,
    pub excludes: Vec<String>,
    pub keep_daily: u32,
    pub keep_weekly: u32,
    pub keep_monthly: u32,
    pub last_run: u64,
    pub last_result: String,
    pub running: bool,
}

fn err(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

async fn restic_output(c: &BackupConfig, args: &[&str]) -> Result<std::process::Output, String> {
    if c.repo.is_empty() { return Err("Backups are not configured yet".into()); }
    tokio::process::Command::new("restic")
        .args(args)
        .env("RESTIC_REPOSITORY", &c.repo)
        .env("RESTIC_PASSWORD", &c.password)
        .envs(&c.env)
        .output().await.map_err(|e| format!("restic is not available: {e}"))
}

async fn restic(c: &BackupConfig, args: &[&str]) -> Result<String, String> {
    let out = restic_output(c, args).await?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().into()) }
}

/// Folders every backup leaves out: copies restored earlier, and a repository on this server (it would back up itself).
fn own_excludes(repo: &str, paths: &[String]) -> Vec<String> {
    let mut out = vec![crate::store::data_dir().join("restore").to_string_lossy().into_owned()];
    let local = repo.strip_prefix("local:").unwrap_or(repo).trim_end_matches('/');
    // never when a chosen folder lies in the repository's folder: excluding it would silently drop that data
    if local.starts_with('/') && !paths.iter().any(|p| std::path::Path::new(p).starts_with(local)) { out.push(local.to_string()); }
    out
}

/// What a run that saved a snapshot reports. Both problem cases are an Err, so a scheduled backup still raises its alert.
fn outcome(summary: &str, failed_dumps: &[String], unread: Option<&str>) -> Result<String, String> {
    let unread = unread.map(|u| format!("Some files could not be read:\n{}", u.lines().take(10).collect::<Vec<_>>().join("\n")));
    if !failed_dumps.is_empty() {
        let mut m = format!("Failed: the backup was saved, but these database dumps failed: {}", failed_dumps.join("; "));
        if let Some(u) = unread { m = format!("{m}\n{u}"); }
        return Err(m);
    }
    match unread {
        Some(u) => Err(format!("Saved with warnings: {summary}. {u}")),
        None => Ok(summary.to_string()),
    }
}

type Listing = Option<(std::time::Instant, String, Value)>;
/// The page polls every few seconds and a listing may be a billed call to cloud storage: remembered for a minute.
static SNAPSHOTS: std::sync::Mutex<Listing> = std::sync::Mutex::new(None);

fn forget_snapshots() { *SNAPSHOTS.lock().unwrap() = None; }

async fn snapshots(c: &BackupConfig) -> Value {
    if c.repo.is_empty() { return json!([]); }
    if let Some((at, repo, v)) = SNAPSHOTS.lock().unwrap().as_ref() && *repo == c.repo && at.elapsed().as_secs() < 60 { return v.clone(); }
    let v: Value = restic(c, &["snapshots", "--json"]).await.ok().and_then(|o| serde_json::from_str(&o).ok()).unwrap_or(json!([]));
    *SNAPSHOTS.lock().unwrap() = Some((std::time::Instant::now(), c.repo.clone(), v.clone()));
    v
}

/// Disks mounted inside the chosen folders: `--one-file-system` skips them unless they are named too.
/// The disk holding a local repository is left out, so a backup never contains itself.
fn nested_mounts(mounts: &str, paths: &[String], repo: &str) -> Vec<String> {
    const DISKS: &[&str] = &["ext2", "ext3", "ext4", "xfs", "btrfs", "zfs", "f2fs", "vfat", "exfat", "ntfs", "ntfs3", "fuseblk"];
    let inside = |child: &str, parent: &str| child.starts_with(&format!("{}/", parent.trim_end_matches('/')));
    let mut out: Vec<String> = mounts.lines().filter_map(|l| {
        let mut f = l.split_whitespace().skip(1);
        let (at, kind) = (f.next()?.replace("\\040", " "), f.next()?);
        let wanted = DISKS.contains(&kind) && paths.iter().any(|p| inside(&at, p)) && !paths.contains(&at);
        (wanted && repo != at && !inside(repo, &at)).then_some(at)
    }).collect();
    out.sort();
    out.dedup();
    out
}

pub async fn get(State(s): State<Store>, axum::Extension(who): axum::Extension<crate::auth::Identity>) -> Json<Value> {
    let mut c = s.lock().await.backup.clone();
    let snapshots = snapshots(&c).await;
    if who.role == "viewer" {
        c.repo = crate::report::mask_url_logins(&c.repo);
        c.last_result = crate::report::mask_url_logins(&c.last_result);
    }
    let mut cfg = json!(c);
    cfg["password"] = json!(if c.password.is_empty() { "" } else { "••••••••" });
    cfg["env"] = json!(c.env.keys().collect::<Vec<_>>());
    Json(json!({ "config": cfg, "snapshots": snapshots, "default_paths": DEFAULT_PATHS }))
}

/// Saves settings and initialises the repository if it doesn't exist yet.
pub async fn configure(State(s): State<Store>, Json(mut b): Json<BackupConfig>) -> ApiResult<Json<Value>> {
    if b.repo.starts_with('-') { return Err((StatusCode::BAD_REQUEST, "invalid repository".into())); }
    let prev = s.lock().await.backup.clone();
    if b.password.is_empty() || b.password == "••••••••" { b.password = prev.password.clone(); }
    if b.password.is_empty() { return Err((StatusCode::BAD_REQUEST, "Set a repository password — without it backups cannot be restored".into())); }
    // the UI only ever sees key names: an empty value means "keep the saved secret"; a removed key is deleted
    for (k, v) in b.env.iter_mut() { if v.is_empty() { if let Some(p) = prev.env.get(k) { *v = p.clone() } } }
    b.env.retain(|_, v| !v.is_empty());
    if b.paths.is_empty() { b.paths = DEFAULT_PATHS.iter().map(|s| s.to_string()).collect(); }
    if b.paths.iter().chain(&b.excludes).any(|p| p.starts_with('-')) { return Err((StatusCode::BAD_REQUEST, "invalid path".into())); }
    if b.keep_daily + b.keep_weekly + b.keep_monthly == 0 { (b.keep_daily, b.keep_weekly, b.keep_monthly) = (7, 4, 6); }
    if restic(&b, &["cat", "config"]).await.is_err() {
        restic(&b, &["init"]).await.map_err(err)?;
    }
    // taken at the moment of saving: a run may have started or finished meanwhile
    s.update(|d| { (b.last_run, b.last_result, b.running) = (d.backup.last_run, d.backup.last_result.clone(), d.backup.running); d.backup = b }).await.map_err(err)?;
    forget_snapshots();
    Ok(Json(json!({ "ok": true })))
}

const RUNNING: &str = "a backup is already running";

/// Full run: dump every managed database (for consistent copies), back up, apply retention.
pub async fn run_backup(s: Store) -> Result<String, String> {
    // checked and claimed in one step, so two callers cannot both start
    let claimed = s.update(|d| (!std::mem::replace(&mut d.backup.running, true)).then(|| d.backup.clone())).await.map_err(|e| e.to_string())?;
    let Some(c) = claimed else { return Err(RUNNING.into()) };
    let result = async {
        let dbs: Vec<_> = s.lock().await.databases.values().cloned().collect();
        // one stopped database must not keep everything else from being backed up
        let mut failed = vec![];
        for d in dbs { if let Err(e) = crate::databases::dump(&d).await { failed.push(format!("{} ({})", d.name, e.trim())); } }
        let mut args: Vec<String> = vec!["backup".into(), "--tag".into(), "techomato".into(), "--one-file-system".into()];
        for e in c.excludes.iter().chain(&crate::catalog::unbacked_recordings()).chain(&own_excludes(&c.repo, &c.paths)) { args.extend(["--exclude".into(), e.clone()]); }
        args.extend(c.paths.iter().filter(|p| std::path::Path::new(p).exists()).cloned());
        args.extend(nested_mounts(&std::fs::read_to_string("/proc/mounts").unwrap_or_default(), &c.paths, &c.repo));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = restic_output(&c, &refs).await?;
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        // restic exits with 3 when the snapshot was saved but some files could not be read
        let unread = match out.status.code() { Some(0) => None, Some(3) => Some(stderr), _ => return Err(stderr) };
        let (d, w, m) = (c.keep_daily.to_string(), c.keep_weekly.to_string(), c.keep_monthly.to_string());
        restic(&c, &["forget", "--prune", "--tag", "techomato", "--keep-daily", &d, "--keep-weekly", &w, "--keep-monthly", &m]).await?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let summary = stdout.lines().rev().find(|l| l.starts_with("snapshot")).unwrap_or("Backup finished");
        Ok(outcome(summary, &failed, unread.as_deref()))
    }.await.unwrap_or_else(|e: String| Err(format!("Failed: {e}")));
    let msg = match &result { Ok(m) | Err(m) => m.clone() };
    forget_snapshots();
    let _ = s.update(|d| { d.backup.running = false; d.backup.last_run = now(); d.backup.last_result = msg; }).await;
    result
}

pub async fn run(State(s): State<Store>) -> Json<Value> {
    tokio::spawn(async move {
        let (status, block, text) = match run_backup(s.clone()).await {
            Ok(m) => ("SUCCESS", "Output", m),
            Err(e) if e == RUNNING => return, // a second click; the run that is on sends its own result
            Err(e) => ("FAILED", "Error", e),
        };
        let repo = crate::report::mask_url_logins(&s.lock().await.backup.repo);
        let fields = [("Job name", "Server backup".into()), ("Started with", "Run backup".into()), ("Repository", repo)];
        let (subject, body) = crate::report::mail(&s, status, "Server backup", &fields, &crate::report::section(block, &text)).await;
        crate::ops::tell(&s, "", subject, body).await;
    });
    Json(json!({ "started": true }))
}

/// Verifies repository integrity (backup verification).
pub async fn check(State(s): State<Store>) -> ApiResult<Json<Value>> {
    let c = s.lock().await.backup.clone();
    Ok(Json(json!({ "output": restic(&c, &["check", "--read-data-subset=5%"]).await.map_err(err)? })))
}

#[derive(Deserialize)]
pub struct RestoreReq { snapshot: String, target: String, include: Option<String> }

/// Restores a snapshot into a folder (default /var/lib/techomato/restore/<id>) so nothing live is overwritten.
pub async fn restore(State(s): State<Store>, Json(r): Json<RestoreReq>) -> ApiResult<Json<Value>> {
    if !r.snapshot.chars().all(|c| c.is_ascii_hexdigit()) || r.snapshot.is_empty() { return Err((StatusCode::BAD_REQUEST, "invalid snapshot".into())); }
    let target = if r.target.is_empty() { crate::store::data_dir().join("restore").join(&r.snapshot).to_string_lossy().into_owned() } else { r.target };
    if !target.starts_with('/') { return Err((StatusCode::BAD_REQUEST, "target must be an absolute path".into())); }
    let c = s.lock().await.backup.clone();
    let mut args = vec!["restore", r.snapshot.as_str(), "--target", target.as_str()];
    if let Some(i) = r.include.as_deref().filter(|i| !i.is_empty()) {
        if i.starts_with('-') { return Err((StatusCode::BAD_REQUEST, "invalid path".into())); }
        args.extend(["--include", i]);
    }
    restic(&c, &args).await.map_err(err)?;
    Ok(Json(json!({ "restored_to": target })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_backup_never_contains_itself() {
        let paths: Vec<String> = ["/home", "/mnt/disk/data"].map(String::from).to_vec();
        let has = |repo: &str, dir: &str| super::own_excludes(repo, &paths).iter().any(|e| e == dir);
        let remote = super::own_excludes("s3:host/bucket", &paths);
        assert!(remote.len() == 1 && remote[0].ends_with("restore"));
        assert!(has("/home/backup/", "/home/backup") && has("local:/home/backup", "/home/backup"));
        assert!(!has("/mnt/disk", "/mnt/disk") && !has("/home", "/home"));
    }

    #[test]
    fn problems_are_reported_and_still_alert() {
        assert_eq!(super::outcome("snapshot a saved", &[], None), Ok("snapshot a saved".into()));
        assert!(super::outcome("snapshot a saved", &[], Some("denied")).unwrap_err().starts_with("Saved with warnings: snapshot a saved"));
        let both = super::outcome("snapshot a saved", &["shop (stopped)".into()], Some("denied")).unwrap_err();
        assert!(both.starts_with("Failed:") && both.contains("shop (stopped)") && both.contains("denied"));
    }

    #[test]
    fn disks_inside_backup_folders_are_included() {
        let mounts = "/dev/a / ext4 rw 0 0\n/dev/b /srv/media ext4 rw 0 0\n/dev/c /srv/repo ext4 rw 0 0\nnas:/x /srv/nas nfs rw 0 0\noverlay /var/lib/docker/volumes/x overlay rw 0 0\n/dev/d /home ext4 rw 0 0\n/dev/e /mnt/other xfs rw 0 0\n/dev/f /srv/my\\040disk xfs rw 0 0\n";
        let paths: Vec<String> = ["/srv", "/home", "/var/lib/docker/volumes"].map(String::from).to_vec();
        assert_eq!(super::nested_mounts(mounts, &paths, "/srv/repo/restic"), ["/srv/media", "/srv/my disk"]);
    }
}
