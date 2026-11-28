use serde_json::Value;
use std::io::{Read, Write};
use std::process::Command;

/// Sends one HTTP/1.1 request to Core over a stream that is closed after the response.
fn http(mut s: impl Read + Write, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let body = body.map(|b| b.to_string()).unwrap_or_default();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: core\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&buf);
    let (head, payload) = text.split_once("\r\n\r\n").ok_or("malformed response from Core")?;
    let status: u16 = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(payload.to_string());
    }
    Ok(serde_json::from_str(payload).unwrap_or_else(|_| Value::String(payload.to_string())))
}

#[cfg(unix)]
fn connect() -> Result<std::os::unix::net::UnixStream, String> {
    let path = std::env::var("TECHOMATO_SOCKET").unwrap_or_else(|_| "/run/techomato/core.sock".into());
    std::os::unix::net::UnixStream::connect(&path).map_err(|e| format!("Cannot reach Techomato Core at {path}: {e}"))
}

#[cfg(not(unix))]
fn connect() -> Result<std::net::TcpStream, String> {
    let addr = std::env::var("TECHOMATO_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    std::net::TcpStream::connect(&addr).map_err(|e| format!("Cannot reach Techomato Core at {addr}: {e}"))
}

#[tauri::command]
async fn core(method: String, path: String, body: Option<Value>) -> Result<Value, String> {
    if !path.starts_with("/api/") || path.contains(char::is_whitespace) {
        return Err("invalid path".into());
    }
    tauri::async_runtime::spawn_blocking(move || http(connect()?, &method, &path, body.as_ref()))
        .await
        .map_err(|e| e.to_string())?
}

/// Same rule Core uses: must start alphanumeric so it can't be read as a flag.
fn valid_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.@:/-".contains(c))
}

/// Opens a native terminal window running `args` (or a plain shell when empty).
#[tauri::command]
fn open_terminal(kind: String, target: Option<String>, engine: Option<String>) -> Result<(), String> {
    let t = target.unwrap_or_default();
    if !t.is_empty() && !valid_name(&t) {
        return Err("invalid name".into());
    }
    let engine = match engine.as_deref() { Some("podman") => "podman", _ => "docker" };
    let cmd: Vec<&str> = match kind.as_str() {
        "host" => vec![],
        "container" => vec![engine, "exec", "-it", &t, "sh", "-c", "command -v bash >/dev/null && exec bash || exec sh"],
        "vm-console" => return spawn("virt-viewer", &["--connect", "qemu:///system", "--wait", &t]),
        _ => return Err("unknown terminal kind".into()),
    };
    let mut args = vec!["--"];
    args.extend(cmd.iter());
    spawn("gnome-terminal", if args.len() > 1 { &args } else { &[] })
        .or_else(|_| {
            let mut a = vec!["-e"];
            a.extend(cmd.iter());
            spawn("x-terminal-emulator", if a.len() > 1 { &a } else { &[] })
        })
}

fn spawn(program: &str, args: &[&str]) -> Result<(), String> {
    Command::new(program).args(args).spawn().map(|_| ()).map_err(|e| format!("{program}: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![core, open_terminal])
        .run(tauri::generate_context!())
        .expect("error while running Techomato Cloud");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// In-memory stream: reads the canned response, swallows writes.
    struct Fake(Cursor<Vec<u8>>);
    impl Read for Fake { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.0.read(b) } }
    impl Write for Fake {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { Ok(b.len()) }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    fn fake(s: &str) -> Fake { Fake(Cursor::new(s.as_bytes().to_vec())) }

    #[test]
    fn parses_responses() {
        let ok = http(fake("HTTP/1.1 200 OK\r\ncontent-length: 11\r\n\r\n{\"a\":true}"), "GET", "/api/x", None);
        assert_eq!(ok.unwrap()["a"], true);
        let err = http(fake("HTTP/1.1 400 Bad Request\r\n\r\ninvalid name: -rf"), "GET", "/api/x", None);
        assert_eq!(err.unwrap_err(), "invalid name: -rf");
        let text = http(fake("HTTP/1.1 200 OK\r\n\r\nplain logs"), "GET", "/api/x", None);
        assert_eq!(text.unwrap(), "plain logs");
        assert!(!valid_name("-x") && valid_name("web-1"));
    }
}
