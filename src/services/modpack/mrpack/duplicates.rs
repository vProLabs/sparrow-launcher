use crate::domain::errors::{AppError, AppResult};
use std::collections::HashMap;

use super::types::{MrpackFile, PackFile};

/// Canonical dedup key: strip leading `./` segments and one trailing
/// `.disabled` suffix.
pub fn canonical_pack_key(path: &str) -> String {
    let mut key = path;
    while let Some(rest) = key.strip_prefix("./") {
        key = rest;
    }
    key.strip_suffix(".disabled").unwrap_or(key).to_string()
}

/// Canonical keys of paths occurring more than once, first occurrence order.
pub fn find_duplicate_paths(files: &[MrpackFile]) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for file in files {
        let key = canonical_pack_key(&file.path);
        let count = counts.entry(key.clone()).or_insert(0);
        *count += 1;
        if *count == 2 {
            order.push(key);
        }
    }
    order
}

/// Fail the import when two entries resolve to the same destination,
/// including the `x` versus `x.disabled` collision the official app rejects.
pub fn check_duplicate_paths(files: &[PackFile]) -> AppResult<()> {
    let mut seen: HashMap<String, &str> = HashMap::new();
    for file in files {
        let mut keys = vec![file.path.clone(), without_disabled_suffix(&file.path)];
        keys.sort();
        keys.dedup();
        for key in keys {
            if let Some(first) = seen.insert(key, file.path.as_str()) {
                return Err(AppError::Integrity(format!(
                    "duplicate pack path: {first} and {}",
                    file.path
                )));
            }
        }
    }
    Ok(())
}

fn without_disabled_suffix(path: &str) -> String {
    path.strip_suffix(".disabled").unwrap_or(path).to_string()
}
