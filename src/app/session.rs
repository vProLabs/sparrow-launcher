//! Startup restoration of saved Microsoft sessions.
//!
//! Microsoft access tokens are short-lived, so a stored refresh token is
//! exchanged for a fresh access token in the background. Nothing here touches
//! the UI thread and every failure is reported as an event instead of being
//! swallowed: a session that cannot be restored is marked `RefreshFailed` so the
//! Accounts page offers "Refresh" instead of pretending the account still works.

use crate::app::auth_guard;
use crate::app::events::AppEvent;
use crate::domain::account::{Account, AccountKind};
use crate::services::authentication::{self as auth, MsAuthConfig};
use crate::services::skins;
use std::path::PathBuf;

/// Accounts whose saved session should be restored, in display order.
pub fn restorable_accounts(accounts: &[Account]) -> Vec<String> {
    accounts
        .iter()
        .filter(|a| matches!(a.kind, AccountKind::Microsoft))
        .map(|a| a.id.0.clone())
        .collect()
}

/// Exchange saved refresh tokens for access tokens on a worker thread.
///
/// Safe to call with an empty list (no thread is spawned).
///
/// Each account is refreshed under its per-account single-flight guard, so a
/// manual refresh that owns the same account is skipped here instead of racing
/// on the same rotating refresh token.
pub fn spawn_saved_session_refresh(
    account_ids: Vec<String>,
    cfg: MsAuthConfig,
    skins_dir: PathBuf,
    tx: windui::prelude::Sender<AppEvent>,
) {
    if account_ids.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for account_id in account_ids {
            let Some(_permit) = auth_guard::try_begin_session_refresh(&account_id) else {
                // A manual refresh owns this account; its worker reports the result.
                continue;
            };
            match refresh_one(&account_id, &cfg, &skins_dir) {
                Ok(outcome) => {
                    let _ = tx.send(AppEvent::AuthRefreshed {
                        account_id,
                        username: outcome.username,
                        uuid: Some(outcome.uuid),
                        xuid: outcome.xuid,
                        entitled: outcome.entitled,
                        skin_path: outcome.skin_path,
                    });
                }
                Err(error) => {
                    let _ = tx.send(AppEvent::AuthRefreshFailed { account_id, error });
                }
            }
        }
    });
}

struct Refreshed {
    username: String,
    uuid: String,
    xuid: Option<String>,
    entitled: bool,
    skin_path: Option<String>,
}

fn refresh_one(
    account_id: &str,
    cfg: &MsAuthConfig,
    skins_dir: &std::path::Path,
) -> Result<Refreshed, String> {
    let token = auth::load_refresh_token(account_id)
        .map_err(|e| format!("cannot read saved session: {e}"))?
        // No token stored (never signed in, or a dead one was already
        // cleared): callers stay quiet, Accounts shows sign-in instead.
        // Keep this string free of "sign in again" so expired-session
        // detection does not mislabel it.
        .ok_or_else(|| "no saved session for this account".to_string())?;

    let tok = auth::refresh_access_token(cfg, &token).map_err(|e| {
        let message = e.to_string();
        if auth::is_expired_session(&message) {
            auth::delete_refresh_token(account_id);
            return "Microsoft session expired. Sign in again in Accounts.".to_string();
        }
        format!("saved session expired: {e}")
    })?;
    // Persist the rotated refresh token before using the access token: losing the
    // new token after a successful sign-in would silently end the session later.
    if let Some(rt) = tok.refresh_token.as_deref() {
        auth::store_refresh_token(account_id, rt)
            .map_err(|e| format!("refreshed session could not be saved: {e}"))?;
    }
    let mc = auth::complete_microsoft_auth(&tok.access_token)
        .map_err(|e| format!("Minecraft authentication failed: {e}"))?;
    let skin_path = mc.skin_url.as_deref().and_then(|url| {
        skins::cache_skin_from_url(skins_dir, account_id, url)
            .ok()
            .map(|(p, _)| p.to_string_lossy().to_string())
    });
    Ok(Refreshed {
        username: mc.username,
        uuid: mc.uuid,
        xuid: mc.xuid,
        entitled: mc.entitled,
        skin_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::account::AuthState;
    use crate::domain::AccountId;

    fn account(id: &str, kind: AccountKind) -> Account {
        Account {
            id: AccountId(id.into()),
            kind,
            username: "Tester".into(),
            uuid: None,
            xuid: None,
            entitled: false,
            skin_ref: None,
            last_used_ms: None,
            auth_state: AuthState::Ready,
        }
    }

    #[test]
    fn only_microsoft_accounts_are_restored() {
        let accounts = vec![
            account("ms-1", AccountKind::Microsoft),
            account("local-1", AccountKind::Local),
            account("ms-2", AccountKind::Microsoft),
        ];
        assert_eq!(restorable_accounts(&accounts), vec!["ms-1", "ms-2"]);
    }
}
