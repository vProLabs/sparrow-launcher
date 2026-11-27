//! Linux backend: `secret-tool` (libsecret) with a trust check.

use super::*;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A credential helper is trusted only when the resolved file is a regular
/// root-owned file that group/other cannot modify, and every directory from
/// its parent up to `/` is root-owned and not group/other-writable.
///
/// Resolving first (and spawning the canonical path) makes a swapped
/// symlink irrelevant: the path we execute no longer contains the link. A
/// root-owned file in a user-writable directory is still replaceable by
/// that user, hence the full ancestor check.
fn trusted_file(path: &Path) -> Option<PathBuf> {
    let canonical = std::fs::canonicalize(path).ok()?;
    let meta = std::fs::metadata(&canonical).ok()?;
    if !meta.is_file() || meta.uid() != 0 || meta.mode() & 0o022 != 0 {
        return None;
    }
    let mut dir = canonical.parent()?;
    loop {
        let d = std::fs::metadata(dir).ok()?;
        if !d.is_dir() || d.uid() != 0 || d.mode() & 0o022 != 0 {
            return None;
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => break,
        }
    }
    Some(canonical)
}

/// Resolve the credential helper to a trusted absolute path.
///
/// Fixed system locations first. For non-FHS layouts (NixOS) fall back to a
/// `PATH` scan, but only over absolute entries whose helper resolves to a
/// trusted file: an attacker-controlled `PATH` entry must never receive the
/// refresh token on stdin. The canonical path is what gets spawned; `PATH`
/// itself is never handed to `Command`.
fn helper() -> Option<PathBuf> {
    for fixed in [
        "/usr/bin/secret-tool",
        "/usr/local/bin/secret-tool",
        "/bin/secret-tool",
    ] {
        if let Some(path) = trusted_file(Path::new(fixed)) {
            return Some(path);
        }
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        if !dir.is_absolute() {
            continue;
        }
        if let Some(path) = trusted_file(&dir.join("secret-tool")) {
            return Some(path);
        }
    }
    None
}

fn helper_or_error() -> AppResult<PathBuf> {
    helper().ok_or_else(|| {
        AppError::Auth(
            "secret-tool was not found in a trusted location; Microsoft sessions cannot be saved."
                .into(),
        )
    })
}

pub fn is_available() -> bool {
    helper().is_some()
}

pub fn store(service: &str, account: &str, secret: &str) -> AppResult<()> {
    let mut child = Command::new(helper_or_error()?)
        .args([
            "store",
            "--label",
            &format!("{service}:{account}"),
            "service",
            service,
            "account",
            account,
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(AppError::Io)?;
    use std::io::Write;
    if let Some(mut stdin) = child.stdin.take() {
        if let Err(e) = stdin.write_all(secret.as_bytes()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AppError::Io(e));
        }
        // drop stdin to send EOF before waiting
    }
    let out = child.wait_with_output().map_err(AppError::Io)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::Auth(format!("secret-tool store failed: {err}")));
    }
    Ok(())
}

pub fn load(service: &str, account: &str) -> AppResult<Option<String>> {
    let out = Command::new(helper_or_error()?)
        .args(["lookup", "service", service, "account", account])
        .output()
        .map_err(AppError::Io)?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout)
            .trim_end_matches(['\n', '\r'])
            .to_string();
        return Ok(if s.is_empty() { None } else { Some(s) });
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    // `secret-tool lookup` exits 1 with no stderr when the item is absent.
    match out.status.code() {
        Some(1) if stderr.is_empty() => Ok(None),
        _ => Err(AppError::Auth(format!(
            "secret-tool lookup failed ({}): {stderr}",
            out.status
        ))),
    }
}

/// `secret-tool clear` exits 1 with empty stderr when the item does not
/// exist (measured; the same convention as `lookup`). Treat that as success
/// so a persisted deletion marker can clear after a crash or a first
/// delete, instead of retrying a no-op on every start.
fn clear_is_ok(status: std::process::ExitStatus, stderr: &str) -> bool {
    status.success() || (status.code() == Some(1) && stderr.trim().is_empty())
}

pub fn delete(service: &str, account: &str) -> AppResult<()> {
    let out = Command::new(helper_or_error()?)
        .args(["clear", "service", service, "account", account])
        .output()
        .map_err(AppError::Io)?;
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if clear_is_ok(out.status, &stderr) {
        Ok(())
    } else {
        Err(AppError::Auth(format!(
            "secret-tool clear failed ({}): {stderr}",
            out.status
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    fn status(code: i32) -> std::process::ExitStatus {
        std::process::ExitStatus::from_raw(code << 8)
    }

    #[test]
    fn absent_clear_is_treated_as_success() {
        assert!(clear_is_ok(status(0), ""));
        assert!(clear_is_ok(status(1), ""));
        assert!(clear_is_ok(status(1), " \n"));
        assert!(!clear_is_ok(status(1), "collection is locked"));
        assert!(!clear_is_ok(status(2), ""));
    }

    #[test]
    fn rejects_user_owned_and_relative_helpers() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-secure-storage-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("create temporary test dir");
        let fake = dir.join("secret-tool");
        std::fs::write(&fake, b"#!/bin/sh\nexit 0\n").expect("write fake helper");

        assert!(trusted_file(&fake).is_none());
        assert!(trusted_file(Path::new(
            "no-such-dir/sparrow-definitely-missing-secret-tool"
        ))
        .is_none());

        let _ = std::fs::remove_file(&fake);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn trusted_system_helper_is_resolved_when_installed() {
        let installed = Path::new("/usr/bin/secret-tool");
        if installed.exists() {
            let resolved = trusted_file(installed).expect("system secret-tool is trusted");
            assert!(resolved.is_absolute());
            assert!(resolved.ends_with("secret-tool"));
        }
    }
}
