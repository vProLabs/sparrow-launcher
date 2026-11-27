use crate::domain::errors::{AppError, AppResult};
use std::io::Read;
use std::path::Path;

use super::paths::validate_pack_path;
use super::types::{MrpackIndex, MrpackPackage, INDEX_NAME};

/// Parse and validate raw index bytes.
pub fn parse_index(bytes: &[u8]) -> AppResult<MrpackIndex> {
    let index: MrpackIndex = serde_json::from_slice(bytes)
        .map_err(|e| AppError::InvalidInput(format!("invalid modrinth.index.json: {e}")))?;
    if index.format_version != 1 {
        return Err(AppError::Integrity(format!(
            "unsupported pack formatVersion {} (expected 1)",
            index.format_version
        )));
    }
    if index.game != "minecraft" {
        return Err(AppError::Integrity(format!(
            "unsupported pack game {:?} (expected \"minecraft\")",
            index.game
        )));
    }
    Ok(index)
}

/// Open the `.mrpack` zip and read the index, trying the archive root first
/// and falling back to a single top level dir containing the index.
pub fn read_package(mrpack_path: &Path) -> AppResult<MrpackPackage> {
    let file = std::fs::File::open(mrpack_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        AppError::InvalidInput(format!("cannot read mrpack {}: {e}", mrpack_path.display()))
    })?;
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let (entry_name, prefix) = find_index_entry(&names, mrpack_path)?;
    let mut bytes = Vec::new();
    archive
        .by_name(&entry_name)
        .map_err(|e| AppError::InvalidInput(format!("cannot read {entry_name} from mrpack: {e}")))?
        .read_to_end(&mut bytes)?;
    let index = parse_index(&bytes)?;
    Ok(MrpackPackage {
        index,
        index_bytes: bytes,
        prefix,
    })
}

/// Same as [`read_package`], returning the index plus the prefix (None for
/// root) for the override scan.
pub fn read_index_from_zip(mrpack_path: &Path) -> AppResult<(MrpackIndex, Option<String>)> {
    let package = read_package(mrpack_path)?;
    Ok((package.index, package.prefix))
}

/// Locate the index entry name plus the optional top level prefix.
pub(crate) fn find_index_entry(
    names: &[String],
    mrpack_path: &Path,
) -> AppResult<(String, Option<String>)> {
    if names.iter().any(|name| name == INDEX_NAME) {
        return Ok((INDEX_NAME.to_string(), None));
    }
    let mut prefixes: Vec<String> = Vec::new();
    let mut candidate: Option<String> = None;
    for name in names {
        let Some(rest) = name.strip_suffix(INDEX_NAME) else {
            continue;
        };
        // Expect exactly `<prefix>/modrinth.index.json` with a sane prefix.
        let Some(prefix) = rest.strip_suffix('/') else {
            continue;
        };
        if prefix.is_empty() || prefix.contains('/') {
            continue;
        }
        if validate_pack_path(prefix).is_err() {
            return Err(AppError::Integrity(format!(
                "unsafe pack manifest location {name:?} in {}",
                mrpack_path.display()
            )));
        }
        if !prefixes.iter().any(|seen| seen == prefix) {
            prefixes.push(prefix.to_string());
        }
        if candidate.is_none() {
            candidate = Some(name.clone());
        }
    }
    match (candidate, prefixes.len()) {
        (Some(entry), 1) => Ok((entry, prefixes.pop())),
        (_, 0) => Err(AppError::InvalidInput(format!(
            "no pack manifest found in {}",
            mrpack_path.display()
        ))),
        _ => Err(AppError::InvalidInput(format!(
            "ambiguous pack manifest location in {}: {prefixes:?}",
            mrpack_path.display()
        ))),
    }
}

/// Pure index entry lookup over entry names: root first, else the single
/// top level dir containing the index. None when missing or ambiguous.
pub fn find_index_entry_name(names: &[String]) -> Option<String> {
    if names.iter().any(|name| name == INDEX_NAME) {
        return Some(INDEX_NAME.to_string());
    }
    let mut prefix: Option<String> = None;
    for name in names {
        let rest = name.strip_suffix(INDEX_NAME)?;
        let candidate = rest.strip_suffix('/')?;
        if candidate.is_empty() || candidate.contains('/') {
            continue;
        }
        if validate_pack_path(candidate).is_err() {
            return None;
        }
        match &prefix {
            Some(seen) if seen == candidate => {}
            Some(_) => return None,
            None => prefix = Some(candidate.to_string()),
        }
    }
    let top = prefix?;
    Some(format!("{top}/{INDEX_NAME}"))
}

/// Parse, validate, and lint the index text: format version, game, a usable
/// minecraft dependency, duplicate paths. Returns the index plus forward
/// compat warnings (unknown dependency keys).
pub fn parse_and_validate_index(text: &str) -> AppResult<(MrpackIndex, Vec<String>)> {
    let index = parse_index(text.as_bytes())?;
    if index
        .dependencies
        .get("minecraft")
        .is_none_or(|version| version.trim().is_empty())
    {
        return Err(AppError::Integrity(
            "mrpack index is missing the minecraft dependency".to_string(),
        ));
    }
    let duplicates = super::duplicates::find_duplicate_paths(&index.files);
    if !duplicates.is_empty() {
        return Err(AppError::Integrity(format!(
            "duplicate pack paths: {}",
            duplicates.join(", ")
        )));
    }
    let mut warnings = Vec::new();
    for key in index.dependencies.keys() {
        if !matches!(
            key.as_str(),
            "minecraft" | "fabric-loader" | "forge" | "neoforge" | "neo-forge" | "quilt-loader"
        ) {
            warnings.push(format!("unknown dependency {key:?}, ignoring"));
        }
    }
    Ok((index, warnings))
}
