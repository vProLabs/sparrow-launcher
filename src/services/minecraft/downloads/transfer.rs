//! HTTPS download with staging, hashing, and stale part cleanup.

use super::{
    DownloadResult, CONNECT_TIMEOUT, MAX_DOWNLOAD_BYTES, READ_TIMEOUT, RESPONSE_TIMEOUT,
    STALE_PART_AGE,
};
use crate::domain::errors::{AppError, AppResult};
use crate::platform::filesystem::safe_join;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

/// Download `url` into `dest` (resolved under `base_dir`) with mandatory SHA-1
/// verification for game content.
///
/// Only `https://` URLs are accepted and redirects are restricted to HTTPS, so
/// a plaintext downgrade cannot inject content. `dest` is validated as a child
/// of `base_dir` because asset/library names eventually come from metadata.
pub fn download_file(
    base_dir: &Path,
    dest: &Path,
    url: &str,
    expected_sha1: Option<&str>,
) -> AppResult<DownloadResult> {
    if !url.starts_with("https://") {
        return Err(AppError::InvalidInput(format!(
            "refusing non-https download URL: {url}"
        )));
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::InvalidInput(
            "download URL contains whitespace or control characters".into(),
        ));
    }
    if let Some(expected) = expected_sha1 {
        let expected = expected.trim();
        if expected.is_empty() {
            return Err(AppError::Integrity(
                "empty expected sha1 is not allowed".into(),
            ));
        }
        if expected.len() != 40 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AppError::Integrity(format!(
                "malformed expected sha1: {expected}"
            )));
        }
    }
    // Canonicalize the base so a symlinked download root still contains dest.
    fs::create_dir_all(base_dir)?;
    let base = base_dir.canonicalize()?;
    let relative = dest.strip_prefix(base_dir).unwrap_or(dest);
    let dest = safe_join(&base, relative)?;
    let parent = dest
        .parent()
        .ok_or_else(|| AppError::InvalidInput(format!("no parent for {}", dest.display())))?;
    fs::create_dir_all(parent)?;
    let parent = parent.canonicalize()?;
    if !parent.starts_with(&base) {
        return Err(AppError::InvalidInput(format!(
            "download destination escapes the download root: {}",
            dest.display()
        )));
    }
    sweep_stale_parts(&dest);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dest.with_extension(format!("part-{}-{nonce}", std::process::id()));
    let result = (|| -> AppResult<DownloadResult> {
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_connect(Some(CONNECT_TIMEOUT))
                .timeout_recv_response(Some(RESPONSE_TIMEOUT))
                .timeout_per_read(Some(READ_TIMEOUT))
                .https_only(true)
                .max_redirects(5)
                .build(),
        );
        let mut resp = agent
            .get(url)
            .call()
            .map_err(|e| AppError::Network(format!("download failed {url}: {e}")))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(AppError::Network(format!(
                "download failed {url}: HTTP {status}"
            )));
        }
        let mut reader = resp.body_mut().as_reader();
        let mut f = fs::File::create(&tmp)?;
        let mut hasher = Sha1::new();
        let mut buf = [0u8; 8192];
        let mut total = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| AppError::Network(format!("read failed {url}: {e}")))?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > MAX_DOWNLOAD_BYTES {
                return Err(AppError::Integrity(format!(
                    "download exceeds max size ({MAX_DOWNLOAD_BYTES} bytes): {url}"
                )));
            }
            f.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);
        }
        f.sync_all()?;
        drop(f);
        if total == 0 {
            return Err(AppError::Integrity(format!(
                "download produced an empty file: {url}"
            )));
        }
        let sha1_hex = format!("{:x}", hasher.finalize());
        if let Some(expected) = expected_sha1 {
            if !expected.trim().eq_ignore_ascii_case(&sha1_hex) {
                return Err(AppError::Integrity(format!(
                    "sha1 mismatch for {url}: expected {expected}, got {sha1_hex}"
                )));
            }
        }
        fs::rename(&tmp, &dest).map_err(|e| {
            AppError::Io(std::io::Error::new(
                e.kind(),
                format!("finalize {}: {e}", dest.display()),
            ))
        })?;
        Ok(DownloadResult {
            bytes: total,
            sha1: sha1_hex,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Remove `.part-*` siblings left behind by a crashed download of the same file.
fn sweep_stale_parts(dest: &Path) {
    let Some(parent) = dest.parent() else {
        return;
    };
    let Some(stem) = dest.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let prefix = format!("{stem}.part-");
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix) {
            continue;
        }
        // Only delete names this launcher generates (`<stem>.part-<pid>-<nonce>`),
        // never a user file that merely shares the prefix.
        let mut fields = name[prefix.len()..].split('-');
        let digits = |field: Option<&str>| {
            field.is_some_and(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
        };
        if !digits(fields.next()) || !digits(fields.next()) || fields.next().is_some() {
            continue;
        }
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        // Two asset names can share one hash, so another worker (or another
        // launcher instance) may be writing this same destination right now.
        // Only reclaim parts that are old enough to be certainly abandoned.
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .map(|age| age >= STALE_PART_AGE)
            .unwrap_or(false);
        if stale {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_https_before_any_request() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-dl-test-{}",
            crate::domain::id::new_id("p")
        ));
        let err = download_file(&dir, Path::new("x"), "http://example.com/x", None).unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
    }

    #[test]
    fn rejects_urls_with_whitespace_or_control_characters() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-dl-test-{}",
            crate::domain::id::new_id("p")
        ));
        for url in [
            "https://example.com/a b",
            "https://example.com/a\nb",
            "https://example.com/a\tb",
        ] {
            assert!(download_file(&dir, Path::new("x"), url, None).is_err());
        }
    }

    #[test]
    fn rejects_empty_and_malformed_expected_sha1() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-dl-test-{}",
            crate::domain::id::new_id("p")
        ));
        for sha in [
            Some(""),
            Some("   "),
            Some("abc"),
            Some("z".repeat(40).as_str()),
        ] {
            let err =
                download_file(&dir, Path::new("x"), "https://example.com/x", sha).unwrap_err();
            assert!(matches!(err, AppError::Integrity(_)));
        }
    }

    #[test]
    fn rejects_destination_escaping_the_base() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-dl-test-{}",
            crate::domain::id::new_id("p")
        ));
        let err =
            download_file(&dir, Path::new("../escape"), "https://example.com/x", None).unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
    }
}
