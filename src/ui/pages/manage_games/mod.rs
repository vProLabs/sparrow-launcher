pub mod installs;
pub mod versions;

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
    let _tx = tx.clone();
    Element::switcher(refresh, move |_| {
        build(state.clone(), refresh_cb.clone(), _tx.clone())
    })
}

fn build(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
) -> Element {
    let s = state.borrow();
    let installs = s.installs.clone();
    let versions = s.available_versions.clone();
    let progress = s.install_progress.clone();
    let errors = s.install_errors.clone();
    drop(s);

    let version_list = versions::version_list(&versions, &state, &refresh_cb);
    let install_list = installs::install_list(
        state.clone(),
        refresh_cb.clone(),
        tx.clone(),
        installs,
        progress,
        errors,
    );

    Element::col()
        .fill()
        .padding(24)
        .spacing(16)
        .child(
            Element::row()
                .width_match()
                .child(
                    Element::col()
                        .spacing(2)
                        .child(
                            Element::label("GAME INSTALLS")
                                .font_size(20.0)
                                .font_weight(600)
                                .fg_role(Role::Text),
                        )
                        .child(
                            Element::label("Minecraft versions, loaders, and shared files")
                                .font_size(12.0)
                                .fg_role(Role::TextMuted),
                        ),
                )
                .child(Element::flex_spacer())
                .child(
                    Element::button("Fetch Versions")
                        .neutral()
                        .outline()
                        .on_click({
                            let tx = tx.clone();
                            move |_| {
                                versions::fetch_versions(tx.clone());
                            }
                        }),
                ),
        )
        .child(
            Element::label("INSTALLATIONS")
                .font_size(10.0)
                .fg_role(Role::TextDisabled),
        )
        .child(install_list)
        .child(
            Element::label("AVAILABLE VERSIONS")
                .font_size(10.0)
                .fg_role(Role::TextDisabled),
        )
        .child(
            Element::scroll()
                .weight(1.0)
                .width_match()
                .child(version_list),
        )
}
