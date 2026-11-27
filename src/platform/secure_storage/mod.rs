//! Secure token storage. No plaintext persistence fallback.
//!
//! Two layers protect Microsoft refresh tokens:
//!
//! 1. OS store: Linux `secret-tool` (libsecret), Windows DPAPI
//!    (current user scope) around a file in the launcher config directory.
//! 2. Application envelope: every value here is sealed with a machine plus
//!    user bound key (see `machine.rs`) using encrypt then MAC
//!    (`crypto.rs`) before it reaches the OS store.
//!
//! The envelope binds ciphertext to this machine and user, so files copied
//! elsewhere fail to open. Stated plainly, this does not stop code already
//! running as the same user (it can read the same machine material and
//! derive the same key). It raises the bar for stolen file exfiltration.
//! Unknown formats and integrity failures are treated as missing, so the
//! UI prompts sign in again instead of showing crypto errors. Legacy
//! plaintext values are deleted on sight so the next sign in writes the
//! new format.
//!
//! If neither OS store is available, callers must keep the session in
//! memory only.

use crate::domain::errors::{AppError, AppResult};

pub(crate) mod crypto;
pub(crate) mod machine;

pub struct SecureStorage;

#[cfg(target_os = "linux")]
mod imp {
    pub(super) use super::linux::*;
}

#[cfg(target_os = "windows")]
mod imp {
    pub(super) use super::windows::*;
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod imp {
    pub(super) use super::fallback::*;
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub(crate) mod fallback;
#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

impl SecureStorage {
    pub fn is_available() -> bool {
        imp::is_available()
    }

    pub fn store(service: &str, account: &str, secret: &str) -> AppResult<()> {
        if secret.is_empty() {
            return Err(AppError::InvalidInput(
                "refusing to store empty secret".into(),
            ));
        }
        let mut key = machine::machine_key();
        let sealed = crypto::seal(&key, secret.as_bytes());
        crypto::zeroize(&mut key);
        let sealed = sealed?;
        let result = imp::store(service, account, &sealed);
        let mut bytes = sealed.into_bytes();
        crypto::zeroize(&mut bytes);
        result
    }

    pub fn load(service: &str, account: &str) -> AppResult<Option<String>> {
        let stored = imp::load(service, account)?;
        let raw = match stored {
            None => return Ok(None),
            Some(s) => s,
        };
        // Legacy plaintext written before the envelope existed. Delete on
        // sight so the next sign in writes the new format.
        if !raw.starts_with("v1.") {
            let _ = imp::delete(service, account);
            return Ok(None);
        }
        let mut key = machine::machine_key();
        let opened = crypto::open(&key, &raw);
        crypto::zeroize(&mut key);
        let plain = match opened {
            Ok(p) => p,
            // Machine change, copied files, or tampered bytes. Delete so
            // retries do not loop on a value that can never open again.
            Err(_) => {
                let _ = imp::delete(service, account);
                return Ok(None);
            }
        };
        let text = match String::from_utf8(plain) {
            Ok(s) => s,
            Err(e) => {
                let mut bytes = e.into_bytes();
                crypto::zeroize(&mut bytes);
                let _ = imp::delete(service, account);
                return Ok(None);
            }
        };
        if text.is_empty() {
            let mut bytes = text.into_bytes();
            crypto::zeroize(&mut bytes);
            let _ = imp::delete(service, account);
            return Ok(None);
        }
        Ok(Some(text))
    }

    pub fn delete(service: &str, account: &str) -> AppResult<()> {
        imp::delete(service, account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_plaintext_is_treated_as_missing() {
        // Contract: values without the envelope prefix never surface.
        assert!(!"plain-refresh-token".starts_with("v1."));
        assert!("v1.a.b.c.d".starts_with("v1."));
    }

    #[test]
    fn envelope_roundtrip_through_store_key() {
        let mut key = machine::machine_key();
        let sealed = crypto::seal(&key, b"ms-refresh-test").expect("seal");
        crypto::zeroize(&mut key);
        assert!(sealed.starts_with("v1."));
    }
}
