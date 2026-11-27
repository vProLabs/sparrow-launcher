use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

/// Pending remove confirmation. One set of signals serves every instance
/// row, the trash icon fills it in and the dialog below reads it back.
#[derive(Clone, Copy)]
pub(super) struct RemoveConfirm {
    open: Signal<bool>,
    id: Signal<String>,
    name: Signal<String>,
}

impl RemoveConfirm {
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            id: signal(String::new()),
            name: signal(String::new()),
        }
    }

    pub(super) fn ask(&self, id: &str, name: &str) {
        self.id.set(id.to_string());
        self.name.set(name.to_string());
        self.open.set(true);
    }
}

pub(super) fn build_remove_confirm(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    confirm: RemoveConfirm,
) -> Element {
    let close = confirm.open;
    let do_remove = confirm.open;
    let remove_id = confirm.id;
    let state_for_remove = state;
    let refresh_for_remove = refresh_cb;

    let message = Element::switcher(confirm.name, |name| {
        Element::label(format!(
            "Remove \"{name}\" from the launcher? Its folder and files stay on disk."
        ))
        .font_size(13.0)
        .fg_role(Role::TextMuted)
    });

    let footer = Element::row()
        .width_match()
        .spacing(8)
        .child(
            Element::button("Cancel")
                .neutral()
                .outline()
                .on_click(move |_| close.set(false)),
        )
        .child(Element::flex_spacer())
        .child(Element::button("Remove").danger().on_click(move |_| {
            super::ops::remove_instance(&state_for_remove, &remove_id.get(), &refresh_for_remove);
            do_remove.set(false);
        }));

    let panel = Element::col()
        .width(420)
        .bg_role(Role::Surface)
        .corner(12.0)
        .padding(20)
        .spacing(12)
        .child(
            Element::label("Remove Instance")
                .font_size(18.0)
                .font_weight(600)
                .fg_role(Role::Text),
        )
        .child(message)
        .child(footer);

    Element::dialog(confirm.open, panel)
}
