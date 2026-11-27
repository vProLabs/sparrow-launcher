use crate::app::state::{MsSignInPhase, MsSignInUi};
use crate::ui::shell::SharedState;
use std::rc::Rc;

pub(super) fn refresh_session(
    state: &SharedState,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    account_id: &str,
) {
    use crate::app::events::AppEvent;
    // Serialize with the startup restore and with another manual click: both
    // would otherwise exchange the same rotating refresh token.
    let permit = match crate::app::auth_guard::try_begin_session_refresh(account_id) {
        Some(permit) => permit,
        None => {
            let _ = tx.send(AppEvent::Toast {
                message: "A session refresh is already in progress for this account.".into(),
            });
            return;
        }
    };
    let cfg = {
        let s = state.borrow();
        crate::services::authentication::MsAuthConfig::from_configured(
            s.config.ms_client_id.as_deref(),
        )
    };
    let tx2 = (**tx).clone();
    let account_id = account_id.to_string();
    let skins_dir = state.borrow().paths.skins_dir.clone();
    std::thread::spawn(move || {
        // Hold the per-account slot until every exit path has finished.
        let _permit = permit;
        // Secure-storage lookups spawn `secret-tool` (~100 ms); keep them off the
        // UI thread so clicking Refresh never freezes the window.
        let token = match crate::services::authentication::load_refresh_token(&account_id) {
            Ok(Some(t)) => t,
            Ok(None) => {
                let _ = tx2.send(AppEvent::Toast {
                    message: "No saved session for this account. Sign in again.".into(),
                });
                return;
            }
            Err(e) => {
                let _ = tx2.send(AppEvent::Toast {
                    message: format!("Cannot read saved session: {e}"),
                });
                return;
            }
        };
        let result = (|| -> crate::domain::errors::AppResult<_> {
            let tok = crate::services::authentication::refresh_access_token(&cfg, &token)?;
            let mc = crate::services::authentication::complete_microsoft_auth(&tok.access_token)?;
            if let Some(rt) = tok.refresh_token {
                crate::services::authentication::store_refresh_token(&account_id, &rt)?;
            }
            Ok(mc)
        })();
        match result {
            Ok(mc) => {
                let skin_path = mc.skin_url.as_deref().and_then(|url| {
                    crate::services::skins::cache_skin_from_url(&skins_dir, &account_id, url)
                        .ok()
                        .map(|(p, _)| p.to_string_lossy().to_string())
                });
                let _ = tx2.send(AppEvent::AuthRefreshed {
                    account_id,
                    username: mc.username,
                    uuid: Some(mc.uuid),
                    xuid: mc.xuid,
                    entitled: mc.entitled,
                    skin_path,
                });
            }
            Err(e) => {
                let _ = tx2.send(AppEvent::AuthRefreshFailed {
                    account_id,
                    error: e.to_string(),
                });
            }
        }
    });
}

pub(super) fn microsoft_sign_in(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
) {
    let s = state.borrow();
    let cfg = crate::services::authentication::MsAuthConfig::from_configured(
        s.config.ms_client_id.as_deref(),
    );
    drop(s);
    if !cfg.is_configured() {
        let _ = tx.send(crate::app::events::AppEvent::Toast {
            message: "Microsoft sign-in is not configured correctly.".into(),
        });
        return;
    }
    // One device code flow per process: a second click would request another code
    // and open another browser tab while the first loop is still polling.
    let permit = match crate::app::auth_guard::try_begin_interactive_sign_in() {
        Some(permit) => permit,
        None => {
            let _ = tx.send(crate::app::events::AppEvent::Toast {
                message: "Microsoft sign-in is already in progress.".into(),
            });
            return;
        }
    };
    // Open the focused modal immediately so the click has visible feedback
    // while the network request runs.
    state.borrow_mut().ms_sign_in = Some(MsSignInUi {
        phase: MsSignInPhase::RequestingCode,
        method: crate::app::state::MsSignInMethod::DeviceCode,
        verification_uri: String::new(),
        user_code: String::new(),
        message: "Contacting Microsoft for a sign in code.".into(),
    });
    refresh_cb();
    let tx2 = (**tx).clone();
    let skins_dir = state.borrow().paths.skins_dir.clone();
    std::thread::spawn(move || {
        // Hold the sign in slot until the loop exits (token, error or timeout).
        let _permit = permit;
        match crate::services::authentication::start_device_code(&cfg) {
            Ok(dc) => {
                let _ = tx2.send(crate::app::events::AppEvent::MsSignInCode {
                    verification_uri: dc.verification_uri.clone(),
                    user_code: dc.user_code.clone(),
                    expires_in: dc.expires_in,
                });
                let _ = crate::platform::browser::open_url(&dc.verification_uri);
                let start = std::time::Instant::now();
                let timeout = std::time::Duration::from_secs(dc.expires_in);
                let mut interval = std::time::Duration::from_secs(dc.interval.max(5));
                loop {
                    if start.elapsed() > timeout {
                        let _ = tx2.send(crate::app::events::AppEvent::MsSignInCancelled {
                            reason: "Microsoft sign-in timed out. Please try again.".into(),
                        });
                        break;
                    }
                    std::thread::sleep(interval);
                    if crate::app::auth_guard::take_interactive_sign_in_cancel() {
                        let _ = tx2.send(crate::app::events::AppEvent::MsSignInCancelled {
                            reason: "Microsoft sign-in cancelled.".into(),
                        });
                        break;
                    }
                    match crate::services::authentication::poll_device_code(&cfg, &dc.device_code) {
                        Ok(crate::services::authentication::PollOutcome::Token(tok)) => {
                            let _ = tx2.send(crate::app::events::AppEvent::MsSignInExchanging);
                            match crate::services::authentication::complete_microsoft_auth(
                                &tok.access_token,
                            ) {
                                Ok(mc) => {
                                    super::finish_sign_in(&tx2, &skins_dir, &tok, mc);
                                }
                                Err(e) => {
                                    let _ =
                                        tx2.send(crate::app::events::AppEvent::MsSignInFailed {
                                            error: format!("Microsoft auth chain failed: {e}"),
                                        });
                                }
                            }
                            break;
                        }
                        Ok(crate::services::authentication::PollOutcome::SlowDown) => {
                            // RFC 8628: increase the polling interval by 5s only on slow down.
                            interval = std::cmp::min(
                                interval + std::time::Duration::from_secs(5),
                                std::time::Duration::from_secs(30),
                            );
                        }
                        Ok(crate::services::authentication::PollOutcome::Pending) => {}
                        Err(e) => {
                            let _ = tx2.send(crate::app::events::AppEvent::MsSignInFailed {
                                error: format!("Microsoft sign-in failed: {e}"),
                            });
                            break;
                        }
                    }
                }
            }
            Err(e) => {
                let _ = tx2.send(crate::app::events::AppEvent::MsSignInFailed {
                    error: format!("Microsoft sign-in failed: {e}"),
                });
            }
        }
    });
}
