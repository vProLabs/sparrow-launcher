//! Download task planning from version metadata.

use super::download::resolve_download_sha1;
use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::metadata::{RuleTarget, VersionJson};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct InstallSummary {
    pub files_downloaded: u64,
    pub files_skipped: u64,
    pub assets: u64,
    pub natives: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct DownloadTask {
    pub(crate) base_dir: PathBuf,
    pub(crate) rel_path: PathBuf,
    pub(crate) url: String,
    pub(crate) sha1: String,
}

pub(crate) fn strip_prefix_path(path: PathBuf, prefix: &str) -> PathBuf {
    let p = path.to_string_lossy();
    let prefix = prefix.trim_end_matches('/');
    if let Some(rest) = p.strip_prefix(prefix) {
        let rest = rest.trim_start_matches('/');
        if !rest.is_empty() {
            return PathBuf::from(rest);
        }
    }
    path
}

type NativeJarPairs = Vec<(PathBuf, PathBuf)>;

pub(crate) fn build_game_tasks(
    version: &VersionJson,
    target: &RuleTarget,
    install_dir: &Path,
    libraries_dir: &Path,
    assets_dir: &Path,
) -> AppResult<(Vec<DownloadTask>, NativeJarPairs)> {
    let mut tasks: Vec<DownloadTask> = Vec::new();
    let mut native_jars: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut seen: HashMap<PathBuf, ()> = HashMap::new();

    let client = version.client_download()?;
    push_task(
        &mut tasks,
        &mut seen,
        install_dir,
        version.client_jar_path(),
        client.url.clone(),
        client.sha1.clone(),
    );

    for library in version.allowed_libraries(target) {
        if library.is_native_library() {
            if !library.native_arch_matches(target) {
                continue;
            }
            let dl = library.download(None)?.ok_or_else(|| {
                AppError::Integrity(format!(
                    "native library '{}' has no download source",
                    library.name
                ))
            })?;
            let rel = strip_prefix_path(dl.rel_path, "libraries");
            let full = libraries_dir.join(&rel);
            if seen.contains_key(&full) {
                return Err(AppError::Integrity(format!(
                    "duplicate native library path in metadata: {}",
                    rel.display()
                )));
            }
            native_jars.push((libraries_dir.to_path_buf(), rel.clone()));
            let sha1 = resolve_download_sha1(&dl.url, &dl.sha1)?;
            push_task(&mut tasks, &mut seen, libraries_dir, rel, dl.url, sha1);
            continue;
        }
        if let Some(dl) = library.download(None)? {
            let rel = strip_prefix_path(dl.rel_path, "libraries");
            let sha1 = resolve_download_sha1(&dl.url, &dl.sha1)?;
            push_task(&mut tasks, &mut seen, libraries_dir, rel, dl.url, sha1);
        }
        if let Some(classifier) = library.native_classifier(target) {
            let artifact = library
                .downloads
                .as_ref()
                .and_then(|d| d.classifiers.as_ref())
                .and_then(|c| c.get(&classifier))
                .ok_or_else(|| {
                    AppError::Integrity(format!(
                        "library '{}' declares native classifier '{classifier}' without a download",
                        library.name
                    ))
                })?;
            let path = library.artifact_path(artifact, Some(&classifier))?;
            let rel = strip_prefix_path(path, "libraries");
            let full = libraries_dir.join(&rel);
            if seen.contains_key(&full) {
                return Err(AppError::Integrity(format!(
                    "duplicate native library path in metadata: {}",
                    rel.display()
                )));
            }
            native_jars.push((libraries_dir.to_path_buf(), rel.clone()));
            push_task(
                &mut tasks,
                &mut seen,
                libraries_dir,
                rel,
                artifact.url.clone(),
                artifact.sha1.clone(),
            );
        }
    }

    let index_rel_full = version.asset_index_rel_path()?;
    let index_rel = strip_prefix_path(index_rel_full, "assets");
    let asset_index = version.asset_index_ref()?;
    push_task(
        &mut tasks,
        &mut seen,
        assets_dir,
        index_rel,
        asset_index.url.clone(),
        asset_index.sha1.clone(),
    );

    if let Some(file) = version.logging_file() {
        let path = version
            .logging_rel_path()?
            .ok_or_else(|| AppError::Integrity("logging metadata has no file path".into()))?;
        // Logging config is version-specific; keep in install dir.
        push_task(
            &mut tasks,
            &mut seen,
            install_dir,
            path,
            file.url.clone(),
            file.sha1.clone(),
        );
    }
    Ok((tasks, native_jars))
}

pub(crate) fn push_task(
    tasks: &mut Vec<DownloadTask>,
    seen: &mut HashMap<PathBuf, ()>,
    base_dir: &Path,
    rel_path: PathBuf,
    url: String,
    sha1: String,
) {
    let key = base_dir.join(&rel_path);
    if seen.insert(key, ()).is_none() {
        tasks.push(DownloadTask {
            base_dir: base_dir.to_path_buf(),
            rel_path,
            url,
            sha1,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::minecraft::metadata::parse_version_json;

    #[test]
    fn modern_native_libraries_are_queued_and_marked_for_extraction() {
        // 1.21-style metadata: the native marker is the Maven classifier, with
        // no `natives` map on the library at all.
        let json = r#"{
              "id": "1.21.1",
              "type": "release",
              "mainClass": "net.minecraft.client.main.Main",
              "assets": "17",
              "assetIndex": {
                "id": "17",
                "sha1": "7777777777777777777777777777777777777777",
                "url": "https://example.invalid/indexes/17.json"
              },
              "downloads": {
                "client": {
                  "sha1": "1111111111111111111111111111111111111111",
                  "url": "https://example.invalid/client.jar"
                }
              },
              "libraries": [
                {
                  "name": "org.lwjgl:lwjgl:3.3.3",
                  "downloads": {
                    "artifact": {
                      "path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
                      "sha1": "4444444444444444444444444444444444444444",
                      "url": "https://example.invalid/lwjgl.jar"
                    }
                  }
                },
                {
                  "name": "org.lwjgl:lwjgl:3.3.3:natives-linux",
                  "downloads": {
                    "artifact": {
                      "path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar",
                      "sha1": "5555555555555555555555555555555555555555",
                      "url": "https://example.invalid/lwjgl-natives.jar"
                    }
                  },
                  "rules": [ { "action": "allow", "os": { "name": "linux" } } ]
                }
              ],
              "arguments": {
                "jvm": [],
                "game": [ "--username", "${auth_player_name}" ]
              }
            }"#;
        let version = parse_version_json(json).unwrap();
        let target = RuleTarget::new("linux", "x86_64");
        let install_dir = std::env::temp_dir().join("sparrow-test-install");
        let libraries_dir = std::env::temp_dir().join("sparrow-test-libs");
        let assets_dir = std::env::temp_dir().join("sparrow-test-assets");
        let (tasks, native_jars) =
            build_game_tasks(&version, &target, &install_dir, &libraries_dir, &assets_dir).unwrap();
        let native_rel = PathBuf::from("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar");
        assert_eq!(
            native_jars,
            vec![(libraries_dir.clone(), native_rel.clone())]
        );
        let paths: Vec<PathBuf> = tasks.iter().map(|t| t.rel_path.clone()).collect();
        assert!(paths.contains(&native_rel));
        assert!(paths.contains(&PathBuf::from("client.jar")));
        assert!(paths.iter().any(|p| p.ends_with("17.json")));
    }
}
