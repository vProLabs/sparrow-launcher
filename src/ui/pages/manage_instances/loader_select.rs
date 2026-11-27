use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn loader_block(
    state: SharedState,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    mc_idx: Signal<usize>,
    loader_idx: Signal<usize>,
    loader_ver_idx: Signal<usize>,
    show_snapshots: Signal<bool>,
) -> Element {
    // The loader section depends on the selected Minecraft version and loader,
    // so it rebuilds as soon as either dropdown changes. A background fetch
    // landing also rebuilds through the outer page key.
    let state_loader = state.clone();
    let tx_loader = tx.clone();
    Element::switcher(mc_idx, move |mc_val| {
        let state_inner = state_loader.clone();
        let tx_inner = tx_loader.clone();
        Element::switcher(loader_idx, move |l_val| {
            let loader_sel = *["Vanilla", "Forge", "NeoForge", "Fabric"]
                .get(l_val)
                .unwrap_or(&"Vanilla");
            let loader_kind = crate::domain::game::LoaderKind::parse(loader_sel);
            let filtered = super::fetch::filtered_mc_versions(&state_inner, show_snapshots.get());
            let mc_id = filtered
                .get(mc_val)
                .map(|(id, _, _)| id.clone())
                .unwrap_or_default();
            let lkey = super::fetch::loader_key(&mc_id, loader_kind.as_str());
            let loader_options: Vec<String> =
                if loader_kind == crate::domain::game::LoaderKind::Vanilla {
                    vec!["(no loader)".to_string()]
                } else {
                    let st = state_inner.borrow();
                    let cached: Vec<String> = st
                        .loader_versions
                        .get(&lkey)
                        .map(|v| {
                            v.iter()
                                .map(|(ver, ch)| {
                                    if ch.is_empty() {
                                        ver.clone()
                                    } else {
                                        format!("{ver} ({ch})")
                                    }
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    drop(st);
                    if cached.is_empty() {
                        vec!["Loading...".to_string()]
                    } else {
                        cached
                    }
                };
            if loader_kind != crate::domain::game::LoaderKind::Vanilla
                && !mc_id.is_empty()
                && !loader_options.is_empty()
                && loader_options != vec!["Loading...".to_string()]
                && loader_ver_idx.get() >= loader_options.len()
            {
                loader_ver_idx.set(0);
            }
            // Automatic loader fetch on selection change. Guarded by the
            // loading set so concurrent builds spawn only one worker.
            let should_auto_fetch =
                loader_kind != crate::domain::game::LoaderKind::Vanilla && !mc_id.is_empty() && {
                    let st = state_inner.borrow();
                    !st.loader_versions.contains_key(&lkey)
                        && !st.loader_versions_loading.contains(&lkey)
                };
            if should_auto_fetch {
                let mut st2 = state_inner.borrow_mut();
                if !st2.loader_versions_loading.contains(&lkey)
                    && !st2.loader_versions.contains_key(&lkey)
                {
                    st2.loader_versions_loading.insert(lkey.clone());
                    drop(st2);
                    super::fetch::fetch_loader_versions_async(
                        (*tx_inner).clone(),
                        mc_id.clone(),
                        loader_kind,
                    );
                }
            }
            let refresh_disabled =
                loader_kind == crate::domain::game::LoaderKind::Vanilla || mc_id.is_empty();
            let state_reload = state_inner.clone();
            let tx_reload = tx_inner.clone();
            Element::col()
                .width_match()
                .spacing(0)
                .child(
                    Element::row()
                        .width_match()
                        .spacing(8)
                        .child(
                            Element::label("Loader version (newest first)")
                                .font_size(12.0)
                                .fg_role(Role::TextMuted),
                        )
                        .child(Element::flex_spacer())
                        .child(
                            Element::icon_button("\u{21bb}")
                                .size(28, 28)
                                .tooltip("Refresh loader versions")
                                .disabled(refresh_disabled)
                                .on_click(move |_| {
                                    if refresh_disabled {
                                        return;
                                    }
                                    let mut st = state_reload.borrow_mut();
                                    st.loader_versions.remove(&lkey);
                                    st.loader_versions_loading.insert(lkey.clone());
                                    drop(st);
                                    super::fetch::fetch_loader_versions_async(
                                        (*tx_reload).clone(),
                                        mc_id.clone(),
                                        loader_kind,
                                    );
                                }),
                        ),
                )
                .child(Element::dropdown(loader_options, loader_ver_idx).width_match())
        })
    })
}
