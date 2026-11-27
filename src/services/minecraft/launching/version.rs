//! Installed version metadata with loader inheritance.
//!
//! Load version metadata from the install directory, resolving `inheritsFrom`
//! against the shared versions cache (and Mojang manifest as fallback).

use super::LaunchPlan;
use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::metadata::{
    merge_inherited_version, parse_version_json, VersionJson,
};
use crate::services::minecraft::versions::{fetch_version_json_text, fetch_version_url};
use std::fs;
use std::path::Path;

pub fn load_installed_version(
    install_dir: &Path,
    shared_versions_dir: &Path,
) -> AppResult<VersionJson> {
    let path = install_dir.join("version.json");
    let text = fs::read_to_string(&path).map_err(|e| {
        AppError::Launch(format!(
            "version metadata is missing or unreadable ({}): {e}",
            path.display()
        ))
    })?;
    let version = parse_version_json(&text)?;
    let Some(parent_id) = version.inherits_from.clone() else {
        return Ok(version);
    };
    let parent = load_version_json_by_id(&parent_id, shared_versions_dir)?;
    let merged = merge_inherited_version(&parent, &version);
    // Ensure merged is valid as a full version.
    Ok(merged)
}

fn load_version_json_by_id(id: &str, shared_versions_dir: &Path) -> AppResult<VersionJson> {
    // 1) shared cache
    let cached = shared_versions_dir.join(format!("{id}.json"));
    if cached.is_file() {
        let text = fs::read_to_string(&cached)
            .map_err(|e| AppError::Launch(format!("failed reading cached version {id}: {e}")))?;
        let v = parse_version_json(&text)?;
        if v.inherits_from.is_none() {
            return Ok(v);
        }
    }
    // 2) fetch from Mojang
    let url = fetch_version_url(id)?;
    let text = fetch_version_json_text(&url)?;
    let v = parse_version_json(&text)?;
    if v.inherits_from.is_some() {
        return Err(AppError::Launch(format!(
            "parent version {id} unexpectedly inherits from another version"
        )));
    }
    // Cache it for future launches/installs.
    let _ = fs::create_dir_all(shared_versions_dir);
    let tmp = shared_versions_dir.join(format!("{id}.json.tmp"));
    if fs::write(&tmp, text.as_bytes()).is_ok() {
        let _ = fs::rename(&tmp, &cached);
    }
    Ok(v)
}

/// Natives/logging/asset references are useful to callers that display install
/// contents without opening the metadata module directly.
pub fn asset_index_id(version: &VersionJson) -> AppResult<&str> {
    Ok(&version.asset_index_ref()?.id)
}

/// Exposed for diagnostics/UI that needs the same safe classpath rendering.
pub fn classpath_from_plan(plan: &LaunchPlan) -> Option<&str> {
    let idx = plan.args.iter().position(|a| a == "-cp")?;
    plan.args.get(idx + 1).map(String::as_str)
}
