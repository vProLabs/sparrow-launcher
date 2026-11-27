use super::{EventSender, SharedState};
use std::rc::Rc;
use windui::prelude::*;

/// Focused Microsoft sign-in modal. A full-window dim scrim sits above every
/// other element (windui exposes no backdrop-blur API, so a 55% black dim is
/// the closest focus treatment); the panel shows the device code with focused
/// instructions plus Copy, Open, and Cancel actions. ESC is handled in `main.rs`.
pub(super) fn build_ms_sign_in(
    state: SharedState,
    refresh: Signal<u64>,
    tx: Rc<EventSender>,
) -> Element {
    let visible_state = state.clone();
    let key_state = state.clone();
    let key = refresh.map(move |_| key_state.borrow().ms_sign_in.clone());
    // Kept outside the panel so the pasted browser address survives every
    // state-driven rebuild of the modal.
    let browser_code = signal(String::new());
    Element::stack()
        .fill()
        .bg(Color::rgba(0, 0, 0, 140))
        .visible_when(move || visible_state.borrow().ms_sign_in.is_some())
        .child(
            Element::switcher(key, move |opt| match opt {
                Some(ui) => ms_sign_in_panel(ui, state.clone(), refresh, tx.clone(), browser_code),
                None => Element::col(),
            })
            .align(Align::Center),
        )
}

fn ms_sign_in_panel(
    ui: crate::app::state::MsSignInUi,
    state: SharedState,
    refresh: Signal<u64>,
    tx: Rc<EventSender>,
    browser_code: Signal<String>,
) -> Element {
    use crate::app::state::MsSignInMethod;
    use crate::app::state::MsSignInPhase as Phase;
    let is_browser = ui.method == MsSignInMethod::Browser;
    let has_code = !is_browser && !ui.user_code.is_empty();
    let exchanging = matches!(ui.phase, Phase::Exchanging);
    let close_label = if matches!(ui.phase, Phase::Error) {
        "Close"
    } else {
        "Cancel"
    };

    let state_close = state.clone();
    let title_row = Element::row()
        .width_match()
        .cross(Align::Center)
        .child(
            Element::label("Sign in with Microsoft")
                .font_size(20.0)
                .font_weight(700)
                .fg_role(Role::Text)
                .weight(1.0),
        )
        .child(
            Element::icon_button("\u{2715}")
                .size(28, 28)
                .fg_role(Role::TextMuted)
                .on_click(move |_| {
                    if !is_browser {
                        crate::app::auth_guard::cancel_interactive_sign_in();
                    }
                    state_close.borrow_mut().ms_sign_in = None;
                    refresh.set(refresh.get().wrapping_add(1));
                }),
        );

    let mut col = Element::col()
        .width(440)
        .bg_role(Role::Surface)
        .corner(10.0)
        .padding(24)
        .spacing(12)
        .child(title_row);

    if is_browser {
        col = col
            .child(
                Element::label(
                    "1  A Microsoft sign-in page was opened in your browser. If it did not open, use Open Microsoft below.",
                )
                .font_size(13.0)
                .fg_role(Role::TextMuted),
            )
            .child(
                Element::label("2  Sign in and approve the request for Minecraft.")
                    .font_size(13.0)
                    .fg_role(Role::TextMuted),
            )
            .child(
                Element::label(
                    "3  Copy the full address of the page you land on, then paste it here.",
                )
                .font_size(13.0)
                .fg_role(Role::TextMuted),
            )
            .child(
                Element::text_input(browser_code, "Paste the page address or code")
                    .width_match(),
            );
    } else {
        col = col
            .child(
                Element::label(
                    "1  Open the Microsoft sign-in page (a browser tab was opened for you; if it didn't open, use the button below).",
                )
                .font_size(13.0)
                .fg_role(Role::TextMuted),
            )
            .child(
                Element::label("2  Enter this code on the Microsoft page:")
                    .font_size(13.0)
                    .fg_role(Role::TextMuted),
            );
        if has_code {
            col = col
                .child(
                    Element::label(ui.user_code.clone())
                        .font_size(32.0)
                        .font_weight(700)
                        .fg_role(Role::Text),
                )
                .child(
                    Element::label(ui.verification_uri.clone())
                        .font_size(12.0)
                        .fg_role(Role::TextMuted)
                        .max_lines(1),
                )
                .child(
                    Element::label(
                        "3  Approve the request, then return here. The launcher finishes the sign-in on its own.",
                    )
                    .font_size(13.0)
                    .fg_role(Role::TextMuted),
                );
        }
    }

    col = col.child(
        Element::label(ui.message.clone())
            .font_size(13.0)
            .fg_role(Role::TextMuted),
    );

    let code_copy = ui.user_code.clone();
    let uri_open = ui.verification_uri.clone();
    let tx_open = tx.clone();
    let state_cancel = state;
    let mut buttons = Element::row().spacing(8);

    if is_browser {
        let pasted = browser_code;
        let state_complete = state_cancel.clone();
        let tx_complete = tx.clone();
        buttons = buttons
            .child(
                Element::button("Complete Sign-In")
                    .disabled(exchanging)
                    .on_click(move |_| {
                        let refresh_cb: Rc<dyn Fn()> =
                            Rc::new(move || refresh.set(refresh.get().wrapping_add(1)));
                        crate::ui::pages::accounts::complete_browser_sign_in(
                            &state_complete,
                            &refresh_cb,
                            &tx_complete,
                            pasted.get(),
                        );
                    }),
            )
            .child(
                Element::button("Open Microsoft")
                    .neutral()
                    .outline()
                    .on_click(move |_| {
                        if let Err(e) = crate::platform::browser::open_url(&uri_open) {
                            let _ = tx_open.send(crate::app::events::AppEvent::Toast {
                                message: format!("Could not open the browser: {e}"),
                            });
                        }
                    }),
            );
    } else if has_code {
        let state_browser = state_cancel.clone();
        let tx_browser = tx.clone();
        buttons = buttons
            .child(Element::button("Copy Code").on_click(move |ctx| {
                ctx.clipboard_set(&code_copy);
            }))
            .child(
                Element::button("Open Microsoft")
                    .neutral()
                    .outline()
                    .on_click(move |_| {
                        if let Err(e) = crate::platform::browser::open_url(&uri_open) {
                            let _ = tx_open.send(crate::app::events::AppEvent::Toast {
                                message: format!("Could not open the browser: {e}"),
                            });
                        }
                    }),
            )
            .child(
                Element::button("Use Browser Instead")
                    .neutral()
                    .outline()
                    .on_click(move |_| {
                        let refresh_cb: Rc<dyn Fn()> =
                            Rc::new(move || refresh.set(refresh.get().wrapping_add(1)));
                        crate::ui::pages::accounts::use_browser_sign_in(
                            &state_browser,
                            &refresh_cb,
                            &tx_browser,
                        );
                    }),
            );
    }

    buttons = buttons.child(Element::flex_spacer()).child(
        Element::button(close_label)
            .neutral()
            .outline()
            .on_click(move |_| {
                if !is_browser {
                    crate::app::auth_guard::cancel_interactive_sign_in();
                }
                state_cancel.borrow_mut().ms_sign_in = None;
                refresh.set(refresh.get().wrapping_add(1));
            }),
    );
    col.child(buttons)
}
