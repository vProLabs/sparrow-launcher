use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn build(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    name_input: Signal<String>,
    key: super::AccountsKey,
) -> Element {
    let active = key
        .rows
        .iter()
        .find(|row| row.3)
        .map(|row| {
            let kind = if row.2.starts_with("Microsoft") {
                "Microsoft"
            } else {
                "Cracked"
            };
            format!("{} ({kind})", row.1)
        })
        .unwrap_or_else(|| "None".into());
    let interactive = key.interactive;
    let rows = key.rows;

    let mut list = Element::col().width_match().spacing(6);
    if rows.is_empty() {
        list = list.child(
            Element::label("No accounts yet. Sign in or add a cracked account.")
                .font_size(13.0)
                .fg_role(Role::TextMuted),
        );
    }
    for (id, name, state_label, is_active) in rows {
        let state_use = state.clone();
        let refresh_use = refresh_cb.clone();
        let id_use = id.clone();
        let state_remove = state.clone();
        let refresh_remove = refresh_cb.clone();
        let tx_remove = tx.clone();
        let id_remove = id.clone();
        let state_refresh = state.clone();
        let tx_refresh = tx.clone();
        let id_refresh = id.clone();
        let is_ms = state_label.starts_with("Microsoft");
        let needs_refresh = state_label.contains("expired") || state_label.contains("signed out");
        let label_text = if is_active {
            format!("{state_label} · active")
        } else {
            state_label.clone()
        };
        let row = Element::row()
            .width_match()
            .padding(10)
            .corner(8.0)
            .bg_role(if is_active {
                Role::SurfaceAlt
            } else {
                Role::Surface
            })
            .border_role(Role::Border, 1)
            .spacing(8)
            .child(
                Element::col()
                    .weight(1.0)
                    .spacing(2)
                    .child(Element::label(name).fg_role(Role::Text))
                    .child(
                        Element::label(label_text)
                            .font_size(11.0)
                            .fg_role(Role::TextMuted),
                    ),
            );
        let row = if is_active {
            // Already signed in: the button stays visible but is greyed out and
            // does not accept clicks, matching the "can't log in twice" rule.
            row.child(Element::button("Login").disabled(true))
        } else {
            row.child(Element::button("Login").on_click(move |_| {
                super::local::use_account(&state_use, &id_use, &refresh_use);
            }))
        };
        let row = if is_ms {
            let label = if needs_refresh { "Refresh" } else { "Re-auth" };
            row.child(
                Element::button(label)
                    .neutral()
                    .outline()
                    .on_click(move |_| {
                        super::session::refresh_session(&state_refresh, &tx_refresh, &id_refresh);
                    }),
            )
        } else {
            row
        };
        list = list.child(
            row.child(
                Element::button("Remove")
                    .neutral()
                    .outline()
                    .on_click(move |_| {
                        super::local::remove_account(
                            &state_remove,
                            &tx_remove,
                            &id_remove,
                            &refresh_remove,
                        );
                    }),
            ),
        );
    }

    Element::col()
        .fill()
        .padding(20)
        .spacing(12)
        .child(
            Element::label("ACCOUNTS")
                .font_size(10.0)
                .fg_role(Role::TextDisabled),
        )
        .child(
            Element::col()
                .width_match()
                .padding(14)
                .corner(10.0)
                .bg_role(Role::Surface)
                .border_role(Role::Border, 1)
                .spacing(8)
                .child(Element::label(format!("Active: {active}")).fg_role(Role::Text))
                .child(Element::row().spacing(8).child(
                    Element::text_input(name_input, "Cracked username")
                        .width(200),
                ))
                .child(
                    {
                        let mut row = Element::row()
                            .spacing(8)
                            .child(Element::button("Add Cracked Account").on_click({
                                let state = state.clone();
                                let refresh_cb = refresh_cb.clone();
                                move |_| super::local::add_local_profile(&state, &refresh_cb, name_input)
                            }))
                            .child(
                                Element::button("Sign in Microsoft")
                                    .neutral()
                                    .outline()
                                    .on_click({
                                        let state = state.clone();
                                        let refresh_sign_in = refresh_cb.clone();
                                        let tx = tx.clone();
                                        move |_| {
                                            super::session::microsoft_sign_in(&state, &refresh_sign_in, &tx)
                                        }
                                    }),
                            );
                        if interactive {
                            row = row.child(
                                Element::button("Cancel Sign-in")
                                    .neutral()
                                    .outline()
                                    .on_click({
                                        let tx = tx.clone();
                                        move |_| {
                                            crate::app::auth_guard::cancel_interactive_sign_in();
                                            let _ = tx.send(crate::app::events::AppEvent::Toast {
                                                message: "Cancelling Microsoft sign-in. This can take a few seconds.".into(),
                                            });
                                        }
                                    }),
                            );
                        }
                        row
                    },
                ),
        )
        .child(
            Element::col()
                .width_match()
                .weight(1.0)
                .padding(14)
                .corner(10.0)
                .bg_role(Role::Surface)
                .border_role(Role::Border, 1)
                .spacing(8)
                .child(
                    Element::label("SAVED ACCOUNTS")
                        .font_size(10.0)
                        .fg_role(Role::TextDisabled),
                )
                // The Accounts page itself stays fixed (no page-level scroll),
                // but the list needs its own viewport: with 5+ accounts an
                // unscrolled column overflows the card and silently hides the
                // later rows and their Use/Remove buttons.
                .child(
                    Element::scroll()
                        .weight(1.0)
                        .width_match()
                        .child(list),
                ),
        )
        .child(
            Element::label("Device-code sign-in. Tokens are never stored in plaintext; secure storage is used when available.")
                .font_size(11.0)
                .fg_role(Role::TextMuted),
        )
}
