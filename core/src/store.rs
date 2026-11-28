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

#[derive(Serialize, Deserialize, Default)]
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
        let data = std::fs::read(data_dir().join("state.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Store(Arc::new(Mutex::new(data)))
    }

    pub async fn lock(&self) -> tokio::sync::MutexGuard<'_, Data> {
        self.0.lock().await
    }

    /// Mutates under the lock and persists before releasing it.
    pub async fn update<R>(&self, f: impl FnOnce(&mut Data) -> R) -> std::io::Result<R> {
        let mut d = self.0.lock().await;
        let r = f(&mut d);
        write_private(&data_dir().join("state.json"), &serde_json::to_vec_pretty(&*d)?)?;
        Ok(r)
    }
}

/// Writes via a temp file + rename so a crash never leaves a half-written file; 0600 because it holds secrets.
pub fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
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
