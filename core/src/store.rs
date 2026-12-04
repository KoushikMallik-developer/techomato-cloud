//! Core's persistent state.
//! shortcut: one root-only JSON file rewritten atomically; move to SQLite/Postgres when multi-server or audit history lands.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

pub fn data_dir() -> PathBuf {
    std::env::var("TECHOMATO_DATA").map(PathBuf::from).unwrap_or_else(|_| {
        if cfg!(unix) { "/var/lib/techomato".into() } else { std::env::temp_dir().join("techomato") }
    })
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Data {
    pub settings: Settings,
    pub apps: BTreeMap<String, crate::apps::App>,
    pub databases: BTreeMap<String, crate::databases::Database>,
    pub backup: crate::backups::BackupConfig,
    pub tasks: Vec<crate::scheduler::Task>,
    pub vpn: crate::network::VpnConfig,
    /// Linux username -> role (admin | operator | viewer).
    pub users: BTreeMap<String, String>,
    pub smtp: crate::ops::Smtp,
    pub load_balancers: BTreeMap<String, crate::lb::LoadBalancer>,
    pub shares: Vec<crate::shares::Share>,
    pub object_storage: crate::shares::ObjectStorage,
    pub api_keys: Vec<crate::auth::ApiKey>,
    /// Linux group -> role, for whole teams.
    pub groups: BTreeMap<String, String>,
    /// username -> base32 TOTP secret (MFA enabled when present).
    pub mfa: BTreeMap<String, String>,
    pub remote_api: bool,
    pub registries: Vec<String>,
    /// forward the public ports on the home router over UPnP
    pub router_ports: bool,
    /// extra ports opened for services Techomato does not manage (e.g. a call server in Compose)
    pub custom_ports: Vec<crate::network::CustomPort>,
    pub dns: crate::dns::DnsConfig,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Settings {
    /// Email Let's Encrypt uses for expiry notices; required before HTTPS certificates are issued.
    pub acme_email: String,
}

#[derive(Clone)]
pub struct Store(Arc<Mutex<Data>>);

impl Store {
    pub fn load() -> Self {
        let data = load_from(&data_dir().join("state.json")).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1)
        });
        Store(Arc::new(Mutex::new(data)))
    }

    pub async fn lock(&self) -> tokio::sync::MutexGuard<'_, Data> {
        self.0.lock().await
    }

    /// Mutates a copy under the lock; the change takes effect only once it is on disk.
    pub async fn update<R>(&self, f: impl FnOnce(&mut Data) -> R) -> std::io::Result<R> {
        let mut d = self.0.lock().await;
        let mut next = d.clone();
        let r = f(&mut next);
        write_private(&data_dir().join("state.json"), &serde_json::to_vec_pretty(&next)?)?;
        *d = next;
        Ok(r)
    }
}

/// A missing file is a fresh install. A file that will not parse is kept (copied to state.json.broken)
/// and Core refuses to start, so it is never overwritten with empty state.
fn load_from(path: &std::path::Path) -> Result<Data, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Data::default()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    serde_json::from_slice(&bytes).map_err(|e| {
        let keep = path.with_extension("json.broken");
        if !keep.exists() { let _ = std::fs::copy(path, &keep); }
        format!("{} is damaged ({e}); a copy is at {}. Fix or restore it, then start Core again.", path.display(), keep.display())
    })
}

/// Folders of dumps, backups and build logs: owner-only, also when an older version created them open.
pub fn private_dir(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes via a temp file + rename so a crash never leaves a half-written file; 0600 because it holds secrets.
pub fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    // created 0600, never briefly world-readable; a leftover temp file may carry old permissions
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(&tmp)?;
    std::io::Write::write_all(&mut f, bytes)?;
    f.sync_all()?; // on disk before it replaces the old file, or a power cut can leave it empty
    drop(f);
    std::fs::rename(tmp, path)
}

pub fn random_secret(len: usize) -> String {
    // 62 symbols; rejection-free modulo bias is negligible for passwords of this length
    let mut buf = vec![0u8; len];
    getrandom::fill(&mut buf).expect("OS randomness unavailable");
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    buf.iter().map(|b| A[*b as usize % A.len()] as char).collect()
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_state_is_kept_not_reset() {
        let dir = std::env::temp_dir().join(format!("tc-store-{}", random_secret(8)));
        let p = dir.join("state.json");
        assert!(load_from(&p).unwrap().apps.is_empty()); // fresh install
        write_private(&p, b"{ not json").unwrap();
        assert!(load_from(&p).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"{ not json");
        assert!(dir.join("state.json.broken").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
