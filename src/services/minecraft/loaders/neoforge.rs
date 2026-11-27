//! NeoForge loader catalog from Maven metadata.

use super::{push_unique, version_key, LoaderVersionOption, BODY_LIMIT, TIMEOUT};
use crate::domain::errors::{AppError, AppResult};
use crate::domain::game::LoaderKind;

pub(crate) fn fetch_neoforge(mc_version: &str) -> AppResult<Vec<LoaderVersionOption>> {
    // NeoForge versions for MC 1.20.1 use 1.20.1- prefix (legacy), for 1.20.2+ use <mc_minor>.<patch>.
    // e.g. MC 1.21.1 -> NeoForge 21.1.x, MC 1.20.4 -> 20.4.x
    let url = "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
    let mut resp = ureq::get(url)
        .config()
        .timeout_global(Some(TIMEOUT))
        .https_only(true)
        .build()
        .call()
        .map_err(|e| AppError::Network(format!("NeoForge maven metadata: {e}")))?;
    let body = resp
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("NeoForge maven body: {e}")))?;
    let mut all: Vec<String> = Vec::new();
    for line in body.lines() {
        let line = line.trim();
        if let Some(v) = line
            .strip_prefix("<version>")
            .and_then(|s| s.strip_suffix("</version>"))
        {
            all.push(v.to_string());
        }
    }
    let prefix = neoforge_prefix(mc_version);
    let mut matching: Vec<String> = all.into_iter().filter(|v| v.starts_with(&prefix)).collect();
    if matching.is_empty() {
        return Err(AppError::Integrity(format!(
            "No NeoForge versions found for Minecraft {mc_version} (prefix {prefix})"
        )));
    }
    // Maven metadata is not ordered by version, so sort numerically after
    // stripping the Minecraft prefix (legacy 1.20.1 builds carry it too).
    matching.sort_by(|a, b| {
        let ka = version_key(a.strip_prefix(&prefix).unwrap_or(a));
        let kb = version_key(b.strip_prefix(&prefix).unwrap_or(b));
        kb.cmp(&ka)
    });
    Ok(neoforge_options(&matching))
}

/// NeoForge maven metadata has no promoted channels. The newest build gets the
/// "latest" label, pre-releases keep "beta", and the rest are plain releases.
fn neoforge_options(matching: &[String]) -> Vec<LoaderVersionOption> {
    let mut out = Vec::new();
    for (idx, version) in matching.iter().enumerate() {
        if out.len() >= 3 {
            break;
        }
        let channel = match (idx == 0, is_beta(version)) {
            (true, true) => "latest, beta",
            (true, false) => "latest",
            (false, true) => "beta",
            (false, false) => "release",
        };
        push_unique(&mut out, LoaderKind::NeoForge, version, channel);
    }
    out
}

fn is_beta(version: &str) -> bool {
    let lower = version.to_ascii_lowercase();
    lower.contains("beta") || lower.contains("alpha")
}

fn neoforge_prefix(mc_version: &str) -> String {
    // MC 1.20.1 -> "1.20.1-" (old format), MC 1.20.2+ -> "20.2.", 1.21.1 -> "21.1."
    let parts: Vec<&str> = mc_version.split('.').collect();
    if parts.len() >= 3 {
        let major: u32 = parts[0].parse().unwrap_or(1);
        let minor: u32 = parts[1].parse().unwrap_or(0);
        let patch: u32 = parts[2].parse().unwrap_or(0);
        if major == 1 && minor == 20 && patch == 1 {
            return "1.20.1-".to_string();
        }
        if major == 1 && minor >= 20 {
            return format!("{minor}.{patch}.");
        }
    }
    // Fallback: try the mc version as prefix
    format!("{mc_version}-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_prefix_mapping() {
        assert_eq!(neoforge_prefix("1.20.1"), "1.20.1-");
        assert_eq!(neoforge_prefix("1.21.1"), "21.1.");
        assert_eq!(neoforge_prefix("1.20.4"), "20.4.");
    }

    #[test]
    fn neoforge_labels_newest_and_betas() {
        let opts = neoforge_options(&[
            "21.1.80".to_string(),
            "21.1.79-beta".to_string(),
            "21.1.78".to_string(),
        ]);
        assert_eq!(opts[0].channel, "latest");
        assert_eq!(opts[1].channel, "beta");
        assert_eq!(opts[2].channel, "release");
    }
}
