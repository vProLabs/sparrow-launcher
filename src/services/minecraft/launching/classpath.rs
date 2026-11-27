//! Classpath collection from verified install layouts.

use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::metadata::{RuleTarget, VersionJson};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn strip_prefix_path(path: &Path, prefix: &str) -> PathBuf {
    let p = path.to_string_lossy();
    let prefix = prefix.trim_end_matches('/');
    if let Some(rest) = p.strip_prefix(prefix) {
        let rest = rest.trim_start_matches('/');
        if !rest.is_empty() {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

pub(crate) fn collect_classpath(
    version: &VersionJson,
    target: &RuleTarget,
    client_path: &Path,
    install_dir: &Path,
    libraries_dir: &Path,
) -> AppResult<Vec<PathBuf>> {
    let mut classpath_paths: Vec<PathBuf> = vec![client_path.to_path_buf()];
    let mut seen: HashSet<PathBuf> = HashSet::from([classpath_paths[0].clone()]);
    for library in version.allowed_libraries(target) {
        if library.is_native_library() {
            continue;
        }
        // Use the same Maven resolution as the installer: Mojang entries carry
        // `downloads.artifact`, Fabric entries carry only a Maven `url` base.
        // Reading only `artifact()` silently drops every Fabric library, which
        // produced `ClassNotFoundException: KnotClient` on first Fabric launch.
        let Some(dl) = library.download(None)? else {
            continue;
        };
        let shared_rel = strip_prefix_path(&dl.rel_path, "libraries");
        let shared_path = libraries_dir.join(&shared_rel);
        let legacy_path = install_dir.join(&dl.rel_path);
        let legacy_flat = install_dir.join(&shared_rel);
        let absolute = if shared_path.is_file() {
            shared_path
        } else if legacy_path.is_file() {
            legacy_path
        } else if legacy_flat.is_file() {
            legacy_flat
        } else {
            return Err(AppError::Launch(format!(
                "library is missing ({}); reinstall the game files",
                library.name
            )));
        };
        if seen.insert(absolute.clone()) {
            classpath_paths.push(absolute);
        }
    }
    Ok(classpath_paths)
}
