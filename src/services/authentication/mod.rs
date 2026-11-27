//! Microsoft account authentication (device code and browser code flows).
//! No passwords, no plaintext token persistence, no TLS bypass.
//!
//! Both flows use Microsoft's own first party Minecraft for Windows client ID
//! on the legacy Live endpoints. That is the zero-registration path: the user
//! opens a Microsoft page that says "Sign in to Minecraft", with no third
//! party application name anywhere in the consent chain.

pub const MS_DEVICE_CODE_URL: &str = "https://login.live.com/oauth20_connect.srf";
pub const MS_TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
pub const MS_AUTHORIZE_URL: &str = "https://login.live.com/oauth20_authorize.srf";
/// The only redirect URI Microsoft accepts for the first party Minecraft ID.
/// The browser lands on this page with the authorization code in the address
/// bar; the user pastes that address back into the launcher.
pub const MS_REDIRECT_URI: &str = "https://login.live.com/oauth20_desktop.srf";
pub const XBL_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
pub const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
pub const MC_ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
pub const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
pub const SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";

pub mod browser;
pub mod config;
pub mod device_code;
pub mod encoding;
pub mod errors;
pub mod http;
pub mod minecraft;
pub mod tokens;

#[cfg(test)]
mod tests;

pub use browser::TokenResponse;
pub use browser::{authorize_url, exchange_authorization_code, extract_authorization_code};
pub use config::{MsAuthConfig, DEFAULT_MS_CLIENT_ID};
pub use device_code::{
    classify_poll, poll_device_code, start_device_code, DeviceCodeResponse, PollOutcome,
};
pub use errors::is_expired_session;
pub use minecraft::{complete_microsoft_auth, McAuthResult};
pub use tokens::{
    delete_refresh_token, load_refresh_token, refresh_access_token, store_refresh_token,
};
