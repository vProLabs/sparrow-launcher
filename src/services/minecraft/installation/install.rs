//! Vanilla install orchestration with loader dispatch.

use super::download::{download_all, write_atomic_file};
use super::extract::extract_zip_safe;
use super::fabric::install_fabric;
use super::forge::install_forge_like;
use super::tasks::{build_game_tasks, strip_prefix_path, DownloadTask, InstallSummary};
use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::metadata::{
    asset_object_rel_path, asset_object_url, parse_asset_index, parse_version_json, RuleTarget,
};
use crate::services::minecraft::versions;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Fetch, verify, and lay out a complete vanilla game installation.
///
/// Files are only written after their SHA-1 matches, existing verified files are
/// reused, and native extraction goes through `extract_zip_safe`. The callback
/// receives stage text and a fraction in `0.0..=1.0`; download batches throttle
/// it to roughly ten updates per second.
pub fn install_version(
    install_dir: &Path,
    libraries_dir: &Path,
    assets_dir: &Path,
    version_id: &str,
    version_url: Option<&str>,
    report: &mut dyn FnMut(&str, f32),
) -> AppResult<InstallSummary> {
    fs::create_dir_all(install_dir)?;
    fs::create_dir_all(libraries_dir)?;
    fs::create_dir_all(assets_dir)?;
    report("Resolving version metadata", 0.01);
    let url = match version_url.map(str::trim).filter(|u| !u.is_empty()) {
        Some(url) => url.to_string(),
        None => versions::fetch_version_url(version_id)?,
    };
    let text = versions::fetch_version_json_text(&url)?;
    let version = parse_version_json(&text)?;
    if version.id != version_id {
        return Err(AppError::Integrity(format!(
            "version metadata id '{}' does not match requested '{version_id}'",
            version.id
        )));
    }
    write_atomic_file(&install_dir.join("version.json"), text.as_bytes())?;

    let target = RuleTarget::current();
    report("Preparing downloads", 0.02);
    let (tasks, native_jars) =
        build_game_tasks(&version, &target, install_dir, libraries_dir, assets_dir)?;

    let mut summary = InstallSummary::default();
    if !tasks.is_empty() {
        let (downloaded, skipped) = download_all(&tasks, |done, total, _| {
            let fraction = 0.03 + 0.32 * (done as f32 / total.max(1) as f32);
            report(&format!("Downloading game files {done}/{total}"), fraction);
        })?;
        summary.files_downloaded += downloaded;
        summary.files_skipped += skipped;
    }

    let index_rel_full = version.asset_index_rel_path()?;
    let index_rel = strip_prefix_path(index_rel_full.clone(), "assets");
    let index_text = fs::read_to_string(assets_dir.join(&index_rel))?;
    let index = parse_asset_index(&index_text)?;
    let mut asset_tasks = Vec::with_capacity(index.objects.len());
    let mut asset_paths: HashMap<PathBuf, ()> = HashMap::new();
    for (name, object) in &index.objects {
        let rel_full = asset_object_rel_path(&object.hash)?;
        let rel = strip_prefix_path(rel_full, "assets");
        if asset_paths.insert(assets_dir.join(&rel), ()).is_some() {
            continue;
        }
        let url = asset_object_url(&object.hash)?;
        asset_tasks.push(DownloadTask {
            base_dir: assets_dir.to_path_buf(),
            rel_path: rel,
            url,
            sha1: object.hash.to_ascii_lowercase(),
        });
        let _ = name;
    }
    summary.assets = asset_tasks.len() as u64;
    if !asset_tasks.is_empty() {
        let (downloaded, skipped) = download_all(&asset_tasks, |done, total, _| {
            let fraction = 0.35 + 0.55 * (done as f32 / total.max(1) as f32);
            report(&format!("Downloading assets {done}/{total}"), fraction);
        })?;
        summary.files_downloaded += downloaded;
        summary.files_skipped += skipped;
    }

    let natives_dir = install_dir.join("natives");
    fs::create_dir_all(&natives_dir)?;
    for (idx, (base, jar_rel)) in native_jars.iter().enumerate() {
        report(
            &format!(
                "Extracting native libraries {}/{}",
                idx + 1,
                native_jars.len()
            ),
            0.90 + 0.07 * (idx as f32 / native_jars.len().max(1) as f32),
        );
        extract_zip_safe(&base.join(jar_rel), &natives_dir)?;
    }
    summary.natives = native_jars.len();

    report("Verifying installation", 0.98);
    require_file(&install_dir.join("version.json"), "version metadata")?;
    require_file(&install_dir.join(version.client_jar_path()), "client jar")?;
    require_file(&assets_dir.join(&index_rel), "asset index")?;
    require_file(&install_dir.join("natives"), "natives directory")?;
    report("Installation complete", 1.0);
    Ok(summary)
}

