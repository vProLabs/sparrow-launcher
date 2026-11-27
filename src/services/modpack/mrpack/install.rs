use crate::domain::errors::{AppError, AppResult};
use std::path::{Path, PathBuf};

use super::download::download_all;
use super::duplicates::check_duplicate_paths;
use super::extract::extract_overrides;
use super::filter::filter_client_files;
use super::hosts::untrusted_host_warnings;
use super::index::read_package;
use super::paths::validate_pack_path;
use super::runtime::resolve_runtime;
use super::types::{PackFile, PackInstallReport, PackMeta, PackProgress, INDEX_NAME};

/// Persist pack meta plus a copy of the index for future update detection.
pub fn persist_meta(game_dir: &Path, meta: &PackMeta, index_bytes: &[u8]) -> AppResult<PathBuf> {
    let dir = game_dir.join("mrpack");
    std::fs::create_dir_all(&dir)?;
    let meta_json = serde_json::to_vec_pretty(meta)
        .map_err(|e| AppError::InvalidInput(format!("cannot encode pack meta: {e}")))?;
    std::fs::write(dir.join("meta.json"), meta_json)?;
    std::fs::write(dir.join(INDEX_NAME), index_bytes)?;
    Ok(dir)
}

/// Full pack file install into an existing game dir: path guard over every
/// entry, duplicate check, verified concurrent downloads with live progress,
/// client override extraction, meta persist. Returns the report; per file
/// failures only reduce the installed count, they never fail the import.
pub fn install_pack_files(
    mrpack_path: &Path,
    game_dir: &Path,
    on_progress: &impl Fn(PackProgress),
) -> AppResult<PackInstallReport> {
    let package = read_package(mrpack_path)?;
    let filtered = filter_client_files(&package.index)?;
    check_duplicate_paths(&filtered.files)?;
    let runtime = resolve_runtime(&package.index)?;
    let warnings = untrusted_host_warnings(&filtered.files);
    let bytes_total: u64 = filtered
        .files
        .iter()
        .filter_map(|file| file.file_size)
        .fold(0u64, |total, size| total.saturating_add(size));
    on_progress(PackProgress {
        files_done: 0,
        files_total: filtered.files.len(),
        bytes_done: 0,
        bytes_total,
    });
    let (ticks, inbox) = std::sync::mpsc::channel();
    let owned_dir = game_dir.to_path_buf();
    let worker = std::thread::spawn(move || download_all(owned_dir, filtered.files, ticks));
    // The borrowed game dir stays alive here while the worker owns its copy;
    // drain ticks on this thread so the callback needs no thread bounds.
    for tick in inbox {
        on_progress(tick);
    }
    let outcome = worker.join().map_err(|_| {
        AppError::Integrity("pack download worker stopped unexpectedly".to_string())
    })?;
    let overrides = extract_overrides(mrpack_path, package.prefix.as_deref(), game_dir)?;
    let meta = PackMeta {
        name: package.index.name.clone(),
        version_id: package.index.version_id.clone(),
        minecraft_version: runtime.minecraft_version.clone(),
        loader: runtime.loader.as_str().to_string(),
        loader_version: runtime.loader_version.clone(),
    };
    let meta_path = persist_meta(game_dir, &meta, &package.index_bytes)?;
    let mut failures = filtered.rejected;
    failures.extend(outcome.failures);
    Ok(PackInstallReport {
        runtime,
        files_installed: outcome.installed,
        files_skipped: outcome.skipped,
        optional_installed: filtered.optional_paths,
        server_only_skipped: filtered.server_only_skipped,
        overrides_extracted: overrides.extracted,
        server_overrides_ignored: overrides.server_entries_ignored,
        failures,
        warnings,
        meta_path,
    })
}

/// Pack file install driven by pre classified files: path guard over every
/// entry, duplicate check, verified concurrent downloads with stage plus
/// fraction progress, client override extraction, meta persist. Returns the
/// number of files present afterwards (freshly installed plus already
/// matching). Per file failures only reduce that count.
pub fn install_mrpack_files(
    mrpack_path: &Path,
    prefix: &Option<String>,
    pack_files: &[PackFile],
    game_dir: &Path,
    on_progress: &mut dyn FnMut(&str, f32),
) -> AppResult<usize> {
    for file in pack_files {
        validate_pack_path(&file.path)?;
    }
    check_duplicate_paths(pack_files)?;
    on_progress("Downloading pack files", 0.0);
    let (ticks, inbox) = std::sync::mpsc::channel();
    let owned_files = pack_files.to_vec();
    let owned_dir = game_dir.to_path_buf();
    let worker = std::thread::spawn(move || download_all(owned_dir, owned_files, ticks));
    for tick in inbox {
        let fraction = if tick.files_total == 0 {
            1.0
        } else {
            tick.files_done as f32 / tick.files_total.max(1) as f32
        };
        on_progress("Downloading pack files", fraction * 0.85);
    }
    let outcome = worker.join().map_err(|_| {
        AppError::Integrity("pack download worker stopped unexpectedly".to_string())
    })?;
    on_progress("Extracting overrides", 0.9);
    let overrides = extract_overrides(mrpack_path, prefix.as_deref(), game_dir)?;
    let package = read_package(mrpack_path)?;
    let runtime = resolve_runtime(&package.index)?;
    let meta = PackMeta {
        name: package.index.name.clone(),
        version_id: package.index.version_id.clone(),
        minecraft_version: runtime.minecraft_version.clone(),
        loader: runtime.loader.as_str().to_string(),
        loader_version: runtime.loader_version.clone(),
    };
    persist_meta(game_dir, &meta, &package.index_bytes)?;
    let _ = overrides;
    on_progress("Pack import complete", 1.0);
    Ok(outcome.installed + outcome.skipped)
}
