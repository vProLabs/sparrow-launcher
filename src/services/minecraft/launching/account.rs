//! Launch credentials for local profiles and Microsoft sessions.

use super::uuid::offline_uuid;
use crate::domain::account::{Account, AccountKind};
use crate::domain::errors::{AppError, AppResult};
use crate::services::authentication::{self as auth, MsAuthConfig};
use std::fmt;

pub struct LaunchAccount {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub xuid: String,
}

impl fmt::Debug for LaunchAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchAccount")
            .field("username", &self.username)
            .field("uuid", &self.uuid)
            .field("user_type", &self.user_type)
            .field("access_token", &"<redacted>")
            .finish()
    }
}

impl LaunchAccount {
    pub fn local(username: &str) -> AppResult<Self> {
        if username.trim().is_empty() {
            return Err(AppError::Launch(
                "Local profile has no username; set one in Accounts".into(),
            ));
        }
        Ok(Self {
            username: username.to_string(),
            uuid: offline_uuid(username),
            access_token: "0".into(),
            user_type: "legacy".into(),
            xuid: String::new(),
        })
    }
}

/// Account material plus any non-fatal problem worth telling the user about
/// (for example a rotated refresh token that could not be persisted).
pub struct ResolvedLaunchAccount {
    pub account: LaunchAccount,
    pub warning: Option<String>,
}

/// Resolve the account into launch credentials. Microsoft accounts exchange the
/// saved refresh token for a fresh Minecraft token on every launch; local
/// profiles use the deterministic offline UUID and the legacy token "0".
pub fn resolve_launch_account(
    account: Option<&Account>,
    cfg: &MsAuthConfig,
) -> AppResult<ResolvedLaunchAccount> {
    let Some(account) = account else {
        return Err(AppError::Launch(
            "No account selected. Sign in with Microsoft or create a local profile first.".into(),
        ));
    };
    match account.kind {
        AccountKind::Local => Ok(ResolvedLaunchAccount {
            account: LaunchAccount::local(&account.username)?,
            warning: None,
        }),
        AccountKind::Microsoft => {
            if account.auth_state == crate::domain::account::AuthState::RefreshFailed {
                return Err(AppError::Auth(
                    "Microsoft session expired. Sign in again in Accounts.".into(),
                ));
            }
            let refresh = auth::load_refresh_token(&account.id.0)
                .map_err(|e| AppError::Auth(format!("cannot read saved Microsoft session: {e}")))?
                .ok_or_else(|| {
                    AppError::Auth(
                        "Microsoft session is not saved for this account; sign in again.".into(),
                    )
                })?;
            let token = auth::refresh_access_token(cfg, &refresh).map_err(|e| {
                let message = e.to_string();
                if auth::is_expired_session(&message) {
                    auth::delete_refresh_token(&account.id.0);
                    return AppError::Auth(
                        "Microsoft session expired. Sign in again in Accounts.".into(),
                    );
                }
                AppError::Auth(format!("Microsoft session refresh failed: {e}"))
            })?;
            let mut warning = None;
            if let Some(rotated) = token.refresh_token.as_deref() {
                // The exchange already invalidated the old token, so failing to
                // persist the rotated one means the next launch may need a fresh
                // sign-in. Playing now is still safe and useful, but the user
                // must be told instead of discovering it on the next launch.
                if let Err(e) = auth::store_refresh_token(&account.id.0, rotated) {
                    warning = Some(format!(
                        "Signed in, but the refreshed session could not be saved ({e}). Sign in again if the next launch asks for it."
                    ));
                }
            }
            let mc = auth::complete_microsoft_auth(&token.access_token)
                .map_err(|e| AppError::Auth(format!("Minecraft authentication failed: {e}")))?;
            if !mc.entitled {
                return Err(AppError::Auth(
                    "This account does not own Minecraft: Java Edition.".into(),
                ));
            }
            Ok(ResolvedLaunchAccount {
                account: LaunchAccount {
                    username: mc.username,
                    uuid: mc.uuid,
                    access_token: mc.mc_access_token,
                    user_type: "msa".into(),
                    xuid: mc.xuid.unwrap_or_default(),
                },
                warning,
            })
        }
    }
}

/// Wait for the per-account refresh slot before exchanging a refresh token.
/// Startup restore and the manual Refresh button already take this slot; without
/// it two launches of the same account would rotate one refresh token twice and
/// invalidate each other. The wait is bounded so a stuck refresh cannot block a
/// launch forever.
pub(crate) fn acquire_refresh_slot(
    account: Option<&Account>,
) -> AppResult<Option<crate::app::auth_guard::KeyedPermit>> {
    let Some(account) = account.filter(|a| a.kind == AccountKind::Microsoft) else {
        return Ok(None);
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        if let Some(permit) = crate::app::auth_guard::try_begin_session_refresh(&account.id.0) {
            return Ok(Some(permit));
        }
        if std::time::Instant::now() >= deadline {
            return Err(AppError::Auth(
                "Another Microsoft session refresh is still running. Try launching again in a moment.".into(),
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn microsoft_account(id: &str) -> Account {
        Account {
            id: crate::domain::AccountId(id.into()),
            kind: AccountKind::Microsoft,
            username: "Tester".into(),
            uuid: None,
            xuid: None,
            entitled: true,
            skin_ref: None,
            last_used_ms: None,
            auth_state: crate::domain::account::AuthState::Ready,
        }
    }

    #[test]
    fn local_accounts_do_not_take_the_refresh_slot() {
        let mut account = microsoft_account("acct-local-slot");
        account.kind = AccountKind::Local;
        assert!(acquire_refresh_slot(Some(&account)).unwrap().is_none());
        assert!(acquire_refresh_slot(None).unwrap().is_none());
    }

    #[test]
    fn refreshes_of_one_account_are_serialized() {
        let account = microsoft_account("acct-serialized");
        let held = crate::app::auth_guard::try_begin_session_refresh("acct-serialized")
            .expect("test owns the slot");
        let worker = std::thread::spawn(move || acquire_refresh_slot(Some(&account)));
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert!(
            !worker.is_finished(),
            "launch refresh must wait for the in-flight refresh"
        );
        drop(held);
        let permit = worker
            .join()
            .unwrap()
            .expect("slot is acquired after release");
        assert!(permit.is_some());
    }
}
