//! The details an alert email carries: what failed, why, container state and the last log lines.
use crate::apps::App;
use crate::scheduler::Task;
use crate::store::{Store, data_dir};

const LOG_LINES: usize = 60;
pub const MASK: &str = "••••••";

/// stdout and stderr together (apps log to both); a missing program explains itself in the text.
async fn output(program: &str, args: &[&str]) -> String {
    match crate::cmd::command(program, args).output().await {
        Ok(o) => format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
        Err(e) => format!("{program} is not available: {e}"),
    }
}

fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

fn section(title: &str, text: &str) -> String {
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

async fn container(name: &str) -> String {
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
    let mut out = format!("\n\n{}", about(a)) + &section("Containers", if list.trim().is_empty() { "none: the app has no containers" } else { &list });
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
        "alert-disk" => section("Disks", &output("df", &["-h", "-x", "tmpfs", "-x", "devtmpfs", "-x", "overlay"]).await) + &section("Docker disk use", &output("docker", &["system", "df"]).await),
        _ => String::new(),
    }
}

fn head(subject: &str, reason: &str) -> String {
    format!("{subject}\n\nServer: {}\nReason: {}", sysinfo::System::host_name().unwrap_or_default(), reason.trim())
}

/// Email body for a task's alert; `ok` (a recovery) needs no logs.
pub async fn task(store: &Store, t: &Task, subject: &str, reason: &str, ok: bool) -> String {
    let mut out = format!("{}\nTask: {} ({})", head(subject, reason), t.name, t.kind);
    if !t.target.is_empty() { out += &format!("\nTarget: {}", t.target); }
    if !t.url.is_empty() { out += &format!("\nAddress: {}", t.url); }
    if !ok { out += &details(store, t).await; }
    clean(&out, &secrets(store).await)
}

/// Email body for a failed deploy. The deploy log already holds the new containers' own output.
pub async fn deploy_failed(store: &Store, a: &App, id: &str, reason: &str) -> String {
    let out = format!("{}\n{}\nThe previous version, if there was one, keeps running.{}", head(&format!("Deploy of {} failed", a.name), reason), about(a), deploy_log(&a.name, id));
    clean(&out, &secrets(store).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_carry_no_secrets() {
        let t = clean("\x1b[31mfail\x1b[0m db=hunter2pass\r\ncloning https://ghp_abc@github.com/a/b.git and postgres://u:p@w@db:5432/x\nplain http://x.io/@me", &["hunter2pass".into()]);
        assert_eq!(t, "fail db=••••••\ncloning https://••••••@github.com/a/b.git and postgres://••••••@db:5432/x\nplain http://x.io/@me");
        assert!(is_secret("API_KEY", "abcd") && is_secret("X", "0123456789abcdef") && !is_secret("NODE_ENV", "production"));
        assert_eq!(host("https://App.example.com:8443/health"), "App.example.com");
        assert_eq!(tail("a\nb\nc\n", 2), "b\nc");
    }
}
