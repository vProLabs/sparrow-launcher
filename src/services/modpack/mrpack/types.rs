use crate::domain::game::LoaderKind;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::collections::HashMap;
use std::path::PathBuf;

pub(crate) const INDEX_NAME: &str = "modrinth.index.json";
pub(crate) const OVERRIDES_DIR: &str = "overrides/";
pub(crate) const CLIENT_OVERRIDES_DIR: &str = "client-overrides/";
pub(crate) const SERVER_OVERRIDES_DIR: &str = "server-overrides/";
/// Largest single override entry accepted from the zip. Pack downloads are
/// capped by the shared downloader; overrides carry no declared size, so this
/// is the zip bomb hygiene cap for that path.
pub(crate) const MAX_OVERRIDE_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// Hosts accepted silently. Anything else is installed anyway (third party
/// mirrors are legal packs) but reported in warnings for the UI to surface.
pub(crate) const TRUSTED_DOWNLOAD_HOSTS: &[&str] = &["cdn.modrinth.com", "edge.forgecdn.net"];
/// Download workers for pack files (research recommends 4 to 8).
pub(crate) const DOWNLOAD_WORKERS: usize = 8;

/// Parsed `modrinth.index.json`. Field renames are camelCase per the format.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackIndex {
    pub format_version: u32,
    pub game: String,
    pub version_id: String,
    pub name: String,
    pub summary: Option<String>,
    #[serde(default)]
    pub files: Vec<MrpackFile>,
    #[serde(default)]
    pub dependencies: HashMap<String, String>,
}

impl Borrow<HashMap<String, String>> for MrpackIndex {
    fn borrow(&self) -> &HashMap<String, String> {
        &self.dependencies
    }
}

/// One downloadable file entry of the index.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackFile {
    pub path: String,
    #[serde(default)]
    pub hashes: HashMap<String, String>,
    pub env: Option<HashMap<String, String>>,
    #[serde(default)]
    pub downloads: Vec<String>,
    pub file_size: Option<u64>,
}

/// A file entry that survived client side filtering, ready to download.
/// Entries without a usable hash stay in the list with `hash: None` so the
/// caller sees every path; the installer records them as per file failures
/// without touching the network.
#[derive(Debug, Clone)]
pub struct PackFile {
    /// Forward slash destination, relative to the game dir.
    pub path: String,
    pub downloads: Vec<String>,
    pub hash: Option<SelectedHash>,
    pub file_size: Option<u64>,
    /// True when the index marked the client env as optional. Installed
    /// enabled (matching the official app), counted for the report.
    pub optional: bool,
}

/// Hash selected for a file: SHA-512 preferred, SHA-1 fallback.
#[derive(Debug, Clone)]
pub enum SelectedHash {
    Sha512(String),
    Sha1(String),
}

/// Loader spelling used by the pack UI layer. Identical to
/// [`LoaderKind`](crate::domain::game::LoaderKind).
pub type PackLoader = LoaderKind;

/// Runtime asked for by the pack, in Sparrow loader terms. Quilt has no
/// installer, so it resolves to vanilla with `quilt_present` set and the
/// caller warns and continues with just the pack files. Both version fields
/// carry the same value under the two historical names.
#[derive(Debug, Clone)]
pub struct ResolvedRuntime {
    pub minecraft_version: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    pub quilt_present: bool,
    pub warnings: Vec<String>,
}

/// Non fatal findings of [`crate::services::modpack::mrpack::classify_files`].
/// The UI sets the two presence flags after its own checks and renders the
/// rest as one note.
#[derive(Debug, Clone, Default)]
pub struct PackWarnings {
    pub quilt_present: bool,
    pub untrusted_hosts: Vec<String>,
    pub skipped_server_only: usize,
    pub server_overrides_present: bool,
    pub optional_files: usize,
    /// Free form notes (unknown env values). Rendered by future UI.
    pub other: Vec<String>,
}

/// One file that could not be installed, with the reason attached.
#[derive(Debug, Clone)]
pub struct FileFailure {
    pub path: String,
    pub error: String,
}

/// Result of [`crate::services::modpack::mrpack::filter_client_files`].
#[derive(Debug)]
pub struct FilteredFiles {
    pub files: Vec<PackFile>,
    /// Index shape notes (unknown env values). Transport notes (untrusted
    /// hosts, override skips) are reported by the installer instead, so the
    /// two notes the UI shows never repeat each other.
    pub warnings: Vec<String>,
    pub server_only_skipped: usize,
    pub optional_paths: Vec<String>,
    /// Entries unusable on their own (no hash, no download URL). Reported,
    /// never fatal to the whole import.
    pub rejected: Vec<FileFailure>,
}

/// File plus byte progress snapshot passed to the progress callback.
#[derive(Debug, Clone, Default)]
pub struct PackProgress {
    pub files_done: usize,
    pub files_total: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

/// Outcome of the override extraction phase.
#[derive(Debug, Default)]
pub struct OverrideOutcome {
    pub extracted: usize,
    pub server_entries_ignored: usize,
}

/// Meta persisted next to the instance for future update detection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackMeta {
    pub name: String,
    pub version_id: String,
    pub minecraft_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
}

/// Full report of [`crate::services::modpack::mrpack::install_pack_files`].
#[derive(Debug)]
pub struct PackInstallReport {
    pub runtime: ResolvedRuntime,
    pub files_installed: usize,
    pub files_skipped: usize,
    pub optional_installed: Vec<String>,
    pub server_only_skipped: usize,
    pub overrides_extracted: usize,
    pub server_overrides_ignored: usize,
    pub failures: Vec<FileFailure>,
    pub warnings: Vec<String>,
    pub meta_path: PathBuf,
}

/// The index plus its raw bytes and the optional single top level dir prefix
/// (for repacked zips that nest everything one folder deep).
#[derive(Debug)]
pub struct MrpackPackage {
    pub index: MrpackIndex,
    pub index_bytes: Vec<u8>,
    pub prefix: Option<String>,
}

/// Client side decision for one index file entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientFileDecision {
    Install,
    Skip,
    InstallOptional,
}

/// Hash algorithm chosen for a file entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha512,
    Sha1,
}
