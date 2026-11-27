//! Library resolution against a rule target.

use super::rules::{rules_allow, RuleTarget};
use super::types::{AssetIndexRef, DownloadArtifact, Library, LibraryDownload, VersionJson};
use super::validate::{
    maven_artifact_path, validate_component, validate_relative_path, validate_url,
};
use crate::domain::errors::{AppError, AppResult};
use std::path::{Path, PathBuf};

impl VersionJson {
    pub fn java_major(&self) -> u32 {
        self.java_version
            .as_ref()
            .map(|j| j.major_version)
            .unwrap_or(8)
    }

    pub fn allowed_libraries(&self, target: &RuleTarget) -> Vec<&Library> {
        self.libraries
            .iter()
            .filter(|lib| {
                lib.rules
                    .as_deref()
                    .map(|rules| rules_allow(rules, target))
                    .unwrap_or(true)
            })
            .collect()
    }

    pub fn client_jar_path(&self) -> PathBuf {
        PathBuf::from("client.jar")
    }

    pub fn asset_index_ref(&self) -> AppResult<&AssetIndexRef> {
        self.asset_index.as_ref().ok_or_else(|| {
            AppError::Integrity(format!(
                "version '{}' has no assetIndex (inheritsFrom not resolved?)",
                self.id
            ))
        })
    }

    pub fn client_download(&self) -> AppResult<&DownloadArtifact> {
        self.downloads.as_ref().map(|d| &d.client).ok_or_else(|| {
            AppError::Integrity(format!(
                "version '{}' has no downloads.client (inheritsFrom not resolved?)",
                self.id
            ))
        })
    }

    pub fn asset_index_rel_path(&self) -> AppResult<PathBuf> {
        let idx = self.asset_index_ref()?;
        validate_component("asset index id", &idx.id)?;
        Ok(PathBuf::from("assets")
            .join("indexes")
            .join(format!("{}.json", idx.id)))
    }

    pub fn logging_rel_path(&self) -> AppResult<Option<PathBuf>> {
        let Some(logging) = &self.logging else {
            return Ok(None);
        };
        let file = &logging.client.file;
        let name = file
            .id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .or_else(|| {
                file.path
                    .as_deref()
                    .and_then(|p| Path::new(p).file_name())
                    .map(|n| n.to_string_lossy().to_string())
            })
            .unwrap_or_else(|| "client-logging.xml".to_string());
        validate_component("logging file name", &name)?;
        Ok(Some(PathBuf::from("logging").join(name)))
    }

    pub fn logging_file(&self) -> Option<&DownloadArtifact> {
        self.logging.as_ref().map(|l| &l.client.file)
    }
}

impl Library {
    pub fn artifact(&self) -> Option<&DownloadArtifact> {
        self.downloads.as_ref().and_then(|d| d.artifact.as_ref())
    }

    /// Resolve a library to a downloadable jar. Mojang metadata supplies a
    /// `downloads.artifact` block; Fabric profile JSON supplies only a maven
    /// repository base `url` plus optional top-level hashes. Returning `None`
    /// means the entry carries no jar for this target (for example a library
    /// that only exists for another platform).
    pub fn download(&self, classifier: Option<&str>) -> AppResult<Option<LibraryDownload>> {
        if let Some(artifact) = self.artifact() {
            let rel_path = self.artifact_path(artifact, classifier)?;
            return Ok(Some(LibraryDownload {
                rel_path,
                url: artifact.url.clone(),
                sha1: artifact.sha1.trim().to_string(),
            }));
        }
        let Some(base) = self.url.as_deref().map(str::trim).filter(|u| !u.is_empty()) else {
            return Ok(None);
        };
        let rel_path = maven_artifact_path(&self.name, classifier)?;
        let url = format!(
            "{}/{}",
            base.trim_end_matches('/'),
            rel_path.to_string_lossy().replace('\\', "/")
        );
        validate_url("library download", &url)?;
        Ok(Some(LibraryDownload {
            rel_path,
            url,
            sha1: self.sha1.as_deref().unwrap_or_default().trim().to_string(),
        }))
    }

    /// Maven classifier from the library name (`group:artifact:version:classifier`).
    pub fn name_classifier(&self) -> Option<&str> {
        let coords = self.name.split('@').next().unwrap_or(&self.name);
        coords
            .split(':')
            .nth(3)
            .map(str::trim)
            .filter(|c| !c.is_empty())
    }

    /// Modern metadata (1.19+) has no `natives` map: every native jar is a
    /// separate library whose Maven coordinate carries a `natives-*` classifier.
    /// Such jars are extracted into the natives directory, never put on the
    /// classpath.
    pub fn is_native_library(&self) -> bool {
        self.name_classifier()
            .map(|c| c.starts_with("natives"))
            .unwrap_or(false)
    }

    /// Modern native coordinates do not always encode the CPU architecture in
    /// the rule list (`natives-windows` and `natives-windows-arm64` can both
    /// target `os.name = windows`). The classifier suffix is the reliable
    /// source of truth, so filter by it before downloading or extracting.
    pub fn native_arch_matches(&self, target: &RuleTarget) -> bool {
        let Some(classifier) = self.name_classifier() else {
            return true;
        };
        if classifier.ends_with("-arm64") {
            return matches!(target.os_arch.as_str(), "aarch64" | "arm64");
        }
        if classifier.ends_with("-x86") {
            return matches!(target.os_arch.as_str(), "x86" | "i386" | "i686");
        }
        // A classifier without an arch suffix is the generic (x86_64) build on
        // Windows and macOS. Linux metadata only ships the generic build.
        if target.os_name == "windows" || target.os_name == "osx" {
            target.os_arch == "x86_64"
        } else {
            true
        }
    }

    /// Classifier key for this platform, e.g. `natives-linux`.
    pub fn native_classifier(&self, target: &RuleTarget) -> Option<String> {
        let natives = self.natives.as_ref()?;
        let raw = natives.get(&target.os_name)?;
        let arch = if target.os_arch == "x86_64" || target.os_arch == "aarch64" {
            "64"
        } else {
            "32"
        };
        let classifier = raw.replace("${arch}", arch);
        if classifier.trim().is_empty() {
            None
        } else {
            Some(classifier)
        }
    }

    pub fn native_artifact(&self, target: &RuleTarget) -> Option<&DownloadArtifact> {
        let classifier = self.native_classifier(target)?;
        self.downloads
            .as_ref()
            .and_then(|d| d.classifiers.as_ref())
            .and_then(|c| c.get(&classifier))
    }

    pub fn artifact_path(
        &self,
        artifact: &DownloadArtifact,
        classifier: Option<&str>,
    ) -> AppResult<PathBuf> {
        if let Some(path) = artifact.path.as_deref().filter(|p| !p.trim().is_empty()) {
            return validate_relative_path("library path", path);
        }
        maven_artifact_path(&self.name, classifier)
    }
}
