//! Validation for untrusted version metadata.

use super::types::{DownloadArtifact, VersionJson};
use crate::domain::errors::{AppError, AppResult};
use std::path::{Component, Path, PathBuf};

impl VersionJson {
    pub(crate) fn validate(&self) -> AppResult<()> {
        if self.id.trim().is_empty() {
            return Err(AppError::Integrity("version metadata has no id".into()));
        }
        if self.main_class.trim().is_empty() && self.inherits_from.is_none() {
            return Err(AppError::Integrity(
                "version metadata has no mainClass".into(),
            ));
        }
        if self.assets.trim().is_empty() && self.inherits_from.is_none() {
            return Err(AppError::Integrity(
                "version metadata has no assets id".into(),
            ));
        }
        validate_component("version id", &self.id)?;
        if let Some(idx) = &self.asset_index {
            validate_component("asset index id", &idx.id)?;
            validate_url("asset index", &idx.url)?;
            validate_sha1("asset index", &idx.sha1)?;
        } else if self.inherits_from.is_none() {
            return Err(AppError::Integrity(
                "version metadata has no assetIndex".into(),
            ));
        }
        if let Some(dl) = &self.downloads {
            validate_url("client download", &dl.client.url)?;
            validate_sha1("client download", &dl.client.sha1)?;
        } else if self.inherits_from.is_none() {
            return Err(AppError::Integrity(
                "version metadata has no downloads".into(),
            ));
        }

        if self.inherits_from.is_none()
            && self
                .arguments
                .as_ref()
                .map(|a| a.game.is_empty() && a.jvm.is_empty())
                .unwrap_or(true)
            && self
                .minecraft_arguments
                .as_deref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            return Err(AppError::Integrity(
                "version metadata has no game arguments".into(),
            ));
        }

        for library in &self.libraries {
            if let Some(downloads) = &library.downloads {
                if let Some(artifact) = &downloads.artifact {
                    validate_artifact("library artifact", artifact)?;
                }
                if let Some(classifiers) = &downloads.classifiers {
                    for (key, artifact) in classifiers {
                        validate_component("library classifier", key)?;
                        validate_artifact("library classifier", artifact)?;
                    }
                }
            }
        }
        if let Some(logging) = &self.logging {
            validate_artifact("logging config", &logging.client.file)?;
        }
        Ok(())
    }
}

pub(crate) fn validate_artifact(kind: &str, artifact: &DownloadArtifact) -> AppResult<()> {
    validate_url(kind, &artifact.url)?;
    validate_sha1(kind, &artifact.sha1)
}

pub fn validate_sha1(kind: &str, sha1: &str) -> AppResult<()> {
    let sha1 = sha1.trim();
    if sha1.is_empty() {
        return Err(AppError::Integrity(format!("{kind} has an empty sha1")));
    }
    if sha1.len() != 40 || !sha1.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Integrity(format!(
            "{kind} has a malformed sha1: {sha1}"
        )));
    }
    Ok(())
}

pub fn validate_url(kind: &str, url: &str) -> AppResult<()> {
    if !url.starts_with("https://") {
        return Err(AppError::Integrity(format!(
            "{kind} is not an https URL: {url}"
        )));
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::Integrity(format!(
            "{kind} URL contains whitespace or control characters"
        )));
    }
    Ok(())
}

pub(crate) fn validate_component(kind: &str, value: &str) -> AppResult<()> {
    if value.trim().is_empty()
        || value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.chars().any(|c| c.is_control())
    {
        return Err(AppError::InvalidInput(format!("unsafe {kind}: {value:?}")));
    }
    Ok(())
}

pub fn validate_relative_path(kind: &str, raw: &str) -> AppResult<PathBuf> {
    let path = Path::new(raw);
    let mut out = PathBuf::new();
    let mut has_normal = false;
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                has_normal = true;
                out.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::InvalidInput(format!("unsafe {kind}: {raw}")));
            }
        }
    }
    if !has_normal {
        return Err(AppError::InvalidInput(format!("empty {kind}: {raw}")));
    }
    Ok(out)
}

/// Convert a Maven coordinate (`group:artifact:version[:classifier][@ext]`)
/// into the repository-relative path used by the version metadata.
pub fn maven_artifact_path(name: &str, classifier: Option<&str>) -> AppResult<PathBuf> {
    let (coords, ext) = match name.split_once('@') {
        Some((coords, ext)) if !ext.trim().is_empty() => (coords, ext),
        _ => (name, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 {
        return Err(AppError::Integrity(format!(
            "malformed library name: {name}"
        )));
    }
    let group = parts[0];
    let artifact = parts[1];
    let version = parts[2];
    let name_classifier = parts.get(3).copied();
    let effective_classifier = classifier.or(name_classifier);
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return Err(AppError::Integrity(format!(
            "malformed library name: {name}"
        )));
    }
    let file_name = match effective_classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    let relative = format!(
        "{}/{}/{}/{}",
        group.replace('.', "/"),
        artifact,
        version,
        file_name
    );
    validate_relative_path("library path", &relative)
}

/// Mojang stores assets under a two-character hash prefix.
pub fn asset_object_rel_path(hash: &str) -> AppResult<PathBuf> {
    validate_sha1("asset object", hash)?;
    let hash = hash.to_ascii_lowercase();
    let prefix = hash
        .get(0..2)
        .ok_or_else(|| AppError::Integrity("asset hash is too short".into()))?;
    Ok(PathBuf::from("assets")
        .join("objects")
        .join(prefix)
        .join(&hash))
}

pub fn asset_object_url(hash: &str) -> AppResult<String> {
    validate_sha1("asset object", hash)?;
    let hash = hash.to_ascii_lowercase();
    let prefix = hash
        .get(0..2)
        .ok_or_else(|| AppError::Integrity("asset hash is too short".into()))?;
    Ok(format!(
        "https://resources.download.minecraft.net/{prefix}/{hash}"
    ))
}
