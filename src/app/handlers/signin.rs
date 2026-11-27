use super::SharedState;
use crate::app::events::AppEvent;

pub(super) fn handle_signin(state: &SharedState, event: AppEvent) {
    match event {
        AppEvent::Toast { message } => {
            eprintln!("[toast] {message}");
            state.borrow_mut().notify(message);
        }
        AppEvent::DismissNotification { id } => {
            state.borrow_mut().dismiss_notification(id);
        }
        AppEvent::MsSignInCode {
            verification_uri,
            user_code,
            expires_in,
        } => {
            let minutes = (expires_in / 60).max(1);
            let mut st = state.borrow_mut();
            // A browser-flow modal may already be open; a late device code from
            // the cancelled poll loop must not replace it.
            if st
                .ms_sign_in
                .as_ref()
                .is_some_and(|ui| ui.method == crate::app::state::MsSignInMethod::Browser)
            {
                return;
            }
            st.ms_sign_in = Some(crate::app::state::MsSignInUi {
                phase: crate::app::state::MsSignInPhase::AwaitingUser,
                method: crate::app::state::MsSignInMethod::DeviceCode,
                verification_uri,
                user_code,
                message: format!(
                    "Approve the sign-in in your browser, then return here. The code expires in about {minutes} minutes."
                ),
            });
        }
        AppEvent::MsSignInExchanging => {
            if let Some(ui) = state.borrow_mut().ms_sign_in.as_mut() {
                ui.phase = crate::app::state::MsSignInPhase::Exchanging;
                ui.message = "Code approved. Verifying with Minecraft...".into();
            }
        }
        AppEvent::MsSignInFailed { error } => {
            let mut st = state.borrow_mut();
            if let Some(ui) = st.ms_sign_in.as_mut() {
                ui.phase = crate::app::state::MsSignInPhase::Error;
                ui.message = error.clone();
            }
            st.notify(format!("Microsoft sign-in failed: {error}"));
        }
        AppEvent::MsSignInCancelled { reason } => {
            let mut st = state.borrow_mut();
            // The browser modal deliberately cancels the device-code loop when
            // the user switches methods; that late cancellation is not the
            // browser flow ending.
            if st
                .ms_sign_in
                .as_ref()
                .is_some_and(|ui| ui.method == crate::app::state::MsSignInMethod::Browser)
            {
                return;
            }
            st.ms_sign_in = None;
            st.notify(reason);
        }
        AppEvent::DismissMsSignIn => {
            state.borrow_mut().ms_sign_in = None;
        }
        AppEvent::AuthChanged | AppEvent::InstancesChanged => {}
        _ => {}
    }
}
