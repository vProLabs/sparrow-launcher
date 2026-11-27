//! Fabric install over a vanilla base.

use super::download::{download_all, resolve_download_sha1, write_text_atomic};
use super::install::install_version;
use super::tasks::{push_task, strip_prefix_path, DownloadTask, InstallSummary};
use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::metadata::{parse_version_json, RuleTarget, VersionJson};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[allow(clippy::too_many_arguments)]
pub(crate) fn install_fabric(
    install_dir: &Path,
    libraries_dir: &Path,
    assets_dir: &Path,
    shared_versions_dir: &Path,
    mc_version: &str,
    mc_version_url: Option<&str>,
    loader_ver: &str,
    report: &mut dyn FnMut(&str, f32),
) -> AppResult<InstallSummary> {
    report("Fetching Fabric loader profile", 0.01);
    let profile_url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{mc_version}/{loader_ver}/profile/json"
    );
    let mut resp = ureq::get(&profile_url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .https_only(true)
        .build()
        .call()
        .map_err(|e| AppError::Network(format!("Fabric profile fetch failed: {e}")))?;
    let profile_text = resp
        .body_mut()
        .with_config()
        .limit(10 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("Fabric profile read failed: {e}")))?;
    let profile: VersionJson = parse_version_json(&profile_text)?;
    let parent_id = profile
        .inherits_from
        .clone()
        .ok_or_else(|| AppError::Integrity("Fabric profile missing inheritsFrom".into()))?;

    // Install vanilla base (client, libs, assets, natives). This writes
    // vanilla version.json to install_dir; we restore the Fabric profile after.
    report("Installing vanilla base files", 0.03);
    let mut summary = install_version(
        install_dir,
        libraries_dir,
        assets_dir,
        &parent_id,
        mc_version_url,
        report,
    )?;
    // Cache vanilla parent.
    let vanilla_json = install_dir.join("version.json");
    if vanilla_json.is_file() {
        let _ = fs::copy(
            &vanilla_json,
            shared_versions_dir.join(format!("{parent_id}.json")),
        );
    }

    // Write Fabric profile as the install's version.json.
    write_text_atomic(&install_dir.join("version.json"), &profile_text)?;

    // Download Fabric loader libraries into shared libraries.
    report("Downloading Fabric libraries", 0.92);
    let target = RuleTarget::current();
    let mut tasks: Vec<DownloadTask> = Vec::new();
    let mut seen: HashMap<PathBuf, ()> = HashMap::new();
    for lib in profile.allowed_libraries(&target) {
        let dl = lib.download(None)?.ok_or_else(|| {
            AppError::Integrity(format!(
                "Fabric library '{}' has no download source",
                lib.name
            ))
        })?;
        let rel = strip_prefix_path(dl.rel_path, "libraries");
        let sha1 = resolve_download_sha1(&dl.url, &dl.sha1)?;
        push_task(&mut tasks, &mut seen, libraries_dir, rel, dl.url, sha1);
    }
    if !tasks.is_empty() {
        let (dl, skip) = download_all(&tasks, |done, total, _| {
            let fraction = 0.92 + 0.07 * (done as f32 / total.max(1) as f32);
            report(&format!("Fabric libraries {done}/{total}"), fraction);
        })?;
        summary.files_downloaded += dl;
        summary.files_skipped += skip;
    }
    report("Fabric install complete", 1.0);
    Ok(summary)
}
