//! The details an alert email carries: what failed, why, container state and the last log lines.
use crate::apps::App;
use crate::scheduler::Task;
use crate::store::{Store, data_dir};

const LOG_LINES: usize = 60;
pub const MASK: &str = "••••••";

/// stdout and stderr together (apps log to both); a missing program explains itself in the text.
/// Stops after 30 seconds: a stuck network drive or Docker must not keep the alert from being sent.
async fn output(program: &str, args: &[&str]) -> String {
    let mut c = crate::cmd::command(program, args);
    c.kill_on_drop(true);
    match tokio::time::timeout(std::time::Duration::from_secs(30), c.output()).await {
        Ok(Ok(o)) => format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
        Ok(Err(e)) => format!("{program} is not available: {e}"),
        Err(_) => format!("{program} did not answer within 30 seconds"),
    }
}

fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

pub fn section(title: &str, text: &str) -> String {
    if text.trim().is_empty() { String::new() } else { format!("\n\n--- {title} ---\n{}", text.trim_end()) }
}

/// Hides what follows `?`: links often carry their access token there.
pub fn mask_query(url: &str) -> String {
    match url.split_once('?') { Some((u, _)) => format!("{u}?{MASK}"), None => url.to_string() }
}

/// One address with its login and query hidden.
pub fn mask_url(url: &str) -> String { mask_query(&mask_url_logins(url)) }

/// Removes terminal colour codes.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut it = text.chars();
    while let Some(c) = it.next() {
        if c == '\x1b' { for c in it.by_ref() { if c.is_ascii_alphabetic() { break; } } } else { out.push(c); }
    }
    out
}

/// `scheme://user:token@host` loses everything before the `@`.
pub fn mask_url_logins(line: &str) -> String {
    let mut parts = line.split("://");
    let mut out = parts.next().unwrap_or_default().to_string();
    for p in parts {
        let end = p.find(|c: char| c.is_whitespace() || "/\"'`".contains(c)).unwrap_or(p.len());
        out.push_str("://");
        match p[..end].rfind('@') {
            Some(at) => { out.push_str(MASK); out.push_str(&p[at..]); }
            None => out.push_str(p),
        }
    }
    out
}

/// Makes log text safe to email: no colour codes or control characters, known secrets and URL logins
/// masked, and lines short enough for SMTP.
// shortcut: masks only secrets Techomato knows (app variables, database and SMTP passwords) and URL logins;
// anything else an app prints is sent as it is
fn clean(text: &str, secrets: &[String]) -> String {
    let mut t = plain(text);
    for s in secrets { t = t.replace(s.as_str(), MASK); }
    t.lines().map(|l| mask_url_logins(l).chars().filter(|c| *c == '\t' || !c.is_control()).take(400).collect::<String>())
        .collect::<Vec<_>>().join("\n")
}

/// Variables whose name or length says they are secret; short plain settings (NODE_ENV, PORT) stay readable.
fn is_secret(key: &str, value: &str) -> bool {
    let k = key.to_ascii_uppercase();
    let named = ["KEY", "SECRET", "TOKEN", "PASS", "PWD", "AUTH", "DSN", "URL", "PRIVATE", "CREDENTIAL"].iter().any(|n| k.contains(n));
    (named && value.len() >= 4) || value.len() >= 16
}

async fn secrets(store: &Store) -> Vec<String> {
    let d = store.lock().await;
    let mut v: Vec<String> = d.apps.values().flat_map(|a| a.env.iter().chain(&a.build_env).filter(|(k, x)| is_secret(k, x)).map(|(_, x)| x.clone())).collect();
    v.extend(d.databases.values().map(|x| x.password.clone()).chain([d.smtp.password.clone()]).filter(|x| x.len() >= 4));
    v.sort_by_key(|x| std::cmp::Reverse(x.len())); // longest first, so a secret inside another doesn't leave half behind
    v
}

pub async fn container(name: &str) -> String {
    let state = output("docker", &["inspect", "-f",
        "status {{.State.Status}}, exit code {{.State.ExitCode}}, out of memory: {{.State.OOMKilled}}, restarts {{.RestartCount}} {{.State.Error}}", name]).await;
    section(&format!("Container {name}"), &state) + &section(&format!("Last log lines of {name}"), &tail(&output("docker", &["logs", "--timestamps", "--tail", "60", name]).await, LOG_LINES))
}

