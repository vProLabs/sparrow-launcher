//! Hash verification and Maven sidecar fetching.

use super::{download_file, DownloadResult};
use super::{CONNECT_TIMEOUT, READ_TIMEOUT, RESPONSE_TIMEOUT};
use crate::domain::errors::{AppError, AppResult};
use sha1::{Digest, Sha1};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub fn verify_sha1(path: &Path, expected: &str) -> AppResult<bool> {
    if expected.trim().len() != 40 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Integrity(format!("malformed sha1: {expected}")));
    }
    let mut f = fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let got = format!("{:x}", hasher.finalize());
    Ok(got.eq_ignore_ascii_case(expected.trim()))
}

/// Fetch the SHA-1 sidecar a Maven repository publishes next to an artifact
/// (`<url>.sha1`). Fabric profile metadata omits hashes for the loader and
/// intermediary jars, so the sidecar is the only authoritative hash available.
/// Verification stays mandatory instead of downloading those jars unverified.
pub fn fetch_remote_sha1(artifact_url: &str) -> AppResult<String> {
    if !artifact_url.starts_with("https://") {
        return Err(AppError::InvalidInput(format!(
            "refusing non-https hash URL: {artifact_url}"
        )));
    }
    if artifact_url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(AppError::InvalidInput(
            "hash URL contains whitespace or control characters".into(),
        ));
    }
    let sidecar = format!("{artifact_url}.sha1");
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
        .get(&sidecar)
        .call()
        .map_err(|e| AppError::Network(format!("sha1 fetch failed {sidecar}: {e}")))?;
    let text = resp
        .body_mut()
        .with_config()
        .limit(4096)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("sha1 read failed {sidecar}: {e}")))?;
    parse_sha1_sidecar(&text)
        .ok_or_else(|| AppError::Integrity(format!("sha1 sidecar is malformed: {sidecar}")))
}

/// A Maven `.sha1` file holds the hex digest, sometimes followed by the file
/// name. Take the first token and require a full 40 hex characters.
fn parse_sha1_sidecar(text: &str) -> Option<String> {
    let hash = text.split_whitespace().next()?.trim();
    if hash.len() == 40 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hash.to_ascii_lowercase())
    } else {
        None
    }
}

/// Download to an explicitly absent directory: convenience for callers that
/// already hold a trusted absolute path (e.g. cached skin textures).
pub fn download_absolute(
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> AppResult<DownloadResult> {
    let base: PathBuf = dest
        .parent()
        .ok_or_else(|| AppError::InvalidInput(format!("no parent for {}", dest.display())))?
        .to_path_buf();
    let name = dest
        .file_name()
        .ok_or_else(|| AppError::InvalidInput(format!("no file name in {}", dest.display())))?;
    download_file(&base, Path::new(name), url, expected_sha1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_sha1_validates_format_and_content() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-dl-test-{}",
            crate::domain::id::new_id("p")
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f");
        fs::write(&file, b"abc").unwrap();
        assert!(verify_sha1(&file, "a9993e364706816aba3e25717850c26c9cd0d89d").unwrap());
        assert!(!verify_sha1(&file, "0000000000000000000000000000000000000000").unwrap());
        assert!(verify_sha1(&file, "not-a-sha1").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sha1_sidecar_accepts_bare_and_named_forms() {
        let hex = "7c7f9831e9f27b303d5d08decb5f4258a9f03296";
        assert_eq!(parse_sha1_sidecar(hex).as_deref(), Some(hex));
        assert_eq!(
            parse_sha1_sidecar(&format!("{hex}  fabric-loader-0.20.1.jar\n")).as_deref(),
            Some(hex)
        );
        assert_eq!(
            parse_sha1_sidecar(&hex.to_ascii_uppercase()).as_deref(),
            Some(hex)
        );
        assert_eq!(parse_sha1_sidecar("not-a-hash"), None);
        assert_eq!(parse_sha1_sidecar(""), None);
    }
}
