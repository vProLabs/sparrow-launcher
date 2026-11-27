use crate::domain::errors::{AppError, AppResult};
use std::io::Read;
use std::path::{Path, PathBuf};

use super::index::find_index_entry;
use super::paths::validate_pack_path;
use super::types::{
    OverrideOutcome, CLIENT_OVERRIDES_DIR, MAX_OVERRIDE_FILE_BYTES, OVERRIDES_DIR,
    SERVER_OVERRIDES_DIR,
};
use crate::platform::filesystem::safe_join;

/// Extract `overrides/` then `client-overrides/` into the game dir, so client
/// files win on collision. Ignores `server-overrides/`, directories,
/// symlinks, the bare dirs themselves, and anything failing the path guard.
pub fn extract_overrides(
    mrpack_path: &Path,
    prefix: Option<&str>,
    game_dir: &Path,
) -> AppResult<OverrideOutcome> {
    let file = std::fs::File::open(mrpack_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        AppError::InvalidInput(format!("cannot read mrpack {}: {e}", mrpack_path.display()))
    })?;
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let mut out = OverrideOutcome::default();
    let server_prefix = match prefix {
        Some(top) => format!("{top}/{SERVER_OVERRIDES_DIR}"),
        None => SERVER_OVERRIDES_DIR.to_string(),
    };
    out.server_entries_ignored = names
        .iter()
        .filter(|name| name.starts_with(&server_prefix))
        .count();
    for dir in [OVERRIDES_DIR, CLIENT_OVERRIDES_DIR] {
        let full_prefix = match prefix {
            Some(top) => format!("{top}/{dir}"),
            None => (*dir).to_string(),
        };
        let targets: Vec<String> = names
            .iter()
            .filter(|name| name.starts_with(&full_prefix))
            .cloned()
            .collect();
        for name in targets {
            let remainder = &name[full_prefix.len()..];
            if remainder.is_empty() {
                continue;
            }
            let mut entry = archive
                .by_name(&name)
                .map_err(|e| AppError::InvalidInput(format!("cannot read override {name}: {e}")))?;
            if entry.is_dir() || entry.is_symlink() {
                continue;
            }
            let Ok(relative) = validate_pack_path(remainder) else {
                continue;
            };
            let dest = safe_join(game_dir, &relative).map_err(|e| {
                AppError::InvalidInput(format!("override escapes the game dir: {e}"))
            })?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let written = {
                let writer = std::fs::File::create(&dest)?;
                let mut limited = (&mut entry).take(MAX_OVERRIDE_FILE_BYTES + 1);
                let mut writer = writer;
                std::io::copy(&mut limited, &mut writer)?
            };
            if written > MAX_OVERRIDE_FILE_BYTES {
                let _ = std::fs::remove_file(&dest);
                continue;
            }
            out.extracted += 1;
        }
    }
    Ok(out)
}

/// True when the pack carries entries under `server-overrides/`
/// (informational only; the client install always ignores them).
pub fn has_server_overrides(mrpack_path: &Path, prefix: &Option<String>) -> bool {
    if let Ok(file) = std::fs::File::open(mrpack_path) {
        if let Ok(archive) = zip::ZipArchive::new(file) {
            let server_prefix = match prefix {
                Some(top) => format!("{top}/{SERVER_OVERRIDES_DIR}"),
                None => SERVER_OVERRIDES_DIR.to_string(),
            };
            return archive
                .file_names()
                .any(|name| name.starts_with(&server_prefix));
        }
    }
    false
}

/// Map one zip entry name to its game dir destination: `overrides/` and
/// `client-overrides/` map with the prefix stripped, `server-overrides/`,
/// bare dirs, and unrelated entries map to None, unsafe remainders fail.
pub fn map_override_entry(name: &str) -> AppResult<Option<PathBuf>> {
    for dir in [OVERRIDES_DIR, CLIENT_OVERRIDES_DIR] {
        if let Some(rest) = name.strip_prefix(dir) {
            if rest.is_empty() {
                return Ok(None);
            }
            return validate_pack_path(rest).map(Some);
        }
    }
    Ok(None)
}

/// List override destinations from raw zip bytes, client view: entries under
/// `overrides/` then `client-overrides/` (client wins on collision),
/// `server-overrides/` and unrelated entries ignored. Unsafe remainders fail.
pub fn list_override_mappings_from_zip_bytes(data: &[u8]) -> AppResult<Vec<PathBuf>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data))
        .map_err(|e| AppError::InvalidInput(format!("cannot read mrpack: {e}")))?;
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let prefix = find_index_entry(&names, Path::new("mrpack"))
        .ok()
        .and_then(|(_, prefix)| prefix);
    let mut out: Vec<PathBuf> = Vec::new();
    for raw in &names {
        let stripped = match &prefix {
            Some(top) => raw.strip_prefix(&format!("{top}/")).unwrap_or(raw),
            None => raw,
        };
        // Skip explicit directory entries (common in zips) before mapping.
        let is_dir = archive
            .by_name(raw)
            .map(|entry| entry.is_dir())
            .unwrap_or(false);
        if is_dir {
            continue;
        }
        if let Some(dest) = map_override_entry(stripped)? {
            // Client overrides are visited after generic ones, so a second
            // mapping for the same destination replaces the first.
            if let Some(pos) = out.iter().position(|seen| seen == &dest) {
                out[pos] = dest;
            } else {
                out.push(dest);
            }
        }
    }
    Ok(out)
}
