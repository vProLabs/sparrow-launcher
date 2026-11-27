//! Fallback backend: secure storage unavailable on this platform.

use super::*;

pub fn is_available() -> bool {
    false
}

pub fn store(service: &str, account: &str, secret: &str) -> AppResult<()> {
    let _ = (service, account, secret);
    Err(AppError::Auth(
        "secure storage not available on this platform".into(),
    ))
}

pub fn load(service: &str, account: &str) -> AppResult<Option<String>> {
    let _ = (service, account);
    Ok(None)
}

pub fn delete(service: &str, account: &str) -> AppResult<()> {
    let _ = (service, account);
    Ok(())
}