fn about(a: &App) -> String {
    let source = match a.source.as_str() { "git" => format!("{} (branch {})", a.repo, a.branch), "image" => a.image.clone(), _ => a.path.clone() };
    format!("App: {} ({})\nSource: {source}\nDomains: {}\nPort: {}", a.name, a.environment,
        if a.domains.is_empty() { "none".into() } else { a.domains.join(", ") }, a.port)
}

fn deploy_log(app: &str, id: &str) -> String {
    let text = std::fs::read_to_string(data_dir().join("deploys").join(app).join(format!("{id}.log"))).unwrap_or_default();
    section(&format!("Deploy log {id} (last lines)"), &tail(&text, 80))
}

/// The app, its containers (stopped ones first, at most 3) and a failed last deploy.
async fn app(a: &App) -> String {
    let list = output("docker", &["ps", "-a", "--filter", &format!("label=techomato.app={}", a.name), "--format", "{{.Names}}\t{{.Status}}"]).await;
    let mut rows: Vec<&str> = list.lines().collect();
    rows.sort_by_key(|r| r.split('\t').nth(1).is_some_and(|s| s.starts_with("Up")));
    let mut out = section("Application", &about(a)) + &section("Containers", if list.trim().is_empty() { "none: the app has no containers" } else { &list });
    for r in rows.iter().filter(|r| r.contains('\t')).take(3) { out += &container(r.split('\t').next().unwrap_or_default()).await; }
    if let Some(d) = a.deploys.last().filter(|d| d.status == "failed") { out += &deploy_log(&a.name, &d.id); }
    out
}

fn host(url: &str) -> &str { url.split("://").nth(1).unwrap_or(url).split(['/', ':', '?']).next().unwrap_or_default() }

async fn details(store: &Store, t: &Task) -> String {
    let target = t.target.as_str();
    let found = {
        let d = store.lock().await;
        match t.kind.as_str() {
            "uptime" => d.apps.values().find(|a| a.domains.iter().any(|x| x.eq_ignore_ascii_case(host(&t.url)))).cloned(),
            _ => d.apps.get(target).cloned(),
        }
    };
    let journal = |unit: &'static str| async move { section(&format!("Log of {unit}"), &tail(&output("journalctl", &["-u", unit, "-n", "60", "--no-pager"]).await, LOG_LINES)) };
    let processes = |by: &'static str| async move { section("Busiest processes", &output("ps", &["-eo", "pid,user,%cpu,%mem,comm", by]).await.lines().take(11).collect::<Vec<_>>().join("\n")) };
    let usage = || async { section("Containers", &output("docker", &["stats", "--no-stream", "--format", "table {{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}"]).await) };
    match t.kind.as_str() {
        "app-deploy" | "app-restart" | "uptime" => match found { Some(a) => app(&a).await, None => String::new() },
        "container-restart" => container(target).await,
        "db-backup" => container(&format!("tc-db-{target}")).await,
        "vm-start" | "vm-stop" => section("Virtual machine", &output("virsh", &["-c", "qemu:///system", "dominfo", target]).await),
        "system-update" => journal("techomato-os-update").await,
        "techomato-update" => journal("techomato-update").await,
        "alert-cpu" => processes("--sort=-%cpu").await + &usage().await,
        "alert-memory" => processes("--sort=-%mem").await + &usage().await,
        "alert-disk" => section("Disks", &output("df", &["-hl", "-x", "tmpfs", "-x", "devtmpfs", "-x", "overlay"]).await) + &section("Docker disk use", &output("docker", &["system", "df"]).await),
        _ => String::new(),
    }
}

/// State and latest logs of what a failed change was about (`resource` as in its address).
pub async fn of(store: &Store, resource: &str, name: &str) -> String {
    if !crate::cmd::valid_name(name) { return String::new(); }
    let kind = match resource {
        "apps" => "app-restart", "containers" => "container-restart", "databases" => "db-backup", "vms" => "vm-start",
        "compose" | "catalog" => {
            let file = crate::containers::compose_dir(name).join("compose.yaml");
            if !file.exists() { return String::new(); }
            let log = output("docker", &["compose", "-p", name, "-f", &file.to_string_lossy(), "logs", "--no-color", "--timestamps", "--tail", "60"]).await;
            return section(&format!("Last log lines of {name}"), &tail(&log, LOG_LINES));
        }
        _ => return String::new(),
    };
    details(store, &Task { kind: kind.into(), target: name.into(), ..Default::default() }).await
}

// ---------- Layout: every email reads the same way ----------

