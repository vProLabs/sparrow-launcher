use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn section_title(text: &str) -> Element {
    Element::label(text)
        .font_size(10.0)
        .fg_role(Role::TextDisabled)
}

pub(super) fn divider() -> Element {
    Element::row()
        .width_match()
        .height(1)
        .bg_role(Role::Divider)
}

pub(super) fn instances_list(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    instances: &[(String, String)],
    empty: &str,
) -> Element {
    let mut col = Element::col().width_match().spacing(8);
    if instances.is_empty() {
        col = col.child(
            Element::label(empty)
                .fg_role(Role::TextMuted)
                .font_size(13.0),
        );
        return col;
    }
    for (name, id) in instances {
        let id = id.clone();
        let name = name.clone();
        let state2 = state.clone();
        let refresh2 = refresh_cb.clone();
        let tx2 = tx.clone();
        col = col.child(
            Element::row()
                .width_match()
                .padding(12)
                .corner(8.0)
                .bg_role(Role::Surface)
                .border_role(Role::Border, 1)
                .spacing(8)
                .child(Element::label(name).weight(1.0).fg_role(Role::Text))
                .child(Element::button("Play").on_click(move |_| {
                    crate::ui::pages::manage_instances::launch_instance(
                        &state2, &id, &refresh2, &tx2,
                    );
                })),
        );
    }
    col
}

pub(super) fn recent_list(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    rows: &[(String, String, String)],
) -> Element {
    let mut col = Element::col().width_match().spacing(8);
    if rows.is_empty() {
        col = col.child(
            Element::label("No recent launches yet.")
                .fg_role(Role::TextMuted)
                .font_size(13.0),
        );
        return col;
    }
    for (name, id, when) in rows {
        let name = name.clone();
        let id = id.clone();
        let when = when.clone();
        let state2 = state.clone();
        let refresh2 = refresh_cb.clone();
        let tx2 = tx.clone();
        col = col.child(
            Element::row()
                .width_match()
                .padding(12)
                .corner(8.0)
                .bg_role(Role::Surface)
                .border_role(Role::Border, 1)
                .spacing(8)
                .child(
                    Element::col()
                        .weight(1.0)
                        .spacing(2)
                        .child(Element::label(name).fg_role(Role::Text))
                        .child(
                            Element::label(when)
                                .font_size(11.0)
                                .fg_role(Role::TextMuted),
                        ),
                )
                .child(
                    Element::button("Play")
                        .neutral()
                        .outline()
                        .on_click(move |_| {
                            crate::ui::pages::manage_instances::launch_instance(
                                &state2, &id, &refresh2, &tx2,
                            );
                        }),
                ),
        );
    }
    col
}
