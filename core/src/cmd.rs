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

/// Runs a program directly (no shell) and returns stdout, or a 500 with stderr.
pub async fn run(program: &str, args: &[&str]) -> ApiResult<String> {
    let out = Command::new(program).args(args).output().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, format!("{program} is not available: {e}"))
    })?;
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
}