fn date(format: &str) -> Option<String> {
    let o = std::process::Command::new("date").arg(format).env("LC_ALL", "C").output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// The server's own clock and time zone.
fn timestamp() -> String { date("+%d %b %Y, %H:%M:%S %Z").unwrap_or_else(|| format!("{} (Unix time)", crate::store::now())) }

/// For the mail's Date header.
pub fn mail_date() -> Option<String> { date("+%a, %d %b %Y %H:%M:%S %z") }

/// A title, a list of facts (status, server and time first; empty ones left out), then titled blocks from `section`.
fn layout(status: &str, title: &str, fields: &[(&str, String)], blocks: &str) -> (String, String) {
    let server = sysinfo::System::host_name().unwrap_or_default();
    let mut body = format!("{title}\n\nStatus: {status}\nServer: {server}\nTime: {}", timestamp());
    for (k, v) in fields.iter().filter(|(_, v)| !v.trim().is_empty()) { body += &format!("\n{k}: {}", v.trim().replace(['\r', '\n'], " ")); }
    body += blocks;
    (format!("[Techomato Cloud] {status}: {title}"), body)
}

/// Subject and text of an email, with known secrets masked in both.
pub async fn mail(store: &Store, status: &str, title: &str, fields: &[(&str, String)], blocks: &str) -> (String, String) {
    let (subject, body) = layout(status, title, fields, blocks);
    let secrets = secrets(store).await;
    (clean(&subject, &secrets), clean(&body, &secrets))
}

pub const FOOTER: &str = "Sent automatically by Techomato Cloud. To change which emails you get, open System → Email alerts.";

fn escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

/// The HTML version of a `layout` text. Styles are inline: mail programs drop style sheets.
pub fn html(body: &str) -> String {
    let mut lines = body.lines();
    let title = escape(lines.next().unwrap_or_default());
    let (mut rows, mut blocks, mut open, mut color) = (String::new(), String::new(), false, "#2563eb");
    for l in lines {
        if let Some(name) = l.strip_prefix("--- ").and_then(|x| x.strip_suffix(" ---")) {
            if open { blocks += "</pre>"; }
            blocks += &format!(r#"<h3 style="font-size:14px;margin:20px 0 6px">{}</h3><pre style="background:#f4f4f5;border:1px solid #e4e4e7;border-radius:6px;padding:12px;font:12px/1.5 Consolas,monospace;white-space:pre-wrap;word-break:break-word;margin:0">"#, escape(name));
            open = true;
        } else if open {
            blocks += &escape(l);
            blocks.push('\n');
        } else if let Some((k, v)) = l.split_once(": ") {
            if k == "Status" { color = match v { "SUCCESS" | "RECOVERED" => "#15803d", "FAILED" | "DOWN" => "#b91c1c", "ALERT" => "#b45309", _ => "#2563eb" }; }
            rows += &format!(r#"<tr><td style="padding:6px 16px 6px 0;color:#71717a;white-space:nowrap;vertical-align:top">{}</td><td style="padding:6px 0;word-break:break-word">{}</td></tr>"#, escape(k), escape(v));
        }
    }
    if open { blocks += "</pre>"; }
    format!(r#"<!DOCTYPE html><html><head><meta charset="utf-8"></head><body style="margin:0;padding:24px;background:#fafafa;font:14px/1.5 Segoe UI,Arial,sans-serif;color:#18181b"><div style="max-width:680px;margin:0 auto;background:#ffffff;border:1px solid #e4e4e7;border-radius:10px;overflow:hidden"><div style="background:{color};color:#ffffff;padding:16px 24px"><div style="font-size:12px;opacity:.85">Techomato Cloud</div><div style="font-size:18px;font-weight:600">{title}</div></div><div style="padding:16px 24px 24px"><table style="border-collapse:collapse;font-size:14px">{rows}</table>{blocks}</div><div style="padding:12px 24px;border-top:1px solid #e4e4e7;color:#71717a;font-size:12px">{FOOTER}</div></div></body></html>"#)
}

// ---------- Jobs and deploys ----------

fn job_type(kind: &str) -> &str {
    match kind {
        "backup" => "Server backup", "db-backup" => "Database backup", "app-deploy" => "App redeploy", "app-restart" => "App restart",
        "container-restart" => "Container restart", "vm-start" => "Start virtual machine", "vm-stop" => "Stop virtual machine",
        "system-update" => "Ubuntu package upgrade", "techomato-update" => "Techomato update", "uptime" => "Uptime check",
        "alert-cpu" => "CPU alert", "alert-memory" => "Memory alert", "alert-disk" => "Disk space alert", k => k,
    }
}

fn job_fields(t: &Task) -> Vec<(&'static str, String)> {
    let target = if t.kind.starts_with("app-") { "App name" } else { "Target" };
    vec![
        ("Job name", t.name.clone()), ("Job type", job_type(&t.kind).into()), (target, t.target.clone()), ("Address", mask_url(&t.url)),
        ("Schedule", if t.enabled && t.every_minutes > 0 { format!("every {} minutes", t.every_minutes) } else { "run by hand".into() }),
    ]
}

/// A job that failed, a check that raised an alert, or (`ok`) a check that recovered; only the last needs no logs.
pub async fn task(store: &Store, t: &Task, reason: &str, ok: bool) -> (String, String) {
    let status = match t.kind.as_str() { _ if ok => "RECOVERED", "uptime" => "DOWN", k if k.starts_with("alert-") => "ALERT", _ => "FAILED" };
    let mut blocks = section(if ok { "Summary" } else { "Error" }, reason);
    if !ok { blocks += &details(store, t).await; }
    mail(store, status, &format!("Job {}", t.name), &job_fields(t), &blocks).await
}

pub async fn task_done(store: &Store, t: &Task, out: &str) -> (String, String) {
    mail(store, "SUCCESS", &format!("Job {}", t.name), &job_fields(t), &section("Output", &tail(out, LOG_LINES))).await
}

/// A finished deploy. The deploy log already holds the new containers' own output.
pub async fn deploy(store: &Store, a: &App, id: &str, commit: Option<&str>, result: Result<(), &str>) -> (String, String) {
    let source = match a.source.as_str() { "git" => format!("{} (branch {})", a.repo, a.branch), "image" => a.image.clone(), _ => mask_query(&a.path) };
    let took = id.parse::<u64>().map(|start| crate::store::now().saturating_sub(start)).map(|s| format!("{} min {} s", s / 60, s % 60)).unwrap_or_default();
    let fields = [
        ("App name", a.name.clone()), ("Environment", a.environment.clone()),
        ("Triggered by", a.deploys.iter().find(|d| d.id == id).map(|d| d.reason.clone()).unwrap_or_default()),
        ("Deploy ID", id.to_string()), ("Commit", commit.unwrap_or_default().to_string()), ("Source", source),
        ("Domains", a.domains.join(", ")), ("Port", a.port.to_string()), ("Duration", took),
    ];
    let (status, blocks) = match result {
        Ok(()) => ("SUCCESS", section("Summary", "The new version is live and receiving traffic.")),
        Err(e) => ("FAILED", section("Error", e) + &section("Effect", "The previous version, if there was one, keeps running.") + &deploy_log(&a.name, id)),
    };
    mail(store, status, &format!("Deploy of {}", a.name), &fields, &blocks).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_are_laid_out() {
        let (subject, body) = layout("FAILED", "Deploy of web", &[("App name", "web".into()), ("Commit", String::new())], &section("Error", "exit <1>"));
        assert_eq!(subject, "[Techomato Cloud] FAILED: Deploy of web");
        assert!(body.starts_with("Deploy of web\n\nStatus: FAILED\nServer: ") && body.contains("\nTime: ") && body.contains("\nApp name: web\n\n--- Error ---\nexit <1>") && !body.contains("Commit"));
        let page = html(&body);
        assert!(page.contains("#b91c1c") && page.contains(">App name</td>") && page.contains("exit &lt;1&gt;\n</pre>") && !page.contains("<1>"));
    }

    #[test]
    fn emails_carry_no_secrets() {
        let t = clean("\x1b[31mfail\x1b[0m db=hunter2pass\r\ncloning https://ghp_abc@github.com/a/b.git and postgres://u:p@w@db:5432/x\nplain http://x.io/@me", &["hunter2pass".into()]);
        assert_eq!(t, "fail db=••••••\ncloning https://••••••@github.com/a/b.git and postgres://••••••@db:5432/x\nplain http://x.io/@me");
        assert!(is_secret("API_KEY", "abcd") && is_secret("X", "0123456789abcdef") && !is_secret("NODE_ENV", "production"));
        assert_eq!(host("https://App.example.com:8443/health"), "App.example.com");
        assert_eq!(tail("a\nb\nc\n", 2), "b\nc");
    }
}
