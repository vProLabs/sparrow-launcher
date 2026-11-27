use crate::domain::errors::AppError;

pub(crate) fn oauth_error(status: u16, text: &str) -> AppError {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    let code = v
        .get("error")
        .and_then(|x| x.as_str())
        .unwrap_or("unknown_error");
    if code == "invalid_grant" {
        return AppError::Auth("Microsoft session expired. Sign in again in Accounts.".into());
    }
    let desc = v
        .get("error_description")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let desc = desc.chars().take(120).collect::<String>();
    if desc.is_empty() {
        AppError::Auth(format!("Microsoft sign-in failed (HTTP {status}, {code})."))
    } else {
        AppError::Auth(format!(
            "Microsoft sign-in failed (HTTP {status}, {code}): {desc}"
        ))
    }
}

/// True when an error string means the saved refresh token is dead and the
/// user must sign in again. Used to keep expired-session messages short and
/// to delete the dead token so startup stops retrying it.
pub fn is_expired_session(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("invalid_grant")
        || lower.contains("session expired")
        || lower.contains("sign in again")
}

pub(crate) fn xbox_error(status: u16, text: &str) -> AppError {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    let xerr = v.get("XErr").and_then(|x| x.as_u64()).unwrap_or(0);
    let message = v.get("Message").and_then(|x| x.as_str()).unwrap_or("");
    let hint = match xerr {
        2148916233 => "This Microsoft account has no Xbox account. Sign in at xbox.com once to create one.",
        2148916235 => "Xbox Live is not available in this account's region.",
        2148916236 | 2148916237 => {
            "Xbox Live requires adult verification for this account. Complete it at xbox.com, then try again."
        }
        2148916238 => {
            "This is a child account. An adult must add it to a Microsoft family group before it can sign in."
        }
        _ => "Xbox Live rejected the sign-in.",
    };
    if message.is_empty() {
        AppError::Auth(format!("{hint} (HTTP {status}, XErr {xerr})"))
    } else {
        AppError::Auth(format!("{hint} (HTTP {status}, XErr {xerr}: {message})"))
    }
}

pub(crate) fn minecraft_login_error(status: u16, text: &str) -> AppError {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    let message = v
        .get("errorMessage")
        .or_else(|| v.get("error"))
        .or_else(|| v.get("Message"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    if message
        .to_ascii_lowercase()
        .contains("invalid app registration")
    {
        AppError::Auth(
            "Minecraft rejected this application's client ID. It is not approved for the Minecraft API; set a Sparrow-approved client ID in Settings."
                .into(),
        )
    } else if message.is_empty() {
        AppError::Auth(format!(
            "Minecraft login failed (HTTP {status}). The account may not own Java Edition."
        ))
    } else {
        AppError::Auth(format!("Minecraft login failed (HTTP {status}): {message}"))
    }
}
