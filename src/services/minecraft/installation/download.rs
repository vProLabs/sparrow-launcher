//! Parallel downloads with retry and atomic writes.

use super::tasks::DownloadTask;
use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::downloads::{download_file, fetch_remote_sha1, verify_sha1};
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const DOWNLOAD_WORKERS: usize = 6;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

enum WorkerMessage {
    File {
        label: String,
        downloaded: bool,
        error: Option<String>,
    },
    Done,
}

/// Run at most six download workers. Each file gets one retry, and existing
/// files that already match their hash are skipped. A failure cancels queued
/// work but lets in-flight workers finish so no thread is leaked.
pub(crate) fn download_all(
    tasks: &[DownloadTask],
    mut progress: impl FnMut(usize, usize, &str),
) -> AppResult<(u64, u64)> {
    let total = tasks.len();
    if total == 0 {
        return Ok((0, 0));
    }
    let queue = Arc::new(Mutex::new(VecDeque::from(tasks.to_vec())));
    let cancel = Arc::new(AtomicBool::new(false));
    let workers = total.min(DOWNLOAD_WORKERS);
    let (tx, rx) = mpsc::channel::<WorkerMessage>();

    for _ in 0..workers {
        let queue = queue.clone();
        let cancel = cancel.clone();
        let tx = tx.clone();
        std::thread::spawn(move || {
            loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let task = match queue.lock() {
                    Ok(mut q) => q.pop_front(),
                    Err(_) => None,
                };
                let Some(task) = task else {
                    break;
                };
                let label = task.rel_path.display().to_string();
                let mut last_error = None;
                let mut downloaded = false;
                for attempt in 0..2 {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    match download_one(&task) {
                        Ok(was_downloaded) => {
                            downloaded = was_downloaded;
                            last_error = None;
                            break;
                        }
                        Err(e) => {
                            last_error = Some(e.to_string());
                            if attempt == 0 {
                                std::thread::sleep(Duration::from_millis(150));
                            }
                        }
                    }
                }
                if let Some(error) = last_error {
                    cancel.store(true, Ordering::Relaxed);
                    let _ = tx.send(WorkerMessage::File {
                        label,
                        downloaded: false,
                        error: Some(error),
                    });
                    break;
                }
                if tx
                    .send(WorkerMessage::File {
                        label,
                        downloaded,
                        error: None,
                    })
                    .is_err()
                {
                    break;
                }
            }
            let _ = tx.send(WorkerMessage::Done);
        });
    }

    let mut done = 0usize;
    let mut finished = 0usize;
    let mut downloaded = 0u64;
    let mut skipped = 0u64;
    let mut first_error: Option<String> = None;
    let mut last_emit = Instant::now()
        .checked_sub(PROGRESS_INTERVAL)
        .unwrap_or_else(Instant::now);
    while finished < workers {
        let message = match rx.recv() {
            Ok(message) => message,
            Err(_) => break,
        };
        match message {
            WorkerMessage::File {
                label,
                downloaded: was_downloaded,
                error,
            } => {
                done += 1;
                if let Some(error) = error {
                    if first_error.is_none() {
                        first_error = Some(format!("{label}: {error}"));
                    }
                    cancel.store(true, Ordering::Relaxed);
                } else if was_downloaded {
                    downloaded += 1;
                } else {
                    skipped += 1;
                }
                if last_emit.elapsed() >= PROGRESS_INTERVAL || done == total {
                    progress(done, total, &label);
                    last_emit = Instant::now();
                }
            }
            WorkerMessage::Done => finished += 1,
        }
    }
    if let Some(error) = first_error {
        return Err(AppError::Network(format!(
            "download failed after retry: {error}"
        )));
    }
    if done != total {
        return Err(AppError::Network(format!(
            "download stopped before every file completed ({done}/{total})"
        )));
    }
    Ok((downloaded, skipped))
}

fn download_one(task: &DownloadTask) -> AppResult<bool> {
    let dest = task.base_dir.join(&task.rel_path);
    if dest.is_file() {
        match verify_sha1(&dest, &task.sha1) {
            Ok(true) => return Ok(false),
            Ok(false) => {}
            Err(e) => {
                return Err(AppError::Integrity(format!(
                    "cannot verify {}: {e}",
                    task.rel_path.display()
                )))
            }
        }
    }
    download_file(&task.base_dir, &task.rel_path, &task.url, Some(&task.sha1))?;
    Ok(true)
}

pub(crate) fn resolve_download_sha1(url: &str, sha1: &str) -> AppResult<String> {
    let sha1 = sha1.trim();
    if sha1.len() == 40 && sha1.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(sha1.to_ascii_lowercase());
    }
    fetch_remote_sha1(url)
}

pub(crate) fn write_atomic_file(dest: &Path, bytes: &[u8]) -> AppResult<()> {
    let parent = dest.parent().ok_or_else(|| {
        AppError::InvalidInput(format!("no parent directory for {}", dest.display()))
    })?;
    fs::create_dir_all(parent)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dest.with_extension(format!("tmp-{}-{nonce}", std::process::id()));
    let result = (|| -> AppResult<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub(crate) fn write_text_atomic(path: &Path, text: &str) -> AppResult<()> {
    write_atomic_file(path, text.as_bytes())
}
