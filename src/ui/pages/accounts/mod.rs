pub mod browser;
pub mod list;
pub mod local;
pub mod session;

pub(crate) use self::browser::{complete_browser_sign_in, use_browser_sign_in};

use crate::domain::account::AccountKind;
use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

/// Everything the Accounts page renders, in a comparable form.
///
/// Keying the switcher on this instead of the raw `refresh` counter keeps the
/// page (and its username text field, which would otherwise lose focus) intact
/// when unrelated app events (install progress, download ticks, toasts for
/// other work) bump the global counter.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct AccountsKey {
    pub(super) rows: Vec<AccountRow>,
    pub(super) interactive: bool,
}

/// id, username, state label, is-active.
pub(super) type AccountRow = (String, String, String, bool);

fn capture(state: &SharedState) -> AccountsKey {
    let s = state.borrow();
    let rows = s
        .accounts
        .iter()
        .map(|a| {
            let state_label = match (&a.kind, &a.auth_state) {
                (AccountKind::Local, _) => "Cracked".to_string(),
                (_, crate::domain::account::AuthState::Ready) => {
                    "Microsoft · signed in".to_string()
                }
                (_, crate::domain::account::AuthState::RefreshFailed) => {
                    "Microsoft · session expired".to_string()
                }
                (_, crate::domain::account::AuthState::NeedsEntitlement) => {
                    "Microsoft · no Java Edition".to_string()
                }
                _ => "Microsoft · signed out".to_string(),
            };
            let is_active = s.config.active_account_id.as_deref() == Some(&a.id.0);
            (a.id.0.clone(), a.username.clone(), state_label, is_active)
        })
        .collect();
    AccountsKey {
        rows,
        interactive: crate::app::auth_guard::interactive_sign_in_active(),
    }
}

pub fn page(
    state: SharedState,
    refresh: Signal<u64>,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    _nav: Rc<dyn Fn(usize)>,
) -> Element {
    let name_input = signal(String::new());
    let state_for_key = state.clone();
    let key = refresh.map(move |_| capture(&state_for_key));
    Element::switcher(key, move |key| {
        list::build(
            state.clone(),
            refresh_cb.clone(),
            tx.clone(),
            name_input,
            key,
        )
    })
}

/// Shared tail of both sign-in flows: persist the refresh token, cache the
/// skin, and tell the app who signed in.
pub(crate) fn finish_sign_in(
    tx: &windui::prelude::Sender<crate::app::events::AppEvent>,
    skins_dir: &std::path::Path,
    tok: &crate::services::authentication::TokenResponse,
    mc: crate::services::authentication::McAuthResult,
) {
    let account_id = crate::domain::id::new_id("acct");
    // Cache the account real skin texture so Home can render it; failure is
    // nonfatal (Steve fallback).
    let skin_path = mc.skin_url.as_deref().and_then(|url| {
        crate::services::skins::cache_skin_from_url(skins_dir, &account_id, url)
            .ok()
            .map(|(p, _)| p.to_string_lossy().to_string())
    });
    let mut persisted = true;
    if let Some(rt) = tok.refresh_token.as_deref() {
        if let Err(e) = crate::services::authentication::store_refresh_token(&account_id, rt) {
            persisted = false;
            let _ = tx.send(crate::app::events::AppEvent::Toast {
                message: format!("Signed in, but refresh token was not persisted: {e}"),
            });
        }
    }
    let _ = tx.send(crate::app::events::AppEvent::AuthSuccess {
        account_id,
        username: mc.username,
        uuid: Some(mc.uuid),
        xuid: mc.xuid,
        entitled: mc.entitled,
        skin_path,
    });
    if persisted {
        let _ = tx.send(crate::app::events::AppEvent::Toast {
            message: if mc.entitled {
                "Microsoft account signed in.".into()
            } else {
                "Microsoft account signed in, but Minecraft entitlement not confirmed.".into()
            },
        });
    }
}
