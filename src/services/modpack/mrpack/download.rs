use crate::domain::errors::AppResult;
use crate::services::minecraft::downloads::{download_file, verify_sha1};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex};

use super::hashes::verify_sha512;
use super::paths::validate_pack_path;
use super::types::{PackFile, PackProgress, SelectedHash, DOWNLOAD_WORKERS};
use crate::platform::filesystem::safe_join;

/// Outcome of the download phase.
#[derive(Debug, Default)]
pub(crate) struct DownloadOutcome {
    pub(crate) installed: usize,
    pub(crate) skipped: usize,
    pub(crate) installed_bytes: u64,
    pub(crate) failures: Vec<super::types::FileFailure>,
}

enum FileDisposition {
    Installed(u64),
    Skipped(u64),
}

/// True when the destination already holds exactly this file.
fn file_matches(dest: &Path, hash: &SelectedHash, file_size: Option<u64>) -> AppResult<bool> {
    if !dest.is_file() {
        return Ok(false);
    }
    if let Some(expected) = file_size {
        let len = std::fs::metadata(dest).map(|meta| meta.len())?;
        if len != expected {
            return Ok(false);
        }
    }
    match hash {
        SelectedHash::Sha512(expected) => verify_sha512(dest, expected),
        SelectedHash::Sha1(expected) => verify_sha1(dest, expected),
    }
}

/// Confirm a fresh download: size first, then SHA-512 when selected.
/// (SHA-1 was already verified while streaming inside the downloader.)
fn confirm_download(dest: &Path, file: &PackFile) -> Result<u64, String> {
    let len = std::fs::metadata(dest)
        .map(|meta| meta.len())
        .map_err(|e| format!("cannot stat downloaded file {}: {e}", file.path))?;
    if let Some(expected) = file.file_size {
        if len != expected {
            return Err(format!(
                "size mismatch for {}: expected {expected} bytes, got {len}",
                file.path
            ));
        }
    }
    if let Some(SelectedHash::Sha512(expected)) = &file.hash {
        let ok = verify_sha512(dest, expected).map_err(|e| e.to_string())?;
        if !ok {
            return Err(format!("sha512 mismatch for {}", file.path));
        }
    }
    Ok(len)
}

/// Download one file, trying each mirror URL in order. Never leaves a
/// rejected file behind: partials are deleted before the next attempt.
fn process_file(game_dir: &Path, file: &PackFile) -> Result<FileDisposition, String> {
    let relative = validate_pack_path(&file.path).map_err(|e| e.to_string())?;
    let dest = safe_join(game_dir, &relative).map_err(|e| e.to_string())?;
    if dest.is_file() {
        if let Some(hash) = &file.hash {
            match file_matches(&dest, hash, file.file_size) {
                Ok(true) => {
                    let bytes = file
                        .file_size
                        .unwrap_or_else(|| dest.metadata().map(|meta| meta.len()).unwrap_or(0));
                    return Ok(FileDisposition::Skipped(bytes));
                }
                Ok(false) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
    }
    let Some(hash) = &file.hash else {
        return Err(format!("no usable sha512 or sha1 hash for {}", file.path));
    };
    let sha1 = match hash {
        SelectedHash::Sha1(value) => Some(value.as_str()),
        SelectedHash::Sha512(_) => None,
    };
    let mut last_error = "no download attempted".to_string();
    for url in &file.downloads {
        match download_file(game_dir, &relative, url, sha1) {
            Ok(_) => match confirm_download(&dest, file) {
                Ok(bytes) => return Ok(FileDisposition::Installed(bytes)),
                Err(e) => {
                    last_error = e;
                    let _ = std::fs::remove_file(&dest);
                }
            },
            Err(e) => {
                last_error = e.to_string();
            }
        }
    }
    let _ = std::fs::remove_file(&dest);
    Err(format!(
        "all {} download(s) failed for {}: {last_error}",
        file.downloads.len(),
        file.path
    ))
}

/// Worker side download loop: 1 to 8 threads pull files from a shared queue.
/// Progress ticks go out over `ticks`; the caller drains them on its own
/// thread, so the progress callback needs no Send or Sync bound.
pub(crate) fn download_all(
    game_dir: PathBuf,
    files: Vec<PackFile>,
    ticks: mpsc::Sender<PackProgress>,
) -> DownloadOutcome {
    let bytes_total: u64 = files
        .iter()
        .filter_map(|file| file.file_size)
        .fold(0u64, |total, size| total.saturating_add(size));
    let mut outcome = DownloadOutcome::default();
    if files.is_empty() {
        return outcome;
    }
    let queue: Mutex<VecDeque<usize>> = Mutex::new((0..files.len()).collect());
    let state = Mutex::new(PackProgress {
        files_done: 0,
        files_total: files.len(),
        bytes_done: 0,
        bytes_total,
    });
    let counts = Mutex::new(DownloadOutcome::default());
    let failures = Mutex::new(Vec::new());
    let workers = files.len().clamp(1, DOWNLOAD_WORKERS);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = {
                        let Ok(mut queue) = queue.lock() else {
                            break;
                        };
                        let Some(index) = queue.pop_front() else {
                            break;
                        };
                        index
                    };
                    let file = &files[index];
                    let result = process_file(&game_dir, file);
                    let progress = {
                        let Ok(mut state) = state.lock() else {
                            break;
                        };
                        match result {
                            Ok(FileDisposition::Installed(bytes)) => {
                                if let Ok(mut counts) = counts.lock() {
                                    counts.installed += 1;
                                }
                                state.bytes_done = state.bytes_done.saturating_add(bytes);
                            }
                            Ok(FileDisposition::Skipped(bytes)) => {
                                if let Ok(mut counts) = counts.lock() {
                                    counts.skipped += 1;
                                }
                                state.bytes_done = state.bytes_done.saturating_add(bytes);
                            }
                            Err(error) => {
                                if let Ok(mut failures) = failures.lock() {
                                    failures.push(super::types::FileFailure {
                                        path: file.path.clone(),
                                        error,
                                    });
                                }
                            }
                        }
                        state.files_done += 1;
                        state.clone()
                    };
                    // The receiver going away only means the caller stopped
                    // listening; the downloads themselves still count.
                    let _ = ticks.send(progress);
                }
            });
        }
    });
    // A poisoned mutex here would already have broken the loop above; the
    // zero fallback is safe, never a panic.
    let counts = counts
        .lock()
        .map(|counts| (counts.installed, counts.skipped))
        .unwrap_or((0, 0));
    outcome.installed = counts.0;
    outcome.skipped = counts.1;
    outcome.failures = failures.lock().map(|list| list.clone()).unwrap_or_default();
    outcome.installed_bytes = state.lock().map(|state| state.bytes_done).unwrap_or(0);
    outcome
}
