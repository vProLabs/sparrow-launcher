use crate::domain::errors::{AppError, AppResult};
use std::collections::HashMap;

use super::types::SelectedHash;

/// Pick SHA-512 when present and well formed, else SHA-1.
pub(crate) fn select_hash(hashes: &HashMap<String, String>) -> AppResult<SelectedHash> {
    if let Some(value) = hashes.get("sha512") {
        if value.len() == 128 && value.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(SelectedHash::Sha512(value.clone()));
        }
    }
    if let Some(value) = hashes.get("sha1") {
        if value.len() == 40 && value.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(SelectedHash::Sha1(value.clone()));
        }
    }
    Err(AppError::Integrity(
        "file entry has no usable sha512 or sha1 hash".to_string(),
    ))
}

/// Hash algorithm chosen for a file entry.
pub use super::types::HashAlgorithm;

/// Pick SHA-512 when present and well formed, else SHA-1. Returns the
/// algorithm plus the expected hex digest.
pub fn select_expected_hash(
    hashes: &HashMap<String, String>,
) -> AppResult<(HashAlgorithm, String)> {
    match select_hash(hashes)? {
        SelectedHash::Sha512(hex) => Ok((HashAlgorithm::Sha512, hex)),
        SelectedHash::Sha1(hex) => Ok((HashAlgorithm::Sha1, hex)),
    }
}

/// Stream-verify a file against an expected SHA-512 hex digest.
pub fn verify_sha512(path: &std::path::Path, expected: &str) -> AppResult<bool> {
    if expected.len() != 128 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Integrity(format!("malformed sha512: {expected}")));
    }
    let mut file = std::fs::File::open(path)?;
    let mut hasher = sha2::Sha512::new();
    use sha2::Digest;
    use std::io::Read;
    let mut buf = [0u8; 8192];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let got = format!("{:x}", hasher.finalize());
    Ok(got.eq_ignore_ascii_case(expected))
}

/// Verify bytes against an expected SHA-1 hex digest.
pub fn verify_bytes_sha1(data: &[u8], expected: &str) -> AppResult<bool> {
    if expected.len() != 40 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Integrity(format!("malformed sha1: {expected}")));
    }
    let mut hasher = sha1::Sha1::new();
    use sha1::Digest;
    hasher.update(data);
    let got = format!("{:x}", hasher.finalize());
    Ok(got.eq_ignore_ascii_case(expected))
}

/// Verify bytes against an expected SHA-512 hex digest.
pub fn verify_bytes_sha512(data: &[u8], expected: &str) -> AppResult<bool> {
    if expected.len() != 128 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Integrity(format!("malformed sha512: {expected}")));
    }
    let mut hasher = sha2::Sha512::new();
    use sha2::Digest;
    hasher.update(data);
    let got = format!("{:x}", hasher.finalize());
    Ok(got.eq_ignore_ascii_case(expected))
}

/// Verify bytes against the preferred hash of the map (SHA-512 first).
pub fn verify_bytes_with_hashes(data: &[u8], hashes: &HashMap<String, String>) -> AppResult<bool> {
    match select_expected_hash(hashes)? {
        (HashAlgorithm::Sha512, expected) => verify_bytes_sha512(data, &expected),
        (HashAlgorithm::Sha1, expected) => verify_bytes_sha1(data, &expected),
    }
}

/// Verify the file at `path` against the preferred hash; on mismatch delete
/// the file and fail. Used for staged downloads, never leaves a rejected
/// file behind.
pub fn verify_file_or_remove(
    path: &std::path::Path,
    hashes: &HashMap<String, String>,
) -> AppResult<()> {
    let bytes = std::fs::read(path)?;
    if verify_bytes_with_hashes(&bytes, hashes)? {
        Ok(())
    } else {
        let _ = std::fs::remove_file(path);
        Err(AppError::Integrity(format!(
            "hash mismatch for {}",
            path.display()
        )))
    }
}

/// Fail when the entry carries no download URL. The message names the path.
pub fn validate_file_downloads(file: &super::types::MrpackFile) -> AppResult<()> {
    if file.downloads.is_empty() {
        return Err(AppError::InvalidInput(format!(
            "pack file {} has no download URL",
            file.path
        )));
    }
    Ok(())
}
