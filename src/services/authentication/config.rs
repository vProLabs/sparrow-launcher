use serde::{Deserialize, Serialize};

/// Microsoft's own Minecraft for Windows client ID.
///
/// This is a first party application already allow-listed for the Minecraft
/// API, so sign-in works with no Azure registration, no client secret, and no
/// third party application name on screen. Microsoft owns it; a launcher built
/// on it has no contractual standing and the ID can be changed or revoked by
/// Microsoft at any time. Override with `config.ms_client_id` or
/// `SPARROW_MS_CLIENT_ID` when a Sparrow-owned registration exists.
pub const DEFAULT_MS_CLIENT_ID: &str = "00000000402b5328";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MsAuthConfig {
    pub client_id: String,
}

impl MsAuthConfig {
    /// Resolve a usable client ID: explicit config wins, then the environment
    /// override, then the built-in public client. This is what makes sign-in
    /// work out of the box while still allowing a Sparrow-owned app later.
    pub fn from_configured(configured: Option<&str>) -> Self {
        let configured = configured
            .map(str::trim)
            .filter(|id| !id.is_empty() && *id != "YOUR_MS_CLIENT_ID_HERE");
        let from_env = std::env::var("SPARROW_MS_CLIENT_ID").ok();
        let from_env = from_env
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty());
        let client_id = configured.or(from_env).unwrap_or(DEFAULT_MS_CLIENT_ID);
        Self {
            client_id: client_id.to_string(),
        }
    }

    pub fn is_configured(&self) -> bool {
        let id = self.client_id.trim();
        !id.is_empty() && id != "YOUR_MS_CLIENT_ID_HERE"
    }
}
