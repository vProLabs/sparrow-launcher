use super::{spawn_token_cleanup, SharedState};
use crate::app::events::AppEvent;

pub(super) fn handle_auth(state: &SharedState, event: AppEvent) {
    match event {
        AppEvent::AuthSuccess {
            account_id,
            username,
            uuid,
            xuid,
            entitled,
            skin_path,
        } => {
            let mut st = state.borrow_mut();
            // The sign-in finished (for good or bad): the focused modal has
            // served its purpose. Errors are still surfaced as notifications.
            st.ms_sign_in = None;
            let previous_accounts = st.accounts.clone();
            let previous_active = st.config.active_account_id.clone();
            let previous_pending = st.config.pending_token_deletions.clone();

            // Replace an existing MS account with the same UUID to avoid duplicates.
            let mut stale_ids: Vec<String> = match &uuid {
                Some(u) => st
                    .accounts
                    .iter()
                    .filter(|a| a.uuid.as_ref() == Some(u))
                    .map(|a| a.id.0.clone())
                    .filter(|id| id != &account_id)
                    .collect(),
                None => Vec::new(),
            };
            stale_ids.sort_unstable();
            stale_ids.dedup();
            if let Some(ref u) = uuid {
                st.accounts.retain(|a| a.uuid.as_ref() != Some(u));
            }
            let acct = crate::domain::account::Account {
                id: crate::domain::AccountId(account_id.clone()),
                kind: crate::domain::account::AccountKind::Microsoft,
                username,
                uuid,
                xuid,
                entitled,
                skin_ref: skin_path,
                last_used_ms: Some(crate::domain::id::now_ms()),
                auth_state: if entitled {
                    crate::domain::account::AuthState::Ready
                } else {
                    crate::domain::account::AuthState::NeedsEntitlement
                },
            };
            st.accounts.push(acct);
            st.config.active_account_id = Some(account_id.clone());
            // The new token is live, so a leftover marker for this id must not
            // delete it. Replaced rows keep a durable deletion marker until
            // secure storage confirms their tokens are gone.
            st.config
                .pending_token_deletions
                .retain(|id| id != &account_id);
            for id in &stale_ids {
                if !st.config.pending_token_deletions.iter().any(|p| p == id) {
                    st.config.pending_token_deletions.push(id.clone());
                }
            }

            match st.save() {
                Ok(()) => {
                    drop(st);
                    // `secret-tool` costs ~100 ms per delete; duplicates are
                    // rare, but never block the event loop on cleanup.
                    spawn_token_cleanup(stale_ids);
                }
                Err(e) => {
                    // `AppState::save` rolls all five files back on failure, so
                    // disk still holds the previous accounts and the new row was
                    // never written. Restore memory to match, and remove the
                    // refresh token that was stored before this event: it has no
                    // account row, so nothing else would ever reference it.
                    st.accounts = previous_accounts;
                    st.config.active_account_id = previous_active;
                    st.config.pending_token_deletions = previous_pending;
                    if !st
                        .config
                        .pending_token_deletions
                        .iter()
                        .any(|id| id == &account_id)
                    {
                        st.config.pending_token_deletions.push(account_id.clone());
                    }
                    // Persist the rollback and the cleanup marker if the failure
                    // was transient. If the five-file save fails again, write
                    // config.json alone: the marker is independent of the other
                    // four files, and this keeps the retry durable even when a
                    // second storage error hits the rollback.
                    if st.save().is_err() {
                        let _ = crate::persistence::storage::write_json_atomic(
                            &st.paths.config_file(),
                            &st.config,
                        );
                    }
                    drop(st);
                    spawn_token_cleanup(vec![account_id]);
                    state.borrow_mut().notify(format!(
                        "Microsoft sign-in could not be saved: {e}. The temporary saved session was discarded."
                    ));
                }
            }
        }
        AppEvent::AuthRefreshed {
            account_id,
            username,
            uuid,
            xuid,
            entitled,
            skin_path,
        } => {
            let mut st = state.borrow_mut();
            if let Some(acct) = st.accounts.iter_mut().find(|a| a.id.0 == account_id) {
                acct.username = username;
                acct.uuid = uuid;
                acct.xuid = xuid;
                acct.entitled = entitled;
                if skin_path.is_some() {
                    acct.skin_ref = skin_path;
                }
                acct.last_used_ms = Some(crate::domain::id::now_ms());
                acct.auth_state = if entitled {
                    crate::domain::account::AuthState::Ready
                } else {
                    crate::domain::account::AuthState::NeedsEntitlement
                };
                let name = acct.username.clone();
                match st.save() {
                    Ok(()) => st.notify(format!("Session refreshed for {name}.")),
                    Err(e) => st.notify(format!("Session refreshed, but save failed: {e}")),
                }
            }
        }
        AppEvent::AuthRefreshFailed { account_id, error } => {
            let mut st = state.borrow_mut();
            // Startup restore works from a boot-time snapshot, so an account may
            // have been removed while the refresh was in flight. Do not report a
            // failure for an account the user can no longer see.
            let Some(acct) = st.accounts.iter_mut().find(|a| a.id.0 == account_id) else {
                return;
            };
            acct.auth_state = crate::domain::account::AuthState::RefreshFailed;
            if error.contains("no saved session for this account") {
                // Nothing stored, so nothing died: mark the account so
                // Accounts offers sign-in, but do not nag. This fires on
                // every startup until the user signs in, and a banner here
                // would read as a recurring failure.
            } else if crate::services::authentication::is_expired_session(&error) {
                st.notify("Microsoft session expired. Sign in again in Accounts.");
            } else {
                st.notify(format!(
                    "Saved Microsoft session could not be refreshed: {error}"
                ));
            }
        }
        AppEvent::TokenDeletionSucceeded { account_id } => {
            let mut st = state.borrow_mut();
            let before = st.config.pending_token_deletions.len();
            st.config
                .pending_token_deletions
                .retain(|id| id != &account_id);
            if st.config.pending_token_deletions.len() != before {
                if let Err(e) = st.save() {
                    st.notify(format!("Could not record saved-session cleanup: {e}"));
                }
            }
        }
        _ => {}
    }
}
