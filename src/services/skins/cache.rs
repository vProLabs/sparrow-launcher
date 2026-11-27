use crate::domain::errors::{AppError, AppResult};
use crate::platform::filesystem::safe_join;
use crate::services::minecraft::downloads::{download_absolute, DownloadResult};
use std::path::{Path, PathBuf};

use super::MAX_SKIN_BYTES;

pub fn skin_cache_path(skins_dir: &Path, account_id: &str) -> AppResult<PathBuf> {
    let safe: String = account_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.is_empty() {
        return Err(AppError::InvalidInput("empty account id".into()));
    }
    safe_join(skins_dir, Path::new(&format!("{safe}.png")))
}

/// Download a Microsoft skin URL into the cache, returning the local path.
pub fn cache_skin_from_url(
    skins_dir: &Path,
    account_id: &str,
    url: &str,
) -> AppResult<(PathBuf, DownloadResult)> {
    // The texture URL comes from the Mojang profile response. Mojang serves
    // skins from this host only; refusing anything else keeps a compromised or
    // spoofed profile from pulling arbitrary content into the launcher cache.
    const SKIN_HOST_PREFIX: &str = "https://textures.minecraft.net/";
    if !url.starts_with(SKIN_HOST_PREFIX) {
        return Err(AppError::InvalidInput(format!(
            "unexpected skin host (only {SKIN_HOST_PREFIX} is accepted): {url}"
        )));
    }
    let dest = skin_cache_path(skins_dir, account_id)?;
    let result = download_absolute(url, &dest, None)?;
    if result.bytes > MAX_SKIN_BYTES {
        let _ = std::fs::remove_file(&dest);
        return Err(AppError::Integrity(format!(
            "skin texture is too large ({} bytes): {url}",
            result.bytes
        )));
    }
    Ok((dest, result))
}
