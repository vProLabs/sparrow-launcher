//! Bounded zip extraction with atomic placement.

use crate::domain::errors::{AppError, AppResult};
use crate::platform::filesystem::safe_join;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

const MAX_ZIP_ENTRIES: usize = 20_000;
const MAX_ZIP_ENTRY_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ZIP_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// Extract a zip into `dest_dir` under strict limits.
///
/// Extraction happens in a sibling temp directory that is renamed into place
/// only after every entry succeeds, so a failed extraction never leaves a
/// half-populated game directory that a later verifier mistakes for complete.
pub fn extract_zip_safe(zip_path: &Path, dest_dir: &Path) -> AppResult<()> {
    let f = File::open(zip_path)?;
    let mut archive = ZipArchive::new(f)
        .map_err(|e| AppError::Integrity(format!("invalid zip {}: {e}", zip_path.display())))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(AppError::Integrity(format!(
            "zip has too many entries: {}",
            archive.len()
        )));
    }
    let parent = dest_dir.parent().ok_or_else(|| {
        AppError::InvalidInput(format!(
            "extract destination has no parent: {}",
            dest_dir.display()
        ))
    })?;
    fs::create_dir_all(parent)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let staging = parent.join(format!(".extract-{}-{nonce}", std::process::id()));
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir_all(&staging)?;
    let result = extract_into(&mut archive, &staging);

    let result = result.and_then(|()| {
        // Prefer an atomic rename; if the destination already exists (retry or
        // reinstall), merge entries instead of deleting user files.
        if !dest_dir.exists() {
            fs::rename(&staging, dest_dir).map_err(|e| {
                AppError::Io(io::Error::new(
                    e.kind(),
                    format!("finalize extraction {}: {e}", dest_dir.display()),
                ))
            })
        } else {
            merge_tree(&staging, dest_dir)
        }
    });
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

fn extract_into(archive: &mut ZipArchive<File>, staging: &Path) -> AppResult<()> {
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::Integrity(format!("zip entry error: {e}")))?;
        if entry.is_symlink() {
            return Err(AppError::Integrity(
                "zip symlink entries are not allowed".into(),
            ));
        }
        let Some(enclosed) = entry.enclosed_name() else {
            return Err(AppError::Integrity("zip entry has unsafe name".into()));
        };
        let out_path = safe_join(staging, &enclosed)?;
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if !entry.is_file() {
            return Err(AppError::Integrity(
                "zip contains unsupported entry type".into(),
            ));
        }
        // Header sizes are attacker-controlled; treat them as a cheap pre-filter.
        if entry.size() > MAX_ZIP_ENTRY_BYTES {
            return Err(AppError::Integrity(format!(
                "zip entry too large: {}",
                enclosed.display()
            )));
        }
        if total.saturating_add(entry.size()) > MAX_ZIP_TOTAL_BYTES {
            return Err(AppError::Integrity("zip total size limit exceeded".into()));
        }
        let remaining_total = MAX_ZIP_TOTAL_BYTES.saturating_sub(total) + 1;
        let cap = (MAX_ZIP_ENTRY_BYTES + 1).min(remaining_total);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out_file = File::create(&out_path)?;
        // `take` enforces the cap on actually decompressed bytes, defeating a
        // forged header size that would otherwise decompress unbounded.
        let mut limited = entry.by_ref().take(cap);
        let written = io::copy(&mut limited, &mut out_file).map_err(|e| {
            AppError::Integrity(format!(
                "zip extract failed for {}: {e}",
                enclosed.display()
            ))
        })?;
        total = total.saturating_add(written);
        if written >= cap {
            return Err(AppError::Integrity(format!(
                "zip entry exceeds size limit or total limit: {}",
                enclosed.display()
            )));
        }
    }
    Ok(())
}

fn merge_tree(from: &Path, to: &Path) -> AppResult<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        // Never write through a pre-existing symlink/junction in the install
        // directory: create_dir_all would accept a symlink-to-directory and the
        // recursive merge would then write outside the install root.
        if let Ok(meta) = fs::symlink_metadata(&dst) {
            if meta.file_type().is_symlink() {
                return Err(AppError::Integrity(format!(
                    "refusing to merge through a symlink: {}",
                    dst.display()
                )));
            }
        }
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&dst)?;
            merge_tree(&src, &dst)?;
        } else {
            fs::rename(&src, &dst).or_else(|_| -> io::Result<()> {
                fs::copy(&src, &dst)?;
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// Remove stale extraction staging directories left by a crash or kill.
pub fn sweep_stale_staging(parent: &Path, older_than: std::time::Duration) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with(".extract-") {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .map(|age| age > older_than)
            .unwrap_or(false);
        if stale {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Path used by the installer to stage a fresh extraction.
pub fn staging_dir_for(dest_dir: &Path) -> Option<PathBuf> {
    dest_dir.parent().map(|p| p.to_path_buf())
}
