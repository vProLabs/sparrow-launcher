use crate::app::state::{MsSignInMethod, MsSignInPhase, MsSignInUi};
use crate::ui::shell::SharedState;
use std::rc::Rc;

/// Secondary sign-in method: open the Microsoft browser page and let the user
/// paste the redirect address back. The device-code poll loop is asked to stop;
/// its later cancellation event is ignored while this modal is open.
pub(crate) fn use_browser_sign_in(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
) {
    let cfg = {
        let s = state.borrow();
        crate::services::authentication::MsAuthConfig::from_configured(
            s.config.ms_client_id.as_deref(),
        )
    };
    if !cfg.is_configured() {
        let _ = tx.send(crate::app::events::AppEvent::Toast {
            message: "Microsoft sign-in is not configured correctly.".into(),
        });
        return;
    }
    crate::app::auth_guard::cancel_interactive_sign_in();
    let url = crate::services::authentication::authorize_url(&cfg);
    {
        let mut s = state.borrow_mut();
        s.ms_sign_in = Some(MsSignInUi {
            phase: MsSignInPhase::AwaitingBrowserCode,
            method: MsSignInMethod::Browser,
            verification_uri: url.clone(),
            user_code: String::new(),
            message: "Sign in at Microsoft, then copy the full address of the page you land on and paste it below.".into(),
        });
    }
    refresh_cb();
    if let Err(e) = crate::platform::browser::open_url(&url) {
        let _ = tx.send(crate::app::events::AppEvent::Toast {
            message: format!("Could not open the browser: {e}. Open this address manually: {url}"),
        });
    }
}

/// Finish the browser flow from the pasted redirect address or code.
pub(crate) fn complete_browser_sign_in(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    pasted: String,
) {
    let Some(code) = crate::services::authentication::extract_authorization_code(&pasted) else {
        if let Some(ui) = state.borrow_mut().ms_sign_in.as_mut() {
            ui.message = "That value did not contain a sign in code. Copy the full address of the page after signing in, or paste the code itself.".into();
        }
        refresh_cb();
        return;
    };
    let cfg = {
        let s = state.borrow();
        crate::services::authentication::MsAuthConfig::from_configured(
            s.config.ms_client_id.as_deref(),
        )
    };
    {
        let mut s = state.borrow_mut();
        if let Some(ui) = s.ms_sign_in.as_mut() {
            ui.phase = MsSignInPhase::Exchanging;
            ui.message = "Verifying the browser sign-in with Microsoft...".into();
        }
    }
    refresh_cb();
    let tx2 = (**tx).clone();
    let skins_dir = state.borrow().paths.skins_dir.clone();
    std::thread::spawn(
        move || match crate::services::authentication::exchange_authorization_code(&cfg, &code) {
            Ok(tok) => {
                match crate::services::authentication::complete_microsoft_auth(&tok.access_token) {
                    Ok(mc) => super::finish_sign_in(&tx2, &skins_dir, &tok, mc),
                    Err(e) => {
                        let _ = tx2.send(crate::app::events::AppEvent::MsSignInFailed {
                            error: format!("Microsoft auth chain failed: {e}"),
                        });
                    }
                }
            }
            Err(e) => {
                let _ = tx2.send(crate::app::events::AppEvent::MsSignInFailed {
                    error: format!("Microsoft sign-in failed: {e}"),
                });
            }
        },
    );
}
