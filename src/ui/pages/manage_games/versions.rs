use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn version_list(
    versions: &[(String, String, String)],
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
) -> Element {
    let mut version_list = Element::col().width_match().spacing(6);
    if versions.is_empty() {
        version_list = version_list.child(
            Element::label(
                "No versions loaded. Click 'Fetch Versions' to load Minecraft releases.",
            )
            .fg_role(Role::TextMuted),
        );
    } else {
        for (id, vtype, _url) in versions.iter().take(20) {
            let vid = id.clone();
            let vtype2 = vtype.clone();
            let state2 = state.clone();
            let refresh2 = refresh_cb.clone();
            version_list = version_list.child(
                Element::row()
                    .width_match()
                    .padding(8)
                    .corner(6.0)
                    .bg_role(Role::Surface)
                    .border_role(Role::Border, 1)
                    .child(
                        Element::label(format!("{vid} ({vtype2})"))
                            .weight(1.0)
                            .fg_role(Role::Text),
                    )
                    .child(Element::button("Add Install").neutral().outline().on_click(
                        move |_| {
                            add_install(&state2, &vid, &vtype2, &refresh2);
                        },
                    )),
            );
        }
    }
    version_list
}

pub(super) fn fetch_versions(tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>) {
    let tx = (*tx).clone();
    std::thread::spawn(
        move || match crate::services::minecraft::versions::fetch_manifest() {
            Ok(m) => {
                let versions: Vec<(String, String, String)> =
                    crate::services::minecraft::versions::recent_releases(&m, 30)
                        .into_iter()
                        .map(|v| (v.id, v.version_type, v.url))
                        .collect();
                let _ = tx.send(crate::app::events::AppEvent::VersionsLoaded { versions });
            }
            Err(e) => {
                let _ = tx.send(crate::app::events::AppEvent::VersionsLoadFailed {
                    error: e.to_string(),
                });
            }
        },
    );
}

pub(super) fn add_install(
    state: &SharedState,
    version_id: &str,
    version_type: &str,
    refresh_cb: &Rc<dyn Fn()>,
) {
    use crate::domain::game::{GameInstallation, InstallState};
    use crate::domain::id::new_id;
    let mut s = state.borrow_mut();
    let id = new_id("game");
    let install_dir = s.paths.games_dir.join(&id).to_string_lossy().to_string();
    if let Err(e) = std::fs::create_dir_all(&install_dir) {
        s.notify(format!("Failed to create install dir: {e}"));
        drop(s);
        refresh_cb();
        return;
    }
    s.installs.push(GameInstallation {
        id: crate::domain::GameInstallationId(id),
        version_id: version_id.to_string(),
        version_type: version_type.to_string(),
        install_dir,
        state: InstallState::NotInstalled,
        verified_at_ms: None,
        loader: crate::domain::game::LoaderKind::Vanilla,
        loader_version: None,
    });
    if let Err(e) = s.save() {
        s.notify(format!("Failed to save install: {e}"));
    } else {
        s.notify(format!("Registered {version_id} (not installed yet)."));
    }
    drop(s);
    refresh_cb();
}
