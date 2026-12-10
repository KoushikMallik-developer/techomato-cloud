//! Updates, repair, security scanning, email notifications and the file manager.
use crate::cmd::{ApiResult, run};
use crate::store::{Store, data_dir};
use axum::{Json, extract::{Query, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }
fn err(e: impl ToString) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()) }

/// Runs a long job in its own transient systemd unit so it survives Core restarting itself.
pub(crate) async fn detached(unit: &str, cmd: &[&str]) -> ApiResult<()> {
    let _ = run("systemctl", &["reset-failed", unit]).await;
    let unit_arg = format!("--unit={unit}");
    let mut args = vec![unit_arg.as_str(), "--collect", "--quiet"];
    args.extend_from_slice(cmd);
    run("systemd-run", &args).await.map(|_| ())
}

pub(crate) async fn unit_log(unit: &str) -> String {
    run("journalctl", &["-u", unit, "-n", "200", "--no-pager", "-o", "cat"]).await.unwrap_or_default()
}

pub(crate) async fn unit_active(unit: &str) -> bool {
    run("systemctl", &["is-active", unit]).await.map(|s| s.trim() == "active" || s.trim() == "activating").unwrap_or(false)
}

// ---------- Updates & repair ----------

pub async fn updates() -> Json<Value> {
    // techomato-update knows whether this install comes from the apt repository or a source checkout
    let current = run("techomato-update", &["--current"]).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let releases: Vec<String> = run("techomato-update", &["--list"]).await.map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default();
    let available = run("techomato-update", &["--check"]).await.ok().and_then(|s| s.trim().lines().last().and_then(|l| l.parse::<u32>().ok()));
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "release": current,
        "releases": releases,
        "available": available,
        "latest": run("techomato-update", &["--latest"]).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        // apt always checks the repository signature; source installs only when asked to
        "signed_only": std::path::Path::new("/etc/techomato/require-signed").exists() || !std::path::Path::new("/etc/techomato/source").exists(),
        "updating": unit_active("techomato-update").await,
        "repairing": unit_active("techomato-repair").await,
        "update_log": unit_log("techomato-update").await,
        "repair_log": unit_log("techomato-repair").await,
    }))
}

/// Asks the package repository right away instead of waiting for the hourly check.
pub async fn check_updates() -> ApiResult<Json<Value>> {
    run("techomato-update", &["--check-now"]).await?;
    Ok(updates().await)
}

pub async fn update() -> ApiResult<Json<Value>> {
    detached("techomato-update", &["/usr/sbin/techomato-update"]).await?;
    Ok(Json(json!({ "started": true })))
}

pub async fn rollback(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let v = b["release"].as_str().unwrap_or_default();
    if v.is_empty() || v.contains('/') || v.starts_with('.') || v.starts_with('-') { return Err(bad("invalid release")); }
    detached("techomato-update", &["/usr/sbin/techomato-update", "--rollback", v]).await?;
    Ok(Json(json!({ "started": true })))
}

/// Re-runs provisioning: reinstalls missing packages, fixes groups and directories, restarts Core.
pub async fn repair() -> ApiResult<Json<Value>> {
    detached("techomato-repair", &["/usr/sbin/techomato-setup"]).await?;
    Ok(Json(json!({ "started": true })))
}

// ---------- Security ----------

/// Installs Ubuntu's pending updates now, in the same systemd unit the scheduled task uses, so Security shows the run.
pub async fn os_upgrade() -> ApiResult<Json<Value>> {
    if unit_active("techomato-os-update").await { return Err(bad("Ubuntu updates are already being installed")); }
    detached("techomato-os-update", &["--setenv=DEBIAN_FRONTEND=noninteractive", "sh", "-c",
        "apt-get update -q && apt-get -y -q -o Dpkg::Options::=--force-confold upgrade"]).await?;
    Ok(Json(json!({ "started": true })))
}

