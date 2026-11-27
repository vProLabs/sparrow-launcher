use super::browser::TokenResponse;
use super::config::MsAuthConfig;
use super::encoding::urlenc;
use super::errors::oauth_error;
use super::http::http_agent;
use super::{MS_TOKEN_URL, SCOPE};
use crate::domain::errors::{AppError, AppResult};
use crate::platform::secure_storage::SecureStorage;

pub fn refresh_access_token(cfg: &MsAuthConfig, refresh_token: &str) -> AppResult<TokenResponse> {
    let body = format!(
        "grant_type=refresh_token&client_id={}&refresh_token={}&scope={}",
        urlenc(&cfg.client_id),
        urlenc(refresh_token),
        urlenc(SCOPE)
    );
    let mut resp = http_agent()
        .post(MS_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body.as_str())
        .map_err(|e| AppError::Auth(format!("token refresh request failed: {e}")))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("token refresh read failed: {e}")))?;
    if !(200..300).contains(&status) {
        return Err(oauth_error(status, &text));
    }
    serde_json::from_str(&text)
        .map_err(|e| AppError::Auth(format!("token refresh parse failed: {e}")))
}

pub fn store_refresh_token(account_key: &str, refresh_token: &str) -> AppResult<()> {
    if !SecureStorage::is_available() {
        return Err(AppError::Auth(
            "Secure storage unavailable; cannot persist refresh token. Use non-persistent sign-in."
                .into(),
        ));
    }
    SecureStorage::store(
        "sparrow-launcher",
        &format!("ms-refresh-{account_key}"),
        refresh_token,
    )
}

pub fn load_refresh_token(account_key: &str) -> AppResult<Option<String>> {
    SecureStorage::load("sparrow-launcher", &format!("ms-refresh-{account_key}"))
}

/// Delete a dead refresh token (best effort). Used when Microsoft reports
/// `invalid_grant` so startup and launch stop retrying a token that can
/// never succeed again.
pub fn delete_refresh_token(account_key: &str) {
    let _ = SecureStorage::delete("sparrow-launcher", &format!("ms-refresh-{account_key}"));
}
