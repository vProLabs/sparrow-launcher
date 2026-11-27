use crate::domain::errors::{AppError, AppResult};
use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;

/// Read and parse a JSON file.
///
/// Returns `Ok(None)` only when the file does not exist. IO failures (permission
/// denied, disk error) are returned as `AppError::Io` and must NOT be treated as
/// corruption: doing so would silently replace user data with defaults.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> AppResult<Option<T>> {
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read(path).map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        ))
    })?;
    let value = serde_json::from_slice(&data)
        .map_err(|e| AppError::Config(format!("invalid JSON {}: {e}", path.display())))?;
    Ok(Some(value))
}

/// True when a read failure means the file content is unusable (vs. unreadable).
pub fn is_corrupt(err: &AppError) -> bool {
    matches!(err, AppError::Config(_))
}

/// Write `bytes` to `path` through a sibling temp file and an atomic rename.
///
/// Also used to roll a partially written multi-file save back to its previous
/// on-disk contents, so it must accept arbitrary bytes, not just JSON.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let parent = path.parent().ok_or_else(|| {
        AppError::Config(format!(
            "cannot write {}: no parent directory",
            path.display()
        ))
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!("create {}: {e}", parent.display()),
        ))
    })?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(
        ".{}.tmp-{}-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("data"),
        std::process::id(),
        nonce
    ));
    let result = (|| -> AppResult<()> {
        let mut f = fs::File::create(&tmp).map_err(|e| {
            AppError::Io(std::io::Error::new(
                e.kind(),
                format!("create {}: {e}", tmp.display()),
            ))
        })?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path).map_err(|e| {
            AppError::Io(std::io::Error::new(
                e.kind(),
                format!("rename {} -> {}: {e}", tmp.display(), path.display()),
            ))
        })?;
        #[cfg(not(target_os = "windows"))]
        {
            if let Ok(dir) = fs::File::open(parent) {
                let _ = dir.sync_all();
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| AppError::Config(format!("serialize {}: {e}", path.display())))?;
    bytes.push(b'\n');
    write_bytes_atomic(path, &bytes)
}

/// Exclusive per-user launch lock so two launcher processes cannot interleave
/// writes to the same five JSON files (last-writer-wins corruption).
///
/// The lock file holds the owner PID; a stale lock left by a crashed process is
/// reclaimed on Unix by checking `/proc/<pid>`. On Windows a stale lock requires
/// manual removal (documented), which is safer than deleting a live lock.
pub struct InstanceLock {
    path: std::path::PathBuf,
}

impl std::fmt::Debug for InstanceLock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InstanceLock")
            .field("path", &self.path)
            .finish()
    }
}

impl InstanceLock {
    pub fn acquire(config_dir: &Path) -> AppResult<Self> {
        fs::create_dir_all(config_dir)?;
        let path = config_dir.join(".instance.lock");
        for attempt in 0..2 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut f) => {
                    let _ = writeln!(f, "{}", std::process::id());
                    return Ok(Self { path });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let stale = !fs::read_to_string(&path)
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok())
                        .map(pid_is_alive)
                        .unwrap_or(false);
                    if attempt == 0 && stale {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    return Err(AppError::Config(format!(
                        "Sparrow Launcher is already running (lock {}). Close the other window and try again.",
                        path.display()
                    )));
                }
                Err(e) => {
                    return Err(AppError::Io(std::io::Error::new(
                        e.kind(),
                        format!("create {}: {e}", path.display()),
                    )))
                }
            }
        }
        Err(AppError::Config("could not acquire launcher lock".into()))
    }
}

#[cfg(target_os = "linux")]
fn pid_is_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(not(target_os = "linux"))]
fn pid_is_alive(_pid: u32) -> bool {
    // Without a portable liveness probe, never steal an existing lock.
    true
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-storage-test-{}-{}",
            std::process::id(),
            name
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_file_is_none_but_unreadable_dir_is_error() {
        let dir = scratch("missing");
        assert!(read_json::<Vec<String>>(&dir.join("nope.json"))
            .unwrap()
            .is_none());
        // A directory where a file is expected yields an IO error, not "corrupt".
        let err = read_json::<Vec<String>>(&dir).unwrap_err();
        assert!(!is_corrupt(&err));
    }

    #[test]
    fn corrupt_json_is_classified_as_corrupt() {
        let dir = scratch("corrupt");
        let p = dir.join("bad.json");
        fs::write(&p, "{not json").unwrap();
        let err = read_json::<Vec<String>>(&p).unwrap_err();
        assert!(is_corrupt(&err));
    }

    #[test]
    fn atomic_write_overwrites_and_leaves_no_temp_files() {
        let dir = scratch("atomic");
        let p = dir.join("data.json");
        write_json_atomic(&p, &vec!["one".to_string()]).unwrap();
        write_json_atomic(&p, &vec!["two".to_string()]).unwrap();
        let read: Vec<String> = read_json(&p).unwrap().unwrap();
        assert_eq!(read, vec!["two".to_string()]);
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn instance_lock_is_exclusive_and_released_on_drop() {
        let dir = scratch("lock");
        let first = InstanceLock::acquire(&dir).unwrap();
        assert!(InstanceLock::acquire(&dir).is_err());
        drop(first);
        assert!(InstanceLock::acquire(&dir).is_ok());
    }
}
