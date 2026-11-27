//! Verified file downloads over HTTPS.

pub mod transfer;
pub mod verify;

pub(crate) const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
pub(crate) const RESPONSE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
pub(crate) const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
pub(crate) const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
/// A `.part` file younger than this may belong to a live worker in this or
/// another launcher process; never delete those.
pub(crate) const STALE_PART_AGE: std::time::Duration = std::time::Duration::from_secs(60 * 60);

#[derive(Debug)]
pub struct DownloadResult {
    pub bytes: u64,
    pub sha1: String,
}

pub use transfer::download_file;
pub use verify::{download_absolute, fetch_remote_sha1, verify_sha1};
