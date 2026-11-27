//! Minecraft version manifest.

use crate::domain::errors::{AppError, AppResult};
use serde::Deserialize;

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    #[serde(default)]
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: String,
    pub url: String,
    #[serde(default)]
    pub time: String,
    #[serde(default, rename = "releaseTime")]
    pub release_time: String,
    #[serde(default)]
    pub sha1: String,
}

pub fn fetch_manifest() -> AppResult<VersionManifest> {
    let mut resp = ureq::get(VERSION_MANIFEST_URL)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        // Match every other client: never follow an https -> http redirect.
        .https_only(true)
        .build()
        .call()
        .map_err(|e| AppError::Network(format!("manifest fetch failed: {e}")))?;
    let body = resp
        .body_mut()
        .with_config()
        .limit(10 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("manifest read failed: {e}")))?;
    serde_json::from_str(&body)
        .map_err(|e| AppError::Network(format!("manifest parse failed: {e}")))
}

pub fn latest_release(manifest: &VersionManifest) -> Option<&VersionEntry> {
    manifest
        .versions
        .iter()
        .find(|v| v.id == manifest.latest.release)
}

pub fn find_version<'a>(manifest: &'a VersionManifest, id: &str) -> Option<&'a VersionEntry> {
    manifest.versions.iter().find(|v| v.id == id)
}

/// Resolve a version id to its metadata URL, fetching the manifest when the
/// caller does not already hold one (e.g. installing a saved game install after
/// a restart, before the UI has loaded versions).
pub fn fetch_version_url(version_id: &str) -> AppResult<String> {
    let manifest = fetch_manifest()?;
    find_version(&manifest, version_id)
        .map(|v| v.url.clone())
        .ok_or_else(|| {
            AppError::Network(format!(
                "version '{version_id}' is not present in the Minecraft manifest"
            ))
        })
}

/// Download a version JSON document. Kept here so metadata fetching uses the
/// same HTTPS-only, size-bounded policy as the manifest.
pub fn fetch_version_json_text(url: &str) -> AppResult<String> {
    if !url.starts_with("https://") {
        return Err(AppError::InvalidInput(format!(
            "refusing non-https version metadata URL: {url}"
        )));
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::InvalidInput(
            "version metadata URL contains whitespace or control characters".into(),
        ));
    }
    let mut resp = ureq::get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .https_only(true)
        .build()
        .call()
        .map_err(|e| AppError::Network(format!("version metadata fetch failed: {e}")))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(AppError::Network(format!(
            "version metadata fetch failed: HTTP {status}"
        )));
    }
    let body = resp
        .body_mut()
        .with_config()
        .limit(16 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("version metadata read failed: {e}")))?;
    if body.trim().is_empty() {
        return Err(AppError::Network(
            "version metadata response was empty".into(),
        ));
    }
    Ok(body)
}

pub fn recent_releases(manifest: &VersionManifest, limit: usize) -> Vec<VersionEntry> {
    manifest
        .versions
        .iter()
        .filter(|v| v.version_type == "release")
        .take(limit)
        .cloned()
        .collect()
}

/// Newest manifest entries limited to releases plus snapshots, preserving
/// manifest order. Powers the Create Instance version list so the
/// Show Snapshots toggle can filter locally without refetching.
pub fn recent_versions(manifest: &VersionManifest, limit: usize) -> Vec<VersionEntry> {
    manifest
        .versions
        .iter()
        .filter(|v| v.version_type == "release" || v.version_type == "snapshot")
        .take(limit)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_manifest_shape() {
        let json = r#"{"latest":{"release":"1.21.1","snapshot":"24w33a"},"versions":[{"id":"1.21.1","type":"release","url":"https://example/v.json","time":"","releaseTime":"","sha1":"abc"}]}"#;
        let m: VersionManifest = serde_json::from_str(json).unwrap();
        assert_eq!(m.latest.release, "1.21.1");
        assert_eq!(m.versions.len(), 1);
        assert_eq!(latest_release(&m).unwrap().id, "1.21.1");
    }
}
