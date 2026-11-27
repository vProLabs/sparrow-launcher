use crate::domain::errors::AppResult;
use std::collections::HashMap;

use super::hashes::select_hash;
use super::hosts::{host_is_trusted, host_of};
use super::paths::validate_pack_path;
use super::types::{
    ClientFileDecision, FileFailure, FilteredFiles, MrpackFile, MrpackIndex, PackFile, PackWarnings,
};

/// Split index files for a client install: skip `env.client ==
/// unsupported`, flag `optional`, collect untrusted mirror hosts. Every kept
/// entry is returned (even without hash or URLs) so the caller sees all
/// paths; unusable entries fail per file at install time.
pub fn classify_files(files: &[MrpackFile]) -> (Vec<PackFile>, PackWarnings) {
    let mut warnings = PackWarnings::default();
    let mut out = Vec::with_capacity(files.len());
    for entry in files {
        let client_env = entry
            .env
            .as_ref()
            .and_then(|env| env.get("client"))
            .map(String::as_str)
            .unwrap_or("required");
        if client_env == "unsupported" {
            warnings.skipped_server_only += 1;
            continue;
        }
        let optional = client_env == "optional";
        if optional {
            warnings.optional_files += 1;
        } else if client_env != "required" {
            warnings.other.push(format!(
                "unknown client env value {client_env:?} for {}, installing as required",
                entry.path
            ));
        }
        for url in &entry.downloads {
            if let Some(host) = host_of(url) {
                if !host_is_trusted(&host) && !warnings.untrusted_hosts.contains(&host) {
                    warnings.untrusted_hosts.push(host);
                }
            }
        }
        out.push(PackFile {
            path: entry.path.clone(),
            downloads: entry.downloads.clone(),
            hash: select_hash(&entry.hashes).ok(),
            file_size: entry.file_size,
            optional,
        });
    }
    (out, warnings)
}

/// Keep the files a client install needs. An invalid destination path fails
/// the whole import (security); entries without a usable hash or without a
/// download URL are collected as rejected instead of failing the import.
pub fn filter_client_files(index: &MrpackIndex) -> AppResult<FilteredFiles> {
    let (files, warnings) = classify_files(&index.files);
    let mut out = FilteredFiles {
        files: Vec::with_capacity(files.len()),
        warnings: warnings.other.clone(),
        server_only_skipped: warnings.skipped_server_only,
        optional_paths: Vec::new(),
        rejected: Vec::new(),
    };
    for file in files {
        validate_pack_path(&file.path)?;
        if file.hash.is_none() {
            out.rejected.push(FileFailure {
                path: file.path.clone(),
                error: "file entry has no usable sha512 or sha1 hash".to_string(),
            });
            continue;
        }
        if file.downloads.is_empty() {
            out.rejected.push(FileFailure {
                path: file.path.clone(),
                error: "file entry has no download URL".to_string(),
            });
            continue;
        }
        if file.optional {
            out.optional_paths.push(file.path.clone());
        }
        out.files.push(file);
    }
    Ok(out)
}

/// Decide what a client install does with one `env` map: missing or
/// `required` installs, `unsupported` skips, `optional` installs enabled,
/// anything else installs as required.
pub fn decide_client_file(env: Option<&HashMap<String, String>>) -> ClientFileDecision {
    match env.and_then(|env| env.get("client")).map(String::as_str) {
        None | Some("required") => ClientFileDecision::Install,
        Some("unsupported") => ClientFileDecision::Skip,
        Some("optional") => ClientFileDecision::InstallOptional,
        Some(_) => ClientFileDecision::Install,
    }
}

/// Split files into (install, skipped server only, notes). Notes name every
/// optional file installed enabled. Unlike [`filter_client_files`] this never
/// fails: entries without hash or URLs stay in the install list for the
/// caller (or per file failure) to handle.
pub fn filter_files_for_client(
    files: &[MrpackFile],
) -> (Vec<MrpackFile>, Vec<MrpackFile>, Vec<String>) {
    let mut install = Vec::new();
    let mut skipped = Vec::new();
    let mut notes = Vec::new();
    for file in files {
        match decide_client_file(file.env.as_ref()) {
            ClientFileDecision::Skip => skipped.push(file.clone()),
            ClientFileDecision::Install => install.push(file.clone()),
            ClientFileDecision::InstallOptional => {
                notes.push(format!("optional file {} installed enabled", file.path));
                install.push(file.clone());
            }
        }
    }
    (install, skipped, notes)
}