pub async fn security() -> Json<Value> {
    // Ubuntu 24.04 starts sshd on demand, so until the first SSH login its runtime directory is missing and sshd -T fails
    #[cfg(unix)]
    let _ = std::fs::create_dir_all("/run/sshd");
    // the apt simulation takes seconds; run every check at once
    let (f2b, ssh, os_updating, upgrades, unattended) = tokio::join!(
        run("fail2ban-client", &["status", "sshd"]),
        run("sshd", &["-T"]),
        unit_active("techomato-os-update"),
        run("apt-get", &["-s", "-o", "Debug::NoLocking=1", "upgrade"]),
        run("systemctl", &["is-enabled", "unattended-upgrades"]),
    );
    let num = |s: &str, k: &str| s.lines().find(|l| l.contains(k)).and_then(|l| l.rsplit(':').next()).map(|v| v.trim().to_string());
    let ssh = ssh.unwrap_or_default();
    let ssh_opt = |k: &str| ssh.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).map(String::from);
    let upgrades = upgrades.unwrap_or_default();
    let pending = upgrades.lines().filter(|l| l.starts_with("Inst ")).count();
    let security = upgrades.lines().filter(|l| l.starts_with("Inst ") && l.contains("-security")).count();
    Json(json!({
        "fail2ban": f2b.as_ref().ok().map(|s| json!({
            "currently_banned": num(s, "Currently banned"), "total_banned": num(s, "Total banned"),
            "banned_ips": s.lines().find(|l| l.contains("Banned IP list")).and_then(|l| l.split_once(':')).map(|(_, v)| v.split_whitespace().collect::<Vec<_>>()),
        })),
        "ssh": { "password_auth": ssh_opt("passwordauthentication"), "root_login": ssh_opt("permitrootlogin"), "port": ssh_opt("port") },
        "updates": { "pending": pending, "security": security, "installing": os_updating },
        "unattended_upgrades": unattended.map(|s| s.trim() == "enabled").unwrap_or(false),
    }))
}

pub async fn unban(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let ip = b["ip"].as_str().unwrap_or_default();
    if ip.parse::<std::net::IpAddr>().is_err() { return Err(bad("invalid IP")); }
    run("fail2ban-client", &["set", "sshd", "unbanip", ip]).await?;
    Ok(Json(json!({ "ok": true })))
}

/// Scans a container image for HIGH/CRITICAL CVEs with Trivy (run as a throwaway container).
pub async fn scan(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let image = b["image"].as_str().unwrap_or_default();
    crate::cmd::check_name(image)?;
    let out = run("docker", &["run", "--rm", "-v", "/var/run/docker.sock:/var/run/docker.sock", "-v", "techomato-trivy-cache:/root/.cache",
        "aquasec/trivy:latest", "image", "--quiet", "--format", "json", "--severity", "HIGH,CRITICAL", image]).await?;
    let report: Value = serde_json::from_str(&out).map_err(err)?;
    let vulns: Vec<Value> = report["Results"].as_array().into_iter().flatten()
        .flat_map(|r| r["Vulnerabilities"].as_array().cloned().unwrap_or_default().into_iter().map(move |v| json!({
            "target": r["Target"], "id": v["VulnerabilityID"], "package": v["PkgName"], "installed": v["InstalledVersion"],
            "fixed": v["FixedVersion"], "severity": v["Severity"], "title": v["Title"],
        }))).collect();
    let critical = vulns.iter().filter(|v| v["severity"] == "CRITICAL").count();
    Ok(Json(json!({ "image": image, "total": vulns.len(), "critical": critical, "high": vulns.len() - critical, "vulnerabilities": vulns })))
}

// ---------- Email ----------

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Smtp {
    /// smtps://smtp.example.com:465 or smtp://host:587 (STARTTLS)
    pub url: String,
    pub username: String,
    pub password: String,
    pub from: String,
    pub to: String,
    /// Also email what succeeds: every change, deploy, backup and task run.
    pub everything: bool,
}

/// Comma-separated addresses; empty means "use the default recipients".
pub fn valid_recipients(s: &str) -> bool {
    s.split(',').map(str::trim).filter(|a| !a.is_empty())
        .all(|a| a.contains('@') && !a.starts_with('-') && !a.contains(|c: char| c.is_whitespace() || "<>;".contains(c)))
}

