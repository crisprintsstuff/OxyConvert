//! API service discovery file management across the OxyLabs suite.

use crate::api::types::DiscoveryInfo;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Returns the standard path to the OxyLabs discovery file.
pub fn discovery_file_path() -> PathBuf {
    if let Some(mut dir) = dirs::data_local_dir() {
        dir.push("OxyLabs");
        dir.push("oxyconvert-api.json");
        dir
    } else {
        PathBuf::from(".oxyconvert-api.json")
    }
}

/// Write discovery file to disk so other suite apps (OxyLauncher, OxyBrush, etc.) can discover this instance.
pub fn write_discovery(endpoint: &str, port: u16, token: Option<&str>) -> Result<PathBuf, String> {
    let path = discovery_file_path();
    if !path.is_absolute() {
        return Err("No user application data directory for API discovery".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create dir {}: {e}", parent.display()))?;
    }

    let started_at_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let info = DiscoveryInfo {
        app: "OxyConvert".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        endpoint: endpoint.to_string(),
        port,
        token: token.map(|s| s.to_string()),
        pid: std::process::id(),
        started_at_secs,
    };

    let json = serde_json::to_string_pretty(&info)
        .map_err(|e| format!("failed to serialize discovery info: {e}"))?;

    let _lock = lock_discovery(&path)
        .map_err(|e| format!("failed to lock discovery file {}: {e}", path.display()))?;
    write_private(&path, json.as_bytes())
        .map_err(|e| format!("failed to write discovery file {}: {e}", path.display()))?;
    log::info!("Wrote OxyConvert API discovery file to {}", path.display());
    Ok(path)
}

/// Read the current discovery file if an active OxyConvert instance is running.
pub fn read_discovery() -> Result<DiscoveryInfo, String> {
    let path = discovery_file_path();
    if !path.exists() {
        return Err(format!(
            "no active OxyConvert discovery file found at {}",
            path.display()
        ));
    }

    read_at(&path)
}

fn read_at(path: &Path) -> Result<DiscoveryInfo, String> {
    let data = fs::read_to_string(path)
        .map_err(|e| format!("failed to read discovery file {}: {e}", path.display()))?;

    serde_json::from_str::<DiscoveryInfo>(&data)
        .map_err(|e| format!("failed to parse discovery file: {e}"))
}

/// Explicitly clear any discovery file in the current user directory.
pub fn remove_discovery() {
    let path = discovery_file_path();
    remove_if(&path, || true);
}

pub(crate) fn remove_session_discovery(path: &Path, endpoint: &str, token: Option<&str>) {
    remove_if(path, || {
        read_at(path).is_ok_and(|info| {
            info.pid == std::process::id()
                && info.endpoint == endpoint
                && info.token.as_deref() == token
        })
    });
}

fn remove_if(path: &Path, owns_file: impl FnOnce() -> bool) {
    if !path.is_absolute() || !path.exists() {
        return;
    }
    let result = lock_discovery(path).and_then(|_lock| {
        if owns_file() && path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    });
    if let Err(error) = result {
        log::warn!(
            "Could not remove discovery file {}: {error}",
            path.display()
        );
    }
}

fn lock_discovery(path: &Path) -> io::Result<File> {
    // Keep the lock file in place so processes always lock the same file.
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("{}.{}.tmp", std::process::id(), seq));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp)?;
    let result = file.write_all(contents).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
