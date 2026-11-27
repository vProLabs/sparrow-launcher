//! Modrinth `.mrpack` installer: index parsing plus verified file install.
//!
//! Pipeline (mirrors `docs/research.md` section 5): read the index, filter for
//! the client side, resolve the runtime, download every file with hash
//! verification, extract client overrides, persist meta.
//!
//! The UI drives the flow in `manage_instances.rs`: it reads the index, shows
//! the resolved runtime, creates the instance, installs vanilla plus the
//! loader through the existing pipeline, then calls the installer on a worker
//! thread with a progress callback.
//!
//! Transport reuses [`download_file`](crate::services::minecraft::downloads::download_file)
//! (HTTPS only, timeouts, temp file plus atomic rename, stale part sweep).
//! That helper verifies SHA-1 while streaming, so SHA-1 files are covered
//! end to end by it. SHA-512 files ride the same transport unverified and are
//! checked right after with [`verify_sha512`](crate::services::modpack::mrpack::verify_sha512);
//! a mismatch deletes the file and the next mirror URL is tried. Existing
//! files with a matching hash and size are skipped, which also makes repeated
//! installs cheap.
//!
//! API notes: [`resolve_runtime`](crate::services::modpack::mrpack::resolve_runtime)
//! accepts anything that borrows the dependencies map (the index itself
//! borrows it), and [`PackLoader`](crate::services::modpack::mrpack::PackLoader)
//! is an alias for [`LoaderKind`](crate::domain::game::LoaderKind) so UI match
//! patterns written against either spelling name the same variants.

pub mod download;
pub mod duplicates;
pub mod extract;
pub mod filter;
pub mod hashes;
pub mod hosts;
pub mod index;
pub mod install;
pub mod naming;
pub mod paths;
pub mod runtime;
pub mod types;

#[cfg(test)]
mod tests_common;
#[cfg(test)]
mod tests_filter;
#[cfg(test)]
mod tests_index;
#[cfg(test)]
mod tests_runtime;

pub use duplicates::{canonical_pack_key, check_duplicate_paths, find_duplicate_paths};
pub use extract::{
    extract_overrides, has_server_overrides, list_override_mappings_from_zip_bytes,
    map_override_entry,
};
pub use filter::{
    classify_files, decide_client_file, filter_client_files, filter_files_for_client,
};
pub use hashes::{
    select_expected_hash, validate_file_downloads, verify_bytes_sha1, verify_bytes_sha512,
    verify_bytes_with_hashes, verify_file_or_remove, verify_sha512,
};
pub use index::{
    find_index_entry_name, parse_and_validate_index, parse_index, read_index_from_zip, read_package,
};
pub use install::{install_mrpack_files, install_pack_files, persist_meta};
pub use naming::{dedup_instance_name, instance_name_for_index};
pub use paths::{join_game_dir, resolve_pack_path, validate_pack_path};
pub use runtime::resolve_runtime;
pub use types::{
    ClientFileDecision, FileFailure, FilteredFiles, HashAlgorithm, MrpackFile, MrpackIndex,
    MrpackPackage, OverrideOutcome, PackFile, PackInstallReport, PackLoader, PackMeta,
    PackProgress, PackWarnings, ResolvedRuntime, SelectedHash,
};
