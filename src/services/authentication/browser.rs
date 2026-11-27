use super::config::MsAuthConfig;
use super::encoding::{percent_decode, urlenc};
use super::errors::oauth_error;
use super::http::http_agent;
use super::{MS_AUTHORIZE_URL, MS_REDIRECT_URI, MS_TOKEN_URL, SCOPE};
use crate::domain::errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u64>,
}

/// Browser sign-in URL for the same first party client ID. The browser lands on
/// `MS_REDIRECT_URI` with the authorization code in the address bar.
pub fn authorize_url(cfg: &MsAuthConfig) -> String {
    format!(
        "{}?client_id={}&response_type=code&redirect_uri={}&scope={}&display=touch",
        MS_AUTHORIZE_URL,
        urlenc(&cfg.client_id),
        urlenc(MS_REDIRECT_URI),
        urlenc(SCOPE)
    )
}

/// Exchange the code from the browser redirect for Microsoft tokens.
pub fn exchange_authorization_code(cfg: &MsAuthConfig, code: &str) -> AppResult<TokenResponse> {
    if !cfg.is_configured() {
        return Err(AppError::Auth(
            "No usable Microsoft client ID is configured.".into(),
        ));
    }
    let body = format!(
        "client_id={}&grant_type=authorization_code&code={}&redirect_uri={}&scope={}",
        urlenc(&cfg.client_id),
        urlenc(code),
        urlenc(MS_REDIRECT_URI),
        urlenc(SCOPE)
    );
    let mut resp = http_agent()
        .post(MS_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body.as_str())
        .map_err(|e| AppError::Auth(format!("token exchange request failed: {e}")))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("token exchange read failed: {e}")))?;
    if !(200..300).contains(&status) {
        return Err(oauth_error(status, &text));
    }
    serde_json::from_str(&text)
        .map_err(|e| AppError::Auth(format!("token exchange parse failed: {e}")))
}

/// Pull an authorization code out of whatever the user pasted: the full
/// redirect URL, a `code=...` fragment, or the bare code. Returns `None` for an
/// error page or any input that does not contain a plausible code.
pub fn extract_authorization_code(input: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }

    if text.starts_with("http://") || text.starts_with("https://") {
        let mut candidates: Vec<&str> = Vec::new();
        if let Some((_, fragment)) = text.split_once('#') {
            candidates.push(fragment);
        }
        if let Some((_, query)) = text.split_once('?') {
            let query = query.split('#').next().unwrap_or(query);
            candidates.push(query);
        }
        for chunk in candidates {
            for pair in chunk.split('&') {
                if let Some(("code", value)) = pair.split_once('=') {
                    if !value.is_empty() {
                        return Some(percent_decode(value));
                    }
                }
            }
        }
        return None;
    }

    if text.contains('&') || text.contains(char::is_whitespace) {
        return None;
    }
    if text.contains("error=") {
        return None;
    }
    if let Some(value) = text.strip_prefix("code=") {
        if value.is_empty() {
            return None;
        }
        return Some(percent_decode(value));
    }
    if text.len() < 8 {
        return None;
    }
    Some(text.to_string())
}
