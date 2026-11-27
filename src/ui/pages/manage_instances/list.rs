use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn instance_list(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    key: &super::key::InstancesKey,
    wizard_open: Signal<bool>,
    confirm: super::confirm::RemoveConfirm,
) -> Element {
    if key.instances.is_empty() {
        let import_state_empty = state.clone();
        let import_refresh_empty = refresh_cb.clone();
        let import_tx_empty = tx.clone();
        let open = wizard_open;
        return Element::col()
            .width_match()
            .corner(10.0)
            .bg_role(Role::Surface)
            .border_role(Role::Border, 1)
            .padding(20)
            .spacing(8)
            .child(
                Element::label("No instances found.")
                    .font_size(18.0)
                    .font_weight(600)
                    .fg_role(Role::Text),
            )
            .child(
                Element::label(
                    "Create your first instance. Select a Minecraft version and optional loader.",
                )
                .fg_role(Role::TextMuted),
            )
            .child(Element::leaf().height(4))
            .child(
                Element::row()
                    .spacing(8)
                    .child(
                        Element::button("Create Instance")
                            .neutral()
                            .outline()
                            .on_click(move |_| open.set(true)),
                    )
                    .child(
                        Element::button("Import .mrpack")
                            .neutral()
                            .outline()
                            .on_click(move |ctx| {
                                super::import_support::open_mrpack_picker(
                                    ctx,
                                    &import_state_empty,
                                    &import_refresh_empty,
                                    &import_tx_empty,
                                );
                            }),
                    ),
            );
    }
    let mut list = Element::col().width_match().spacing(8);
    for inst in &key.instances {
        list = list.child(super::row::instance_row(
            state, refresh_cb, tx, key, inst, confirm,
        ));
    }
    list
}
