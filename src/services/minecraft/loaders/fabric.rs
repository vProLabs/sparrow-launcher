//! Fabric loader catalog from meta.fabricmc.net.

use super::{push_unique, LoaderVersionOption, BODY_LIMIT, TIMEOUT};
use crate::domain::errors::{AppError, AppResult};
use crate::domain::game::LoaderKind;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct FabricLoaderEntry {
    loader: FabricLoaderMeta,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderMeta {
    version: String,
    stable: Option<bool>,
}

pub(crate) fn fetch_fabric(mc_version: &str) -> AppResult<Vec<LoaderVersionOption>> {
    let url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}");
    let mut resp = ureq::get(&url)
        .config()
        .timeout_global(Some(TIMEOUT))
        .https_only(true)
        .build()
        .call()
        .map_err(|e| AppError::Network(format!("Fabric loader versions: {e}")))?;
    let body = resp
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_string()
        .map_err(|e| AppError::Network(format!("Fabric loader body: {e}")))?;
    let entries: Vec<FabricLoaderEntry> = serde_json::from_str(&body)
        .map_err(|e| AppError::Integrity(format!("Fabric loader JSON: {e}")))?;
    if entries.is_empty() {
        return Err(AppError::Integrity(format!(
            "No Fabric loader versions for Minecraft {mc_version}"
        )));
    }
    // The Fabric API returns newest first. Take the first 3 and label each one
    // with its real stable flag.
    let entries: Vec<(String, bool)> = entries
        .iter()
        .take(3)
        .map(|e| (e.loader.version.clone(), e.loader.stable.unwrap_or(false)))
        .collect();
    Ok(fabric_options(&entries))
}

/// Label Fabric entries from the API's own stable flag. The newest entry also
/// gets the "latest" label, because it really is the newest. Older builds keep
/// no channel label: Fabric marks only the current stable build as stable, so
/// calling an older build "beta" or "unstable" would invent a claim the API
/// does not make.
fn fabric_options(entries: &[(String, bool)]) -> Vec<LoaderVersionOption> {
    let mut out = Vec::new();
    for (idx, (version, stable)) in entries.iter().enumerate() {
        let channel = match (idx == 0, *stable) {
            (true, true) => "latest, stable",
            (true, false) => "latest",
            _ => "",
        };
        push_unique(&mut out, LoaderKind::Fabric, version, channel);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fabric_labels_follow_the_stable_flag() {
        let opts = fabric_options(&[
            ("0.20.1".to_string(), true),
            ("0.20.0".to_string(), false),
            ("0.19.5".to_string(), false),
        ]);
        assert_eq!(opts.len(), 3);
        assert_eq!(opts[0].channel, "latest, stable");
        assert_eq!(opts[0].label, "0.20.1 (latest, stable)");
        assert_eq!(opts[1].channel, "");
        assert_eq!(opts[1].label, "0.20.0");
        assert_eq!(opts[2].channel, "");
        assert_eq!(opts[2].label, "0.19.5");
    }
}
