//! UI event handling: the channel callback fan-out lives here so the
//! binary entry point stays a thin startup sequence.

pub(crate) mod auth;
pub(crate) mod install;
pub(crate) mod launch;
pub(crate) mod signin;
pub(crate) mod versions;

use crate::app::events::AppEvent;
use crate::app::state::AppState;

pub type SharedState = std::rc::Rc<std::cell::RefCell<AppState>>;

thread_local! {
    /// Sender for the app's event channel, installed right after the channel is
    /// created. Used by off-thread token cleanup to report completion.
    pub static EVENT_SENDER: std::cell::RefCell<
        Option<windui::prelude::Sender<crate::app::events::AppEvent>>,
    > = const { std::cell::RefCell::new(None) };
}

/// Install the event-channel sender for off-thread token cleanup.
/// Called once from the binary entry point after the channel is created.
pub fn set_event_sender(tx: windui::prelude::Sender<crate::app::events::AppEvent>) {
    EVENT_SENDER.with(|slot| *slot.borrow_mut() = Some(tx));
}

pub(super) fn spawn_token_cleanup(account_ids: Vec<String>) {
    if account_ids.is_empty() {
        return;
    }
    let sender = EVENT_SENDER.with(|slot| slot.borrow().clone());
    std::thread::spawn(move || {
        for id in account_ids {
            // Never delete under an in-flight refresh: the refresh worker can
            // re-store a rotated token after the delete, which would leave a
            // live credential with no account row and no retry marker. The
            // marker written before this cleanup makes the next startup retry
            // cover the deferred case.
            let Some(_refresh_guard) = crate::app::auth_guard::try_begin_session_refresh(&id)
            else {
                eprintln!("[auth] saved-session cleanup deferred for {id}: refresh in flight");
                continue;
            };
            match crate::platform::secure_storage::SecureStorage::delete(
                "sparrow-launcher",
                &format!("ms-refresh-{id}"),
            ) {
                Ok(()) => {
                    if let Some(tx) = &sender {
                        let _ = tx.send(crate::app::events::AppEvent::TokenDeletionSucceeded {
                            account_id: id,
                        });
                    }
                }
                Err(e) => eprintln!("[auth] saved-session cleanup failed for {id}: {e}"),
            }
        }
    });
}

/// Fan out one channel event to the owning submodule. Behavior matches the
/// previous single `handle_event` function exactly; only the location changed.
pub fn handle_event(state: &SharedState, event: AppEvent) {
    match event {
        AppEvent::Toast { .. }
        | AppEvent::DismissNotification { .. }
        | AppEvent::MsSignInCode { .. }
        | AppEvent::MsSignInExchanging
        | AppEvent::MsSignInFailed { .. }
        | AppEvent::MsSignInCancelled { .. }
        | AppEvent::DismissMsSignIn
        | AppEvent::AuthChanged
        | AppEvent::InstancesChanged => signin::handle_signin(state, event),
        AppEvent::VersionsLoaded { .. }
        | AppEvent::VersionsLoadFailed { .. }
        | AppEvent::LoaderVersionsLoaded { .. }
        | AppEvent::LoaderVersionsLoadFailed { .. }
        | AppEvent::JavaDetected { .. }
        | AppEvent::JavaDetectFailed { .. } => versions::handle_versions(state, event),
        AppEvent::AuthSuccess { .. }
        | AppEvent::AuthRefreshed { .. }
        | AppEvent::AuthRefreshFailed { .. }
        | AppEvent::TokenDeletionSucceeded { .. } => auth::handle_auth(state, event),
        AppEvent::InstallProgress { .. } | AppEvent::InstallFinished { .. } => {
            install::handle_install(state, event)
        }
        AppEvent::LaunchStarted { .. }
        | AppEvent::LaunchExited { .. }
        | AppEvent::LaunchAborted { .. } => launch::handle_launch(state, event),
        _ => {}
    }
}
