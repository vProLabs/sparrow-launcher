use std::path::Path;

/// Instance name for an import: the pack name when present, else the zip stem
/// sanitized with version like suffixes stripped (`Pack-1.20.1` to `Pack`).
pub fn instance_name_for_index(name: &str, mrpack_path: &Path) -> String {
    let trimmed = name.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    let stem = mrpack_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("modpack");
    let candidate = sanitize_instance_name(&strip_version_suffix(stem));
    if candidate.is_empty() {
        "modpack".to_string()
    } else {
        candidate
    }
}

/// Deduplicate against existing instance names: `base`, `base (2)`, ...
pub fn dedup_instance_name(base: &str, existing: &[String]) -> String {
    let trimmed = base.trim();
    let base = if trimmed.is_empty() {
        "modpack"
    } else {
        trimmed
    };
    if !existing.iter().any(|name| name == base) {
        return base.to_string();
    }
    let mut counter = 2;
    loop {
        let candidate = format!("{base} ({counter})");
        if !existing.iter().any(|name| name == &candidate) {
            return candidate;
        }
        counter += 1;
    }
}

/// Strip one trailing version chunk (`-1.20.1`, `_v2.3`, ` 1.0`) if present.
fn strip_one_version_suffix(stem: &str) -> Option<String> {
    let bytes = stem.as_bytes();
    let mut head = bytes.len();
    while head > 0 && (bytes[head - 1].is_ascii_digit() || bytes[head - 1] == b'.') {
        head -= 1;
    }
    if head == bytes.len() {
        return None;
    }
    let numeric = &stem[head..];
    if !numeric.bytes().any(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if numeric.starts_with('.') || numeric.ends_with('.') || numeric.contains("..") {
        return None;
    }
    let mut start = head;
    if start > 0 && (bytes[start - 1] == b'v' || bytes[start - 1] == b'V') {
        start -= 1;
    }
    if start == 0 {
        return Some(String::new());
    }
    let separator = bytes[start - 1];
    if matches!(separator, b'-' | b'_' | b'.' | b' ') {
        Some(stem[..start - 1].trim_end().to_string())
    } else {
        None
    }
}

fn strip_version_suffix(stem: &str) -> String {
    let mut out = stem.to_string();
    for _ in 0..8 {
        match strip_one_version_suffix(&out) {
            Some(next) if next.len() != out.len() && !next.trim().is_empty() => out = next,
            _ => break,
        }
    }
    out
}

fn sanitize_instance_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|char| {
            if matches!(char, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                || char.is_control()
            {
                '_'
            } else {
                char
            }
        })
        .collect();
    cleaned.trim().to_string()
}
