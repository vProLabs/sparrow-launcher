//! Version JSON parsing and loader inheritance.

use super::types::{AssetIndex, VersionJson};
use super::validate::validate_sha1;
use crate::domain::errors::{AppError, AppResult};

pub fn parse_version_json(text: &str) -> AppResult<VersionJson> {
    let version: VersionJson = serde_json::from_str(text)
        .map_err(|e| AppError::Integrity(format!("invalid version metadata: {e}")))?;
    version.validate()?;
    Ok(version)
}

/// Merge a loader/child version JSON over its parent (vanilla) JSON.
/// Child fields override parent when present; libraries are concatenated
/// (parent first, child appended).
pub fn merge_inherited_version(parent: &VersionJson, child: &VersionJson) -> VersionJson {
    let mut merged = parent.clone();
    merged.id = child.id.clone();
    if !child.version_type.is_empty() {
        merged.version_type = child.version_type.clone();
    }
    if !child.main_class.is_empty() {
        merged.main_class = child.main_class.clone();
    }
    if !child.assets.is_empty() {
        merged.assets = child.assets.clone();
    }
    if child.asset_index.is_some() {
        merged.asset_index = child.asset_index.clone();
    }
    if child.downloads.is_some() {
        merged.downloads = child.downloads.clone();
    }
    if child.java_version.is_some() {
        merged.java_version = child.java_version.clone();
    }
    if child.logging.is_some() {
        merged.logging = child.logging.clone();
    }
    match (&mut merged.arguments, &child.arguments) {
        (Some(m), Some(c)) => {
            m.game.extend(c.game.clone());
            m.jvm.extend(c.jvm.clone());
        }
        (None, Some(c)) => {
            merged.arguments = Some(c.clone());
        }
        _ => {}
    }
    if child.minecraft_arguments.is_some() {
        merged.minecraft_arguments = child.minecraft_arguments.clone();
    }
    if !child.libraries.is_empty() {
        merged.libraries.extend(child.libraries.clone());
    }
    merged.inherits_from = None;
    merged
}

pub fn parse_asset_index(text: &str) -> AppResult<AssetIndex> {
    let index: AssetIndex = serde_json::from_str(text)
        .map_err(|e| AppError::Integrity(format!("invalid asset index: {e}")))?;
    for (name, object) in &index.objects {
        if name.trim().is_empty() {
            return Err(AppError::Integrity(
                "asset index contains an empty object name".into(),
            ));
        }
        validate_sha1("asset object", &object.hash)?;
    }
    Ok(index)
}
