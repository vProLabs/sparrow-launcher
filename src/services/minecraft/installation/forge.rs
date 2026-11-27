//! Forge and NeoForge installs through official installers.

use super::download::{download_all, resolve_download_sha1, write_text_atomic};
use super::install::install_version;
use super::tasks::{push_task, strip_prefix_path, DownloadTask, InstallSummary};
use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::downloads::download_file;
use crate::services::minecraft::metadata::{parse_version_json, RuleTarget, VersionJson};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[allow(clippy::too_many_arguments)]
pub(crate) fn install_forge_like(
    install_dir: &Path,
    libraries_dir: &Path,
    assets_dir: &Path,
    shared_versions_dir: &Path,
    mc_version: &str,
    mc_version_url: Option<&str>,
    kind: &str,
    loader_ver: &str,
    report: &mut dyn FnMut(&str, f32),
) -> AppResult<InstallSummary> {
    // Install vanilla base first.
    report("Installing vanilla base files", 0.02);
    let mut summary = install_version(
        install_dir,
        libraries_dir,
        assets_dir,
        mc_version,
        mc_version_url,
        report,
    )?;
    let vanilla_json = install_dir.join("version.json");
    if vanilla_json.is_file() {
        let _ = fs::copy(
            &vanilla_json,
            shared_versions_dir.join(format!("{mc_version}.json")),
        );
    }

    report("Downloading loader installer", 0.70);
    let (installer_url, _version_id) = match kind {
        "forge" => (
            format!(
                "https://maven.minecraftforge.net/net/minecraftforge/forge/{mc_version}-{loader_ver}/forge-{mc_version}-{loader_ver}-installer.jar"
            ),
            format!("{mc_version}-forge-{loader_ver}"),
        ),
        "neoforge" => (
            format!(
                "https://maven.neoforged.net/releases/net/neoforged/neoforge/{loader_ver}/neoforge-{loader_ver}-installer.jar"
            ),
            format!("neoforge-{loader_ver}"),
        ),
        _ => return Err(AppError::InvalidInput(format!("unknown loader kind: {kind}"))),
    };

    let tmp_dir = install_dir.join(".installer_tmp");
    if tmp_dir.exists() {
        let _ = fs::remove_dir_all(&tmp_dir);
    }
    fs::create_dir_all(&tmp_dir)?;
    let installer_path = tmp_dir.join("installer.jar");
    download_file(&tmp_dir, Path::new("installer.jar"), &installer_url, None)?;

    // Prepare a fake Minecraft dir that uses our shared dirs via symlink/copy structure.
    let mc_dir = tmp_dir.join("mc");
    fs::create_dir_all(&mc_dir)?;
    // launcher_profiles.json required by installer
    let profiles = r#"{"profiles":{},"selectedProfile":"","clientToken":"","authenticationDatabase":{},"launcherVersion":{"name":"Sparrow","format":21}}"#;
    fs::write(mc_dir.join("launcher_profiles.json"), profiles)?;

    // Link shared libraries/versions/assets into mc_dir so installer reuses them.
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(libraries_dir, mc_dir.join("libraries"));
        let _ = std::os::unix::fs::symlink(assets_dir, mc_dir.join("assets"));
        // versions dir: real dir so we can place vanilla jar/json; symlink individual files
        fs::create_dir_all(mc_dir.join("versions"))?;
    }
    #[cfg(not(unix))]
    {
        let _ = fs::create_dir_all(mc_dir.join("libraries"));
        let _ = fs::create_dir_all(mc_dir.join("assets"));
        let _ = fs::create_dir_all(mc_dir.join("versions"));
    }
    // Provide vanilla version jar/json where installers expect them.
    let vanilla_ver_dir = mc_dir.join("versions").join(mc_version);
    fs::create_dir_all(&vanilla_ver_dir)?;
    let src_jar = install_dir.join("client.jar");
    let dst_jar = vanilla_ver_dir.join(format!("{mc_version}.jar"));
    if src_jar.is_file() && !dst_jar.exists() {
        #[cfg(unix)]
        {
            let _ = std::os::unix::fs::symlink(&src_jar, &dst_jar);
        }
        #[cfg(not(unix))]
        {
            let _ = fs::copy(&src_jar, &dst_jar);
        }
    }
    // vanilla json from shared cache or install dir
    let vanilla_json_src = shared_versions_dir.join(format!("{mc_version}.json"));
    let vanilla_json_src = if vanilla_json_src.is_file() {
        vanilla_json_src
    } else {
        install_dir.join("version.json")
    };
    let dst_json = vanilla_ver_dir.join(format!("{mc_version}.json"));
    if vanilla_json_src.is_file() && !dst_json.exists() {
        let _ = fs::copy(&vanilla_json_src, &dst_json);
    }

    report("Running loader installer (this may take a while)", 0.75);
    let java = crate::services::java::find_compatible_java(8)
        .or_else(|_| crate::services::java::find_compatible_java(17))
        .or_else(|_| crate::services::java::find_compatible_java(21))
        .map(|r| r.path)
        .map_err(|e| AppError::Launch(format!("Java required for {kind} installer: {e}")))?;

    let status = std::process::Command::new(&java)
        .arg("-jar")
        .arg(&installer_path)
        .arg("--installClient")
        .arg(&mc_dir)
        .current_dir(&tmp_dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| AppError::Launch(format!("failed to run {kind} installer: {e}")))?;
    if !status.success() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(AppError::Launch(format!(
            "{kind} installer failed with status {status}. Ensure Java is installed and try again."
        )));
    }

    // Find the produced version json in mc_dir/versions
    report("Finalizing loader installation", 0.95);
    let mut found_json: Option<PathBuf> = None;
    let versions_dir = mc_dir.join("versions");
    if let Ok(entries) = fs::read_dir(&versions_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let candidate = p.join(format!("{}.json", e.file_name().to_string_lossy()));
                if candidate.is_file() {
                    // Prefer one that contains loader_ver or looks like loader
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.contains(loader_ver) || name.contains(kind) {
                        found_json = Some(candidate);
                        break;
                    }
                    if found_json.is_none() {
                        found_json = Some(candidate);
                    }
                }
            }
        }
    }
    let Some(loader_json_path) = found_json else {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(AppError::Launch(format!(
            "{kind} installer completed but no version JSON was produced in {}",
            versions_dir.display()
        )));
    };
    let loader_json_text = fs::read_to_string(&loader_json_path)?;
    let loader_json: VersionJson = parse_version_json(&loader_json_text)?;
    // Write loader json as install version.json
    write_text_atomic(&install_dir.join("version.json"), &loader_json_text)?;
    // Cache it
    let _ = fs::copy(
        &loader_json_path,
        shared_versions_dir.join(format!("{}.json", loader_json.id)),
    );

    // Ensure loader libraries are downloaded (installer should have done it, but be safe)
    let target = RuleTarget::current();
    let mut tasks: Vec<DownloadTask> = Vec::new();
    let mut seen: HashMap<PathBuf, ()> = HashMap::new();
    for lib in loader_json.allowed_libraries(&target) {
        let dl = lib.download(None)?.ok_or_else(|| {
            AppError::Integrity(format!(
                "Loader library '{}' has no download source",
                lib.name
            ))
        })?;
        let rel = strip_prefix_path(dl.rel_path, "libraries");
        let sha1 = resolve_download_sha1(&dl.url, &dl.sha1)?;
        push_task(&mut tasks, &mut seen, libraries_dir, rel, dl.url, sha1);
    }
    if !tasks.is_empty() {
        let (dl, skip) = download_all(&tasks, |done, total, _| {
            let fraction = 0.96 + 0.04 * (done as f32 / total.max(1) as f32);
            report(&format!("Loader libraries {done}/{total}"), fraction);
        })?;
        summary.files_downloaded += dl;
        summary.files_skipped += skip;
    }

    let _ = fs::remove_dir_all(&tmp_dir);
    report(&format!("{kind} install complete"), 1.0);
    Ok(summary)
}
