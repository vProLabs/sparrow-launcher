use crate::domain::errors::{AppError, AppResult};
use crate::platform::filesystem::safe_join;
use std::path::{Path, PathBuf};

/// Reject anything that must never become a path under the game dir:
/// absolute paths, parent escapes, backslashes, empty names, drive prefixes,
/// and empty or dot components. Returns the normalized relative path.
pub fn validate_pack_path(raw: &str) -> AppResult<PathBuf> {
    if raw.is_empty() {
        return Err(AppError::InvalidInput(
            "pack path must not be empty".to_string(),
        ));
    }
    if raw.contains('\\') {
        return Err(AppError::InvalidInput(format!(
            "pack path must use forward slashes: {raw:?}"
        )));
    }
    if raw.starts_with('/') {
        return Err(AppError::InvalidInput(format!(
            "pack path must be relative: {raw:?}"
        )));
    }
    if raw.len() >= 2 && raw.as_bytes()[1] == b':' {
        return Err(AppError::InvalidInput(format!(
            "pack path must not carry a drive prefix: {raw:?}"
        )));
    }
    let mut out = PathBuf::new();
    for part in raw.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(AppError::InvalidInput(format!(
                "unsafe pack path component in {raw:?}"
            )));
        }
        out.push(part);
    }
    Ok(out)
}

/// Join a validated relative path onto the game dir, containing the result.
/// Thin wrapper over the shared guard so frontend code has one obvious entry.
pub fn join_game_dir(game_dir: &Path, relative: &Path) -> AppResult<PathBuf> {
    safe_join(game_dir, relative)
}

/// Resolve `base` plus a pack relative path, rejecting anything that escapes.
/// The base does not need to exist.
pub fn resolve_pack_path(base: &Path, raw: &str) -> AppResult<PathBuf> {
    let relative = validate_pack_path(raw)?;
    safe_join(base, &relative)
}