/// Fast on-disk completeness probe used by Play preflight and auto-repair.
/// Returns human readable reasons; empty means the install looks complete.
/// This mirrors the `require_file` checks above without parsing metadata, so
/// Play can mark `Corrupt` and trigger a repair pass before launching.
pub fn missing_install_files(install_dir: &Path, assets_dir: &Path) -> Vec<String> {
    let mut missing = Vec::new();
    if !install_dir.is_dir() {
        missing.push(format!(
            "install folder is missing ({})",
            install_dir.display()
        ));
        return missing;
    }
    if !install_dir.join("client.jar").is_file() {
        missing.push("client.jar is missing".to_string());
    }
    if !install_dir.join("version.json").is_file() {
        missing.push("version metadata is missing".to_string());
    }
    if !install_dir.join("natives").is_dir() {
        missing.push("natives are missing".to_string());
    }
    if !assets_dir.is_dir() {
        missing.push("shared assets are missing".to_string());
    }
    missing
}

fn require_file(path: &Path, label: &str) -> AppResult<()> {
    if path.is_file() || path.is_dir() {
        Ok(())
    } else {
        Err(AppError::Integrity(format!(
            "{label} is missing after install: {}",
            path.display()
        )))
    }
}

/// Install a Minecraft version with an optional mod loader.
/// Vanilla: normal install. Fabric: fetches Fabric profile JSON.
/// Forge/NeoForge: downloads official installer jar and runs `--installClient`.
#[allow(clippy::too_many_arguments)]
pub fn install_version_with_loader(
    install_dir: &Path,
    libraries_dir: &Path,
    assets_dir: &Path,
    shared_versions_dir: &Path,
    version_id: &str,
    version_url: Option<&str>,
    loader: crate::domain::game::LoaderKind,
    loader_version: Option<&str>,
    report: &mut dyn FnMut(&str, f32),
) -> AppResult<InstallSummary> {
    fs::create_dir_all(shared_versions_dir)?;
    match loader {
        crate::domain::game::LoaderKind::Vanilla => {
            let summary = install_version(
                install_dir,
                libraries_dir,
                assets_dir,
                version_id,
                version_url,
                report,
            )?;
            // Cache vanilla version json for inheritance resolution.
            let vjson = install_dir.join("version.json");
            if vjson.is_file() {
                let cache = shared_versions_dir.join(format!("{version_id}.json"));
                let _ = fs::copy(&vjson, &cache);
            }
            Ok(summary)
        }
        crate::domain::game::LoaderKind::Fabric => {
            let loader_ver = loader_version.ok_or_else(|| {
                AppError::InvalidInput("Fabric loader version is required".into())
            })?;
            install_fabric(
                install_dir,
                libraries_dir,
                assets_dir,
                shared_versions_dir,
                version_id,
                version_url,
                loader_ver,
                report,
            )
        }
        crate::domain::game::LoaderKind::Forge => {
            let loader_ver = loader_version
                .ok_or_else(|| AppError::InvalidInput("Forge version is required".into()))?;
            install_forge_like(
                install_dir,
                libraries_dir,
                assets_dir,
                shared_versions_dir,
                version_id,
                version_url,
                "forge",
                loader_ver,
                report,
            )
        }
        crate::domain::game::LoaderKind::NeoForge => {
            let loader_ver = loader_version
                .ok_or_else(|| AppError::InvalidInput("NeoForge version is required".into()))?;
            install_forge_like(
                install_dir,
                libraries_dir,
                assets_dir,
                shared_versions_dir,
                version_id,
                version_url,
                "neoforge",
                loader_ver,
                report,
            )
        }
    }
}
