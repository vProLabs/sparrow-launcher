//! Mod loader version catalogs (Forge, NeoForge, Fabric).
//! Each catalog lists up to 3 newest loader versions for a Minecraft version
//! and labels every entry with what the upstream API actually says.
//! Network calls are best effort; callers should surface errors as toasts.

pub mod fabric;
pub mod forge;
pub mod neoforge;

use crate::domain::errors::AppResult;
use crate::domain::game::LoaderKind;
use fabric::fetch_fabric;
use forge::fetch_forge;
use neoforge::fetch_neoforge;

pub(crate) const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
pub(crate) const BODY_LIMIT: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderVersionOption {
    pub loader: LoaderKind,
    pub version: String,
    /// One or more true labels joined with ", " (for example
    /// "latest, stable" or "latest, recommended").
    pub channel: String,
    /// Human-readable label shown in UI.
    pub label: String,
}

impl LoaderVersionOption {
    pub fn display(&self) -> String {
        format_label(&self.version, &self.channel)
    }
}

pub fn fetch_loader_versions(
    mc_version: &str,
    loader: LoaderKind,
) -> AppResult<Vec<LoaderVersionOption>> {
    match loader {
        LoaderKind::Vanilla => Ok(vec![]),
        LoaderKind::Fabric => fetch_fabric(mc_version),
        LoaderKind::Forge => fetch_forge(mc_version),
        LoaderKind::NeoForge => fetch_neoforge(mc_version),
    }
}

/// Numeric sort key for loader versions. Splits on dots and keeps the leading
/// digits of each part, so "0.20.1" sorts above "0.19.5" and "21.1.80" above
/// "21.1.9". Non-numeric suffixes such as "-beta" do not change the key.
pub(crate) fn version_key(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().unwrap_or(0)
        })
        .collect()
}

pub(crate) fn push_unique(
    out: &mut Vec<LoaderVersionOption>,
    loader: LoaderKind,
    version: &str,
    channel: &str,
) {
    let version = version.trim();
    if version.is_empty() {
        return;
    }
    if let Some(existing) = out.iter_mut().find(|o| o.version == version) {
        // A version can hold more than one true label, for example Forge
        // promoting the same build as both latest and recommended.
        if !channel.is_empty() && !existing.channel.split(", ").any(|c| c == channel) {
            if existing.channel.is_empty() {
                existing.channel = channel.to_string();
            } else {
                existing.channel = format!("{}, {}", existing.channel, channel);
            }
            existing.label = format_label(&existing.version, &existing.channel);
        }
        return;
    }
    out.push(LoaderVersionOption {
        loader,
        version: version.to_string(),
        channel: channel.to_string(),
        label: format_label(version, channel),
    });
}

/// Empty channels render as a bare version; a parenthetical is only added when
/// there is a real label to show.
pub(crate) fn format_label(version: &str, channel: &str) -> String {
    if channel.is_empty() {
        version.to_string()
    } else {
        format!("{version} ({channel})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_key_orders_numerically() {
        assert!(version_key("0.20.1") > version_key("0.19.5"));
        assert!(version_key("21.1.80") > version_key("21.1.9"));
        assert!(version_key("52.1.20") > version_key("52.1.9"));
    }
}
