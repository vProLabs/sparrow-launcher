//! Forge loader catalog from promotions plus Maven metadata.

use super::{push_unique, version_key, LoaderVersionOption, BODY_LIMIT, TIMEOUT};
use crate::domain::errors::{AppError, AppResult};
use crate::domain::game::LoaderKind;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ForgePromotions {
    promos: std::collections::HashMap<String, String>,
}

pub(crate) fn fetch_forge(mc_version: &str) -> AppResult<Vec<LoaderVersionOption>> {
    let url = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
    let mut resp = ureq::get(url)
        .config()
        .timeout_global(Some(TIMEOUT))
        .https_only(true)
        .build()
        .call()
        .map_err(|e| AppError::Network(format!("Forge promotions: {e}")))?;
    let body = resp
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("Forge promotions body: {e}")))?;
    let promos: ForgePromotions = serde_json::from_str(&body)
        .map_err(|e| AppError::Integrity(format!("Forge promotions JSON: {e}")))?;
    let recommended = promos
        .promos
        .get(&format!("{mc_version}-recommended"))
        .cloned();
    let latest = promos.promos.get(&format!("{mc_version}-latest")).cloned();
    if recommended.is_none() && latest.is_none() {
        return Err(AppError::Integrity(format!(
            "No Forge versions found for Minecraft {mc_version}"
        )));
    }
    // Maven metadata fills the remaining rows when promotions point at the
    // same build. A maven failure is not fatal: promotions alone still give a
    // usable catalog.
    let maven = fetch_forge_maven_versions(mc_version).unwrap_or_default();
    Ok(forge_options(
        recommended.as_deref(),
        latest.as_deref(),
        &maven,
    ))
}

/// Forge publishes real promoted channels: `latest` is the newest build and
/// `recommended` is the promoted build. When they point at the same version
/// the entry keeps both labels. Remaining rows come from maven metadata and
/// are marked as plain releases.
fn forge_options(
    recommended: Option<&str>,
    latest: Option<&str>,
    maven: &[String],
) -> Vec<LoaderVersionOption> {
    let mut out = Vec::new();
    if let Some(latest) = latest {
        push_unique(&mut out, LoaderKind::Forge, latest, "latest");
    }
    if let Some(recommended) = recommended {
        push_unique(&mut out, LoaderKind::Forge, recommended, "recommended");
    }
    for version in maven {
        if out.len() >= 3 {
            break;
        }
        push_unique(&mut out, LoaderKind::Forge, version, "release");
    }
    out
}

fn fetch_forge_maven_versions(mc_version: &str) -> AppResult<Vec<String>> {
    let url = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
    let mut resp = ureq::get(url)
        .config()
        .timeout_global(Some(TIMEOUT))
        .https_only(true)
        .build()
        .call()
        .map_err(|e| AppError::Network(format!("Forge maven metadata: {e}")))?;
    let body = resp
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("Forge maven body: {e}")))?;
    // Simple XML extraction: avoid adding xml dependency.
    let prefix = format!("{mc_version}-");
    let mut versions: Vec<String> = Vec::new();
    for line in body.lines() {
        let line = line.trim();
        if let Some(v) = line
            .strip_prefix("<version>")
            .and_then(|s| s.strip_suffix("</version>"))
        {
            if let Some(suffix) = v.strip_prefix(&prefix) {
                versions.push(suffix.to_string());
            }
        }
    }
    // Maven metadata is not ordered by version, so sort numerically.
    versions.sort_by_key(|a| std::cmp::Reverse(version_key(a)));
    Ok(versions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_merges_latest_and_recommended() {
        let opts = forge_options(Some("52.1.20"), Some("52.1.20"), &[]);
        assert_eq!(opts.len(), 1);
        assert_eq!(opts[0].channel, "latest, recommended");
    }

    #[test]
    fn forge_fills_from_maven_as_releases() {
        let maven = vec!["52.1.19".to_string(), "52.1.18".to_string()];
        let opts = forge_options(None, Some("52.1.20"), &maven);
        assert_eq!(opts.len(), 3);
        assert_eq!(opts[0].channel, "latest");
        assert_eq!(opts[1].channel, "release");
        assert_eq!(opts[2].channel, "release");
    }
}
