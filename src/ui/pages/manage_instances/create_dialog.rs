use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_create_dialog(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    open: Signal<bool>,
    name: Signal<String>,
    mc_idx: Signal<usize>,
    loader_idx: Signal<usize>,
    loader_ver_idx: Signal<usize>,
    show_snapshots: Signal<bool>,
) -> Element {
    // Versions load automatically. Visiting Instances with an empty catalog
    // triggers one manifest fetch, so Load Versions is a manual refresh only.
    {
        let need = {
            let st = state.borrow();
            st.available_versions.is_empty() && !st.versions_loading
        };
        if need {
            let mut st2 = state.borrow_mut();
            if st2.available_versions.is_empty() && !st2.versions_loading {
                st2.versions_loading = true;
                drop(st2);
                super::fetch::fetch_mc_versions_async((*tx).clone());
            }
        }
    }

    let open_close = open;
    let close2 = open;

    let state_refresh = state.clone();
    let tx_refresh = tx.clone();
    let versions_row = Element::row()
        .width_match()
        .spacing(8)
        .child(
            Element::label("Minecraft version")
                .font_size(12.0)
                .fg_role(Role::TextMuted),
        )
        .child(Element::flex_spacer())
        .child(Element::checkbox("Show Snapshots", show_snapshots))
        .child(
            Element::icon_button("\u{21bb}")
                .size(28, 28)
                .tooltip("Refresh versions")
                .on_click(move |_| {
                    let mut st = state_refresh.borrow_mut();
                    if st.versions_loading {
                        return;
                    }
                    st.versions_loading = true;
                    drop(st);
                    super::fetch::fetch_mc_versions_async((*tx_refresh).clone());
                }),
        );

    // The version list depends on the toggle, so it rebuilds on toggle
    // without waiting for the next background event.
    let state_versions = state.clone();
    let version_dropdown = Element::switcher(show_snapshots, move |snap| {
        let filtered = super::fetch::filtered_mc_versions(&state_versions, snap);
        let options: Vec<String> = if filtered.is_empty() {
            vec!["Loading...".to_string()]
        } else {
            filtered
                .iter()
                .map(|(id, vtype, _)| {
                    if vtype == "release" {
                        id.clone()
                    } else {
                        format!("{id} ({vtype})")
                    }
                })
                .collect()
        };
        if !filtered.is_empty() && mc_idx.get() >= filtered.len() {
            mc_idx.set(0);
        }
        Element::dropdown(options, mc_idx).width_match()
    });

    let loader_names = ["Vanilla", "Forge", "NeoForge", "Fabric"];
    let loader_block = super::loader_select::loader_block(
        state.clone(),
        tx.clone(),
        mc_idx,
        loader_idx,
        loader_ver_idx,
        show_snapshots,
    );

    let create_state = state.clone();
    let create_refresh = refresh_cb.clone();
    let create_tx = tx.clone();
    let create_open = open;
    let create_name = name;

    let form = Element::col()
        .width(560)
        .bg_role(Role::Surface)
        .corner(12.0)
        .padding(20)
        .spacing(12)
        .child(
            Element::label("Create Instance")
                .font_size(20.0)
                .font_weight(600)
                .fg_role(Role::Text),
        )
        .child(
            Element::label("Name")
                .font_size(12.0)
                .fg_role(Role::TextMuted),
        )
        .child(Element::text_input(name, "Instance name").width_match())
        .child(versions_row)
        .child(version_dropdown)
        .child(
            Element::label("Loader")
                .font_size(12.0)
                .fg_role(Role::TextMuted),
        )
        .child(
            Element::dropdown(
                loader_names
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>(),
                loader_idx,
            )
            .width_match(),
        )
        .child(loader_block)
        .child(
            Element::row()
                .width_match()
                .spacing(8)
                .child(
                    Element::button("Cancel")
                        .neutral()
                        .outline()
                        .on_click(move |_| close2.set(false)),
                )
                .child(Element::flex_spacer())
                .child(Element::button("Create + Install").on_click(move |_| {
                    super::create_action::create_instance_from_wizard(
                        &create_state,
                        &create_refresh,
                        &create_tx,
                        create_name.get(),
                        mc_idx.get(),
                        loader_idx.get(),
                        loader_ver_idx.get(),
                        show_snapshots.get(),
                    );
                    create_open.set(false);
                })),
        );

    Element::dialog(open_close, form)
}