/// Emails an alert to `to`, or to the default recipients from System → Email alerts when `to` is empty.
pub async fn alert_mail(store: &Store, to: &str, subject: &str, body: &str) -> Result<(), String> {
    let mut smtp = store.lock().await.smtp.clone();
    if !to.trim().is_empty() { smtp.to = to.into(); }
    send_mail(&smtp, subject, body).await
}

/// Whether "email me about everything" is on and there is a server to send through.
pub async fn tells_everything(store: &Store) -> bool {
    let d = store.lock().await;
    d.smtp.everything && !d.smtp.url.is_empty()
}

/// An "everything" email, sent in the background so nothing waits for the mail server.
pub async fn tell(store: &Store, to: &str, subject: String, body: String) {
    if !tells_everything(store).await { return; }
    let (store, to) = (store.clone(), to.to_string());
    tokio::spawn(async move {
        if let Err(e) = alert_mail(&store, &to, &subject, &body).await { eprintln!("email \"{subject}\" was not sent: {e}"); }
    });
}

fn base64(data: &[u8]) -> String {
    const SET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    data.chunks(3).flat_map(|c| {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        (0..4).map(move |i| if i <= c.len() { SET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}

/// A header that may hold non-English letters, as RFC 2047 words short enough for a header line.
fn header(text: &str) -> String {
    let text = text.replace(['\r', '\n'], " ");
    if text.is_ascii() { return text; }
    let (mut words, mut word) = (vec![], String::new());
    for c in text.chars() {
        if word.len() + c.len_utf8() > 42 { words.push(std::mem::take(&mut word)); }
        word.push(c);
    }
    words.push(word);
    words.iter().map(|w| format!("=?UTF-8?B?{}?=", base64(w.as_bytes()))).collect::<Vec<_>>().join("\r\n ")
}

/// The whole mail: plain text for mail programs that want it, the same laid out as HTML for the rest.
/// Both are base64: log lines may be longer than SMTP allows.
fn message(s: &Smtp, subject: &str, body: &str) -> String {
    let clean = |x: &str| x.replace(['\r', '\n'], " ");
    let edge = format!("tc-{}", crate::store::random_secret(24));
    let part = |kind: &str, text: &str| {
        let coded = base64(text.replace('\n', "\r\n").as_bytes());
        let lines: Vec<&str> = coded.as_bytes().chunks(76).map(|c| std::str::from_utf8(c).unwrap_or_default()).collect();
        format!("--{edge}\r\nContent-Type: text/{kind}; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n", lines.join("\r\n"))
    };
    let date = crate::report::mail_date().map(|d| format!("Date: {d}\r\n")).unwrap_or_default();
    format!("From: Techomato Cloud <{}>\r\nTo: {}\r\nSubject: {}\r\n{date}MIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"{edge}\"\r\n\r\n{}{}--{edge}--\r\n",
        clean(&s.from), clean(&s.to), header(subject),
        part("plain", &format!("{body}\n\n-- \n{}\n", crate::report::FOOTER)), part("html", &crate::report::html(body)))
}

/// Sends an email through curl's SMTP support.
pub async fn send_mail(s: &Smtp, subject: &str, body: &str) -> Result<(), String> {
    if s.url.is_empty() || s.to.is_empty() { return Err("email is not configured".into()); }
    let msg = message(s, subject, body);
    // the password goes in a private per-call config file (argv is visible to every user); the message on stdin
    let q = |x: &str| x.replace('\\', "\\\\").replace('"', "\\\"");
    let conf = data_dir().join(format!("mail-{}.conf", crate::store::random_secret(12)));
    let user = if s.username.is_empty() { String::new() } else { format!("user = \"{}:{}\"\n", q(&s.username), q(&s.password)) };
    crate::store::write_private(&conf, user.as_bytes()).map_err(|e| e.to_string())?;
    let c = conf.to_string_lossy().into_owned();
    let mut base = vec!["-sS", "--ssl-reqd", "--max-time", "30", "-K", &c, "--url", &s.url, "--mail-from", &s.from, "--upload-file", "-"];
    for rcpt in s.to.split(',').map(str::trim).filter(|r| !r.is_empty()) { base.extend(["--mail-rcpt", rcpt]); }
    // curl picks CRAM-MD5 when offered, which some providers (Brevo) advertise but refuse for SMTP keys,
    // so try LOGIN first (nearly every provider has it; safe inside the required TLS) and curl's own choice
    // only on "login denied" (exit 67): a wrong password costs two refused logins, not more
    let mut r = Err(String::new());
    for mech in [Some("AUTH=LOGIN"), None] {
        let mut args = base.clone();
        if let Some(m) = mech { args.extend(["--login-options", m]); }
        r = curl_mail(&args, &msg).await;
        if !matches!(&r, Err(e) if e.contains("(67)")) || s.username.is_empty() { break; }
    }
    let _ = std::fs::remove_file(&conf);
    r
}

async fn curl_mail(args: &[&str], msg: &str) -> Result<(), String> {
    let mut child = crate::cmd::command("curl", args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("curl: no stdin")?;
    tokio::io::AsyncWriteExt::write_all(&mut stdin, msg.as_bytes()).await.map_err(|e| e.to_string())?;
    drop(stdin);
    let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

pub async fn get_smtp(State(s): State<Store>) -> Json<Value> {
    let mut v = json!(s.lock().await.smtp);
    if v["password"].as_str().is_some_and(|p| !p.is_empty()) { v["password"] = json!("••••••••"); }
    Json(v)
}

pub async fn set_smtp(State(s): State<Store>, Json(mut b): Json<Smtp>) -> ApiResult<Json<Value>> {
    // pasted keys often carry a trailing space or newline, which the server rejects as a failed login
    for x in [&mut b.url, &mut b.username, &mut b.password, &mut b.from, &mut b.to] { *x = x.trim().to_string(); }
    if !b.url.is_empty() && !(b.url.starts_with("smtp://") || b.url.starts_with("smtps://")) { return Err(bad("URL must start with smtp:// or smtps://")); }
    if [&b.from, &b.to, &b.username].iter().any(|x| x.starts_with('-')) { return Err(bad("invalid value")); }
    let prev = s.lock().await.smtp.clone();
    if b.password == "••••••••" { b.password = prev.password; }
    s.update(|d| d.smtp = b.clone()).await.map_err(err)?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn test_smtp(State(s): State<Store>) -> ApiResult<Json<Value>> {
    let smtp = s.lock().await.smtp.clone();
    let (subject, body) = crate::report::mail(&s, "SUCCESS", "Test email", &[("Sent to", smtp.to.clone())], &crate::report::section("Summary", "Email notifications are working.")).await;
    send_mail(&smtp, &subject, &body).await.map_err(err)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- File manager (admins only, enforced in auth) ----------

#[derive(Deserialize)]
pub struct PathQ { path: String }

fn abs(p: &str) -> ApiResult<std::path::PathBuf> {
    let path = std::path::PathBuf::from(p);
    if !p.starts_with('/') || p.split(['/', '\\']).any(|c| c == "..") { return Err(bad("absolute path without .. required")); }
    Ok(path)
}

pub async fn list_dir(Query(q): Query<PathQ>) -> ApiResult<Json<Value>> {
    let path = abs(&q.path)?;
    let mut entries: Vec<Value> = std::fs::read_dir(&path).map_err(|e| bad(e.to_string()))?.filter_map(|e| e.ok()).map(|e| {
        let m = e.metadata().ok();
        json!({
            "name": e.file_name().to_string_lossy(),
            "dir": m.as_ref().is_some_and(|m| m.is_dir()),
            "size": m.as_ref().map(|m| m.len()),
            "modified": m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()),
        })
    }).collect();
    entries.sort_by(|a, b| b["dir"].as_bool().cmp(&a["dir"].as_bool()).then(a["name"].as_str().cmp(&b["name"].as_str())));
    Ok(Json(json!({ "path": path, "entries": entries })))
}

pub async fn read_file(Query(q): Query<PathQ>) -> ApiResult<String> {
    let path = abs(&q.path)?;
    let meta = std::fs::metadata(&path).map_err(|e| bad(e.to_string()))?;
    if meta.len() > 2 * 1024 * 1024 { return Err(bad("file is larger than 2 MB; open it in a terminal")); }
    let bytes = std::fs::read(&path).map_err(|e| bad(e.to_string()))?;
    String::from_utf8(bytes).map_err(|_| bad("binary file"))
}

/// Replaces a file in one step (temp file, then rename), so a power cut leaves the old or the new
/// content, never an empty /etc/fstab. Keeps the file's permissions and owner; writes through symlinks.
fn save_file(path: &std::path::Path, content: &str) -> std::io::Result<()> {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = path.file_name().ok_or_else(|| std::io::Error::other("not a file"))?.to_string_lossy().into_owned();
    let tmp = path.with_file_name(format!(".{name}.techomato-save"));
    #[cfg(unix)]
    let old = std::fs::metadata(&path).ok();
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600); // private until it has the old file's permissions
    let saved = (|| {
        let mut f = o.open(&tmp)?;
        std::io::Write::write_all(&mut f, content.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            match &old {
                Some(m) => { std::os::unix::fs::fchown(&f, Some(m.uid()), Some(m.gid()))?; f.set_permissions(m.permissions())? }
                None => f.set_permissions(std::fs::Permissions::from_mode(0o644))?, // what a plain write gave new files
            }
        }
        f.sync_all()?;
        std::fs::rename(&tmp, &path)
    })();
    if saved.is_err() { let _ = std::fs::remove_file(&tmp); }
    saved
}

pub async fn file_op(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let path = abs(b["path"].as_str().unwrap_or_default())?;
    if path.parent().is_none() { return Err(bad("refusing to change /")); }
    let r = match b["op"].as_str().unwrap_or_default() {
        "write" => save_file(&path, b["content"].as_str().unwrap_or_default()),
        "mkdir" => std::fs::create_dir_all(&path),
        "rename" => std::fs::rename(&path, abs(b["to"].as_str().unwrap_or_default())?),
        "delete" => if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) },
        _ => return Err(bad("unknown operation")),
    };
    r.map_err(|e| bad(e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn saving_replaces_the_file_whole() {
        let dir = std::env::temp_dir().join(format!("tc-save-{}", crate::store::random_secret(8)));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("fstab");
        super::save_file(&f, "new file").unwrap();
        super::save_file(&f, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "second");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1); // no temp file left behind
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o640)).unwrap();
            std::os::unix::fs::symlink(&f, dir.join("link")).unwrap();
            super::save_file(&dir.join("link"), "via link").unwrap();
            assert_eq!(std::fs::read_to_string(&f).unwrap(), "via link");
            assert!(std::fs::symlink_metadata(dir.join("link")).unwrap().file_type().is_symlink());
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o640);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn paths() {
        assert!(super::abs("/etc/hosts").is_ok());
        assert!(super::abs("etc").is_err() && super::abs("/srv/../etc").is_err());
    }
}

#[cfg(test)]
mod mail_tests {
    #[test]
    fn encoding() {
        use super::{base64, header, message};
        assert_eq!([base64(b""), base64(b"a"), base64(b"ab"), base64(b"abc"), base64(b"hello")], ["", "YQ==", "YWI=", "YWJj", "aGVsbG8="]);
        assert_eq!(header("plain\r\nBcc: x@y.z"), "plain  Bcc: x@y.z");
        assert!(header(&"é".repeat(60)).split("\r\n ").all(|w| w.starts_with("=?UTF-8?B?") && w.len() <= 75));
        let m = message(&super::Smtp { from: "a@x.com".into(), to: "b@x.com".into(), ..Default::default() }, "Hi", &"x".repeat(5000));
        assert!(m.contains("multipart/alternative") && m.contains("text/html") && m.lines().all(|l| l.len() < 998));
    }

    #[test]
    fn recipients() {
        use super::valid_recipients as ok;
        assert!(ok("") && ok("a@x.com") && ok("a@x.com, b@y.org,"));
        assert!(!ok("a@x.com b@y.org") && !ok("nobody") && !ok("-o@x.com") && !ok("a@x.com\r\nBcc: b@y.org"));
    }
}
