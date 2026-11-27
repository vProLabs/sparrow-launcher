use crate::domain::account::{Account, AccountKind, AuthState};
use crate::domain::id::{new_id, now_ms};
use crate::domain::AccountId;
use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn add_local_profile(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    name_input: Signal<String>,
) {
    let mut s = state.borrow_mut();
    let typed = name_input.get().trim().to_string();
    let username = if typed.is_empty() {
        let n = s
            .accounts
            .iter()
            .filter(|a| matches!(a.kind, AccountKind::Local))
            .count()
            + 1;
        format!("Player{n}")
    } else {
        typed
    };
    let id = new_id("acct");
    let acct = Account {
        id: AccountId(id.clone()),
        kind: AccountKind::Local,
        username: username.clone(),
        uuid: None,
        xuid: None,
        entitled: false,
        skin_ref: None,
        last_used_ms: Some(now_ms()),
        auth_state: AuthState::Local,
    };
    s.config.active_account_id = Some(id);
    s.accounts.push(acct);
    match s.save() {
        Ok(()) => s.notify(format!("Cracked account {username} added.")),
        Err(e) => s.notify(format!("Failed to save account: {e}")),
    }
    drop(s);
    name_input.set(String::new());
    refresh_cb();
}

pub(super) fn use_account(state: &SharedState, account_id: &str, refresh_cb: &Rc<dyn Fn()>) {
    let mut s = state.borrow_mut();
    let name = s
        .accounts
        .iter_mut()
        .find(|a| a.id.0 == account_id)
        .map(|a| {
            a.last_used_ms = Some(now_ms());
            a.username.clone()
        });
    if let Some(name) = name {
        s.config.active_account_id = Some(account_id.to_string());
        match s.save() {
            Ok(()) => s.notify(format!("Active account: {name}")),
            Err(e) => s.notify(format!("Failed to save active account: {e}")),
        }
    }
    drop(s);
    refresh_cb();
}

pub(super) fn remove_account(
    state: &SharedState,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    account_id: &str,
    refresh_cb: &Rc<dyn Fn()>,
) {
    // A refresh in flight owns the rotating token; removing the account under it
    // would let the worker write a fresh token after the deletion. Refuse briefly
    // instead of trying to reason about that interleaving.
    let refresh_guard = match crate::app::auth_guard::try_begin_session_refresh(account_id) {
        Some(guard) => guard,
        None => {
            let mut s = state.borrow_mut();
            s.notify("This account is being refreshed. Try removing it again in a moment.");
            drop(s);
            refresh_cb();
            return;
        }
    };

    // Persist the removal before touching the refresh token. If the save fails,
    // disk still lists the account, so its token must stay valid and the
    // in-memory removal is rolled back to match disk.
    let outcome: Result<String, (String, String)> = {
        let mut s = state.borrow_mut();
        let Some(pos) = s.accounts.iter().position(|a| a.id.0 == account_id) else {
            drop(s);
            return;
        };
        let account = s.accounts.remove(pos);
        let username = account.username.clone();
        let previous_active = s.config.active_account_id.clone();
        if previous_active.as_deref() == Some(account_id) {
            s.config.active_account_id = None;
        }
        // Mark the token deletion before the account row is persisted. A crash
        // between this save and the keyring delete would otherwise leave a live
        // refresh token with no record that it must be removed.
        let pushed_pending = account.kind == AccountKind::Microsoft
            && !s
                .config
                .pending_token_deletions
                .iter()
                .any(|id| id == account_id);
        if pushed_pending {
            s.config
                .pending_token_deletions
                .push(account_id.to_string());
        }
        match s.save() {
            Ok(()) => Ok(username),
            Err(e) => {
                s.accounts.insert(pos, account);
                s.config.active_account_id = previous_active;
                if pushed_pending {
                    s.config
                        .pending_token_deletions
                        .retain(|id| id != account_id);
                }
                Err((
                    username,
                    format!("{e} (config dir {})", s.paths.config_dir.display()),
                ))
            }
        }
    };

    match outcome {
        Ok(username) => {
            // The account is gone from disk, so its saved session is unreachable.
            // `secret-tool` takes ~100 ms, so delete on a worker: blocking the UI
            // thread here froze the window on every removal. The refresh guard
            // moves with the work, otherwise a refresh could read the old token
            // during the delete and store a fresh one afterwards.
            let tx = (**tx).clone();
            let account_id = account_id.to_string();
            std::thread::spawn(move || {
                let _refresh_guard = refresh_guard;
                let delete_result = crate::platform::secure_storage::SecureStorage::delete(
                    "sparrow-launcher",
                    &format!("ms-refresh-{account_id}"),
                );
                match delete_result {
                    Ok(()) => {
                        let _ = tx.send(crate::app::events::AppEvent::TokenDeletionSucceeded {
                            account_id: account_id.clone(),
                        });
                        let _ = tx.send(crate::app::events::AppEvent::Toast {
                            message: format!("Account {username} removed."),
                        });
                    }
                    Err(e) => {
                        // The pending marker persists, so the next start retries.
                        let _ = tx.send(crate::app::events::AppEvent::Toast {
                            message: format!(
                                "Account {username} removed, but its saved session could not be deleted: {e}. It will be retried on the next start."
                            ),
                        });
                    }
                }
            });
        }
        Err((username, error)) => {
            drop(refresh_guard);
            let mut s = state.borrow_mut();
            s.notify(format!(
                "Account {username} was not removed: could not save ({error}). Its saved session was kept; fix the config directory and try again."
            ));
        }
    }
    refresh_cb();
}
