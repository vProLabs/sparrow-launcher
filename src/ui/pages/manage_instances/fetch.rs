use crate::ui::shell::SharedState;

pub(super) fn loader_key(mc: &str, loader: &str) -> String {
    format!("{mc}|{loader}")
}

pub(super) fn fetch_loader_versions_async(
    tx: windui::prelude::Sender<crate::app::events::AppEvent>,
    mc_version: String,
    loader: crate::domain::game::LoaderKind,
) {
    if loader == crate::domain::game::LoaderKind::Vanilla {
        return;
    }
    std::thread::spawn(move || {
        let loader_name = loader.as_str().to_string();
        match crate::services::minecraft::loaders::fetch_loader_versions(&mc_version, loader) {
            Ok(opts) => {
                let versions = opts
                    .into_iter()
                    .map(|o| (o.version, o.channel))
                    .collect::<Vec<_>>();
                let _ = tx.send(crate::app::events::AppEvent::LoaderVersionsLoaded {
                    loader: loader_name,
                    mc_version,
                    versions,
                });
            }
            Err(e) => {
                let _ = tx.send(crate::app::events::AppEvent::LoaderVersionsLoadFailed {
                    loader: loader_name,
                    mc_version,
                    error: e.to_string(),
                });
            }
        }
    });
}

pub(super) fn fetch_mc_versions_async(tx: windui::prelude::Sender<crate::app::events::AppEvent>) {
    std::thread::spawn(
        move || match crate::services::minecraft::versions::fetch_manifest() {
            Ok(m) => {
                let versions: Vec<(String, String, String)> =
                    crate::services::minecraft::versions::recent_versions(&m, 60)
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

/// Versions visible in the wizard. Snapshots stay hidden unless the toggle
/// is on, so the default list is releases only.
pub(super) fn filtered_mc_versions(
    state: &SharedState,
    show_snapshots: bool,
) -> Vec<(String, String, String)> {
    state
        .borrow()
        .available_versions
        .iter()
        .filter(|(_, vtype, _)| show_snapshots || vtype == "release")
        .cloned()
        .collect()
}
