use super::browser::TokenResponse;
use super::config::MsAuthConfig;
use super::encoding::urlenc;
use super::errors::oauth_error;
use super::http::http_agent;
use super::{MS_DEVICE_CODE_URL, MS_TOKEN_URL, SCOPE};
use crate::domain::errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    pub expires_in: u64,
    #[serde(default = "default_poll_interval")]
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

fn default_poll_interval() -> u64 {
    5
}

pub fn start_device_code(cfg: &MsAuthConfig) -> AppResult<DeviceCodeResponse> {
    if !cfg.is_configured() {
        return Err(AppError::Auth(
            "No usable Microsoft client ID is configured.".into(),
        ));
    }
    let body = format!(
        "client_id={}&scope={}&response_type=device_code",
        urlenc(&cfg.client_id),
        urlenc(SCOPE)
    );
    let mut resp = http_agent()
        .post(MS_DEVICE_CODE_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body.as_str())
        .map_err(|e| AppError::Auth(format!("device code request failed: {e}")))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("device code read failed: {e}")))?;
    if !(200..300).contains(&status) {
        return Err(oauth_error(status, &text));
    }
    let mut dc: DeviceCodeResponse = serde_json::from_str(&text)
        .map_err(|e| AppError::Auth(format!("device code parse failed: {e}")))?;
    if dc.message.is_empty() {
        dc.message = format!(
            "To sign in, open {} and enter {}.",
            dc.verification_uri, dc.user_code
        );
    }
    Ok(dc)
}

#[derive(Debug, Clone)]
pub enum PollOutcome {
    Pending,
    SlowDown,
    Token(TokenResponse),
}

pub fn classify_poll(status: u16, text: &str) -> AppResult<PollOutcome> {
    if (200..300).contains(&status) {
        let tok: TokenResponse = serde_json::from_str(text)
            .map_err(|e| AppError::Auth(format!("token parse failed: {e}")))?;
        return Ok(PollOutcome::Token(tok));
    }
    if status != 400 {
        return Err(AppError::Auth(format!("token poll failed: HTTP {status}")));
    }
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    let code = v
        .get("error")
        .and_then(|x| x.as_str())
        .unwrap_or("unknown_error");
    match code {
        "authorization_pending" => Ok(PollOutcome::Pending),
        "slow_down" => Ok(PollOutcome::SlowDown),
        "authorization_declined" => Err(AppError::Auth("Microsoft sign-in was declined.".into())),
        "expired_token" => Err(AppError::Auth(
            "Microsoft sign-in code expired. Start sign-in again.".into(),
        )),
        "bad_verification_code" => Err(AppError::Auth(
            "Invalid Microsoft device code. Start sign-in again.".into(),
        )),
        _ => Err(AppError::Auth(format!("token poll failed: {code}"))),
    }
}

pub fn poll_device_code(cfg: &MsAuthConfig, device_code: &str) -> AppResult<PollOutcome> {
    let body = format!(
        "grant_type=urn:ietf:params:oauth:grant-type:device_code&client_id={}&device_code={}",
        urlenc(&cfg.client_id),
        urlenc(device_code)
    );
    let mut resp = http_agent()
        .post(MS_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body.as_str())
        .map_err(|e| AppError::Auth(format!("token poll failed: {e}")))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("token read failed: {e}")))?;
    classify_poll(status, &text)
}
