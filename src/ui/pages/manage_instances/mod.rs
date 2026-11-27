pub mod confirm;
pub mod create_action;
pub mod create_dialog;
pub mod fetch;
pub mod icons;
pub mod import;
pub mod import_support;
pub mod key;
pub mod launch;
pub mod list;
pub mod loader_select;
pub mod ops;
pub mod repair;
pub mod row;

pub use self::launch::launch_instance;

use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub fn page(
    state: SharedState,
    refresh: Signal<u64>,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    _nav: Rc<dyn Fn(usize)>,
) -> Element {
    let wizard_open = signal(false);
    let wizard_name = signal(String::new());
    let wizard_mc_idx = signal(0usize);
    let wizard_loader_idx = signal(0usize);
    let wizard_loader_ver_idx = signal(0usize);
    let wizard_snapshots = signal(false);

    let state_for_key = state.clone();
    let confirm = confirm::RemoveConfirm::new();
    let key = refresh.map(move |_| key::capture(&state_for_key));
    Element::switcher(key, move |key| {
        build(
            state.clone(),
            refresh_cb.clone(),
            tx.clone(),
            key,
            confirm,
            wizard_open,
            wizard_name,
            wizard_mc_idx,
            wizard_loader_idx,
            wizard_loader_ver_idx,
            wizard_snapshots,
        )
    })
}

#[allow(clippy::too_many_arguments)]
fn build(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    key: key::InstancesKey,
    confirm: confirm::RemoveConfirm,
    wizard_open: Signal<bool>,
    wizard_name: Signal<String>,
    wizard_mc_idx: Signal<usize>,
    wizard_loader_idx: Signal<usize>,
    wizard_loader_ver_idx: Signal<usize>,
    wizard_snapshots: Signal<bool>,
) -> Element {
    let import_state_hdr = state.clone();
    let import_refresh_hdr = refresh_cb.clone();
    let import_tx_hdr = tx.clone();

    let list = list::instance_list(&state, &refresh_cb, &tx, &key, wizard_open, confirm);

    let create_open = wizard_open;
    let main = Element::col()
        .fill()
        .padding(24)
        .spacing(16)
        .child(
            Element::row()
                .width_match()
                .child(
                    Element::label("INSTANCES")
                        .font_size(10.0)
                        .fg_role(Role::TextDisabled),
                )
                .child(Element::flex_spacer())
                .child(
                    Element::button("Import .mrpack")
                        .neutral()
                        .outline()
                        .on_click(move |ctx| {
                            import_support::open_mrpack_picker(
                                ctx,
                                &import_state_hdr,
                                &import_refresh_hdr,
                                &import_tx_hdr,
                            );
                        }),
                )
                .child(
                    Element::button("Create Instance")
                        .neutral()
                        .outline()
                        .on_click(move |_| create_open.set(true)),
                ),
        )
        .child(Element::scroll().weight(1.0).width_match().child(list));

    let remove_dialog = confirm::build_remove_confirm(state.clone(), refresh_cb.clone(), confirm);

    let dialog = create_dialog::build_create_dialog(
        state,
        refresh_cb,
        tx,
        wizard_open,
        wizard_name,
        wizard_mc_idx,
        wizard_loader_idx,
        wizard_loader_ver_idx,
        wizard_snapshots,
    );

    Element::stack()
        .fill()
        .child(main)
        .child(dialog)
        .child(remove_dialog)
}
