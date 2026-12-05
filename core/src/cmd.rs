use axum::http::StatusCode;
use tokio::process::Command;

pub type ApiError = (StatusCode, String);
pub type ApiResult<T> = Result<T, ApiError>;

/// Names passed to docker/virsh/systemctl. Must start alphanumeric so they can never be read as `--flags`.
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.@:/-".contains(c))
}

pub fn check_name(s: &str) -> ApiResult<()> {
    if valid_name(s) { Ok(()) } else { Err((StatusCode::BAD_REQUEST, format!("invalid name: {s}"))) }
}

/// Variables the docker / podman command itself acts on. Lifted into its environment, an app's or a
/// container's variable would change what Core (root) runs, so these stay ordinary arguments.
pub fn cli_reads(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    ["PATH", "HOME", "TMPDIR", "GODEBUG", "GCONV_PATH", "LOCPATH", "GLIBC_TUNABLES", "NOTIFY_SOCKET", "REGISTRY_AUTH_FILE", "SSL_CERT_FILE", "SSL_CERT_DIR", "STORAGE_DRIVER", "STORAGE_OPTS"].contains(&k.as_str())
        || ["LD_", "DOCKER_", "CONTAINER_", "CONTAINERS_", "XDG_", "BUILDKIT_", "BUILDX_", "COMPOSE_"].iter().any(|p| k.starts_with(p))
        || k.ends_with("_PROXY")
}

/// A command with `-e KEY=value` turned into `-e KEY` plus the value in the child's environment:
/// docker/podman read it from there, and unlike argv, other users cannot see a process's environment.
/// Only env-var-shaped keys are lifted, so `mysql -e "SQL"` passes through untouched; so do keys in `cli_reads`.
pub fn command<S: AsRef<str>>(program: &str, args: &[S]) -> Command {
    let mut c = Command::new(program);
    // Core has no terminal: git must fail instead of waiting for a password or a host-key answer
    c.env("GIT_TERMINAL_PROMPT", "0").env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o StrictHostKeyChecking=accept-new");
    let mut env_next = false;
    for a in args.iter().map(AsRef::as_ref) {
        match a.split_once('=') {
            Some((k, v)) if env_next && !k.is_empty() && !cli_reads(k) && !k.starts_with(|c: char| c.is_ascii_digit()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
                c.arg(k).env(k, v);
            }
            _ => { c.arg(a); }
        }
        env_next = a == "-e" || a == "--env";
    }
    c
}

/// Runs a program directly (no shell) and returns stdout, or a 500 with stderr.
pub async fn run(program: &str, args: &[&str]) -> ApiResult<String> {
    // shortcut: one generous limit for every command (copying a large VM or volume takes hours); set per call if needed
    run_within(std::time::Duration::from_secs(6 * 3600), program, args).await
}

async fn run_within(limit: std::time::Duration, program: &str, args: &[&str]) -> ApiResult<String> {
    let mut c = command(program, args);
    c.kill_on_drop(true);
    // its own task: a closed request must not stop the command half-way, only the time limit may
    let out = tokio::spawn(async move { tokio::time::timeout(limit, c.output()).await }).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(|_| (StatusCode::GATEWAY_TIMEOUT, "the command took too long and was stopped".to_string()))?
        .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, format!("{program} is not available: {e}")))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err((StatusCode::INTERNAL_SERVER_ERROR, if err.is_empty() { format!("{program} failed") } else { err }))
    }
}

#[cfg(test)]
mod tests {
    use super::valid_name;

    #[test]
    fn names() {
        assert!(valid_name("nginx"));
        assert!(valid_name("getty@tty1.service"));
        assert!(valid_name("docker.io/library/nginx:latest"));
        assert!(!valid_name("-rf"));
        assert!(!valid_name("--privileged"));
        assert!(!valid_name("a b"));
        assert!(!valid_name("a;rm"));
        assert!(!valid_name("$(x)"));
        assert!(!valid_name(""));
    }

    #[test]
    fn app_variables_cannot_steer_the_cli() {
        let c = super::command("docker", &["run", "-e", "PATH=/app/bin", "-e", "LD_PRELOAD=/tmp/x.so", "-e", "DOCKER_HOST=tcp://x:1", "-e", "https_proxy=http://x", "-e", "STORAGE_OPTS=x", "-e", "STORAGE_DRIVER=x", "img"]);
        assert!(c.as_std().get_envs().all(|(k, _)| k.to_string_lossy().starts_with("GIT_")));
        assert!(c.as_std().get_args().any(|a| a == "LD_PRELOAD=/tmp/x.so"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_hung_command_is_stopped() {
        let limit = std::time::Duration::from_millis(500);
        assert_eq!(super::run_within(limit, "sleep", &["30"]).await.unwrap_err().0, axum::http::StatusCode::GATEWAY_TIMEOUT);
        assert_eq!(super::run_within(limit, "echo", &["ok"]).await.unwrap(), "ok\n");
    }

    #[test]
    fn env_values_leave_argv() {
        let c = super::command("docker", &["exec", "-e", "MYSQL_PWD=s3cret", "db", "mysql", "-e", "SELECT a=1"]);
        let args: Vec<_> = c.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["exec", "-e", "MYSQL_PWD", "db", "mysql", "-e", "SELECT a=1"]);
        assert!(c.as_std().get_envs().any(|(k, v)| k == "MYSQL_PWD" && v.is_some_and(|v| v == "s3cret")));
    }
}
