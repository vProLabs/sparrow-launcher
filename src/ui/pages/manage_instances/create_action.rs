use crate::domain::game::InstallState;
use crate::domain::id::{new_id, now_ms};
use crate::ui::shell::SharedState;
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub(super) fn create_instance_from_wizard(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    name: String,
    mc_idx: usize,
    loader_idx: usize,
    loader_ver_idx: usize,
    show_snapshots: bool,
) {
    let mut st = state.borrow_mut();
    // The dropdown shows a filtered view (snapshots hidden unless toggled),
    // so map the visible index back to the catalog entry by id.
    let filtered: Vec<(String, String, String)> = st
        .available_versions
        .iter()
        .filter(|(_, vtype, _)| show_snapshots || vtype == "release")
        .cloned()
        .collect();
    let selected_id = filtered.get(mc_idx).map(|(id, _, _)| id.clone());
    let mc = selected_id.as_deref().and_then(|id| {
        st.available_versions
            .iter()
            .find(|(vid, _, _)| vid == id)
            .cloned()
    });
    let Some((mc_version, mc_type, mc_url)) = mc else {
        if st.available_versions.is_empty() {
            st.notify("Versions are still loading. Wait a moment and try again.");
        } else {
            st.notify("Pick a Minecraft version first.");
        }
        drop(st);
        refresh_cb();
        return;
    };
    let loader_kind = match loader_idx {
        1 => crate::domain::game::LoaderKind::Forge,
        2 => crate::domain::game::LoaderKind::NeoForge,
        3 => crate::domain::game::LoaderKind::Fabric,
        _ => crate::domain::game::LoaderKind::Vanilla,
    };
    let loader_version = if loader_kind == crate::domain::game::LoaderKind::Vanilla {
        None
    } else {
        let key = super::fetch::loader_key(&mc_version, loader_kind.as_str());
        st.loader_versions
            .get(&key)
            .and_then(|v| v.get(loader_ver_idx).map(|(ver, _)| ver.clone()))
    };
    if loader_kind != crate::domain::game::LoaderKind::Vanilla && loader_version.is_none() {
        st.notify("Loader versions are still loading. Wait a moment and try again.");
        drop(st);
        refresh_cb();
        return;
    }

    let inst_name = {
        let n = name.trim();
        if n.is_empty() {
            format!("{} {}", loader_kind.label(), mc_version)
        } else {
            n.to_string()
        }
    };

    // Find or create install for this exact mc+loader+loader_version
    let install_id = if let Some(existing) = st.installs.iter().find(|g| {
        g.version_id == mc_version && g.loader == loader_kind && g.loader_version == loader_version
    }) {
        existing.id.0.clone()
    } else {
        let gid = new_id("game");
        let install_dir = st.paths.games_dir.join(&gid).to_string_lossy().to_string();
        if let Err(e) = std::fs::create_dir_all(&install_dir) {
            st.notify(format!("Failed to create install dir: {e}"));
            drop(st);
            refresh_cb();
            return;
        }
        st.installs.push(crate::domain::game::GameInstallation {
            id: crate::domain::GameInstallationId(gid.clone()),
            version_id: mc_version.clone(),
            version_type: mc_type.clone(),
            install_dir,
            state: InstallState::NotInstalled,
            verified_at_ms: None,
            loader: loader_kind,
            loader_version: loader_version.clone(),
        });
        gid
    };

    let inst_id = new_id("inst");
    let game_dir = st
        .paths
        .instances_dir
        .join(&inst_id)
        .to_string_lossy()
        .to_string();
    let _ = std::fs::create_dir_all(&game_dir);
    let java_path = st.config.java_path.clone();
    st.instances.push(crate::domain::instance::Instance {
        id: crate::domain::InstanceId(inst_id.clone()),
        name: inst_name.clone(),
        game_install_id: crate::domain::GameInstallationId(install_id.clone()),
        game_dir,
        java_path,
        jvm_args: Vec::new(),
        last_launched_at_ms: None,
        created_at_ms: now_ms(),
        state: crate::domain::instance::InstanceState::Ready,
    });
    if let Err(e) = st.save() {
        st.notify(format!("Failed to save instance: {e}"));
        drop(st);
        refresh_cb();
        return;
    }
    let should_install = st
        .installs
        .iter()
        .find(|g| g.id.0 == install_id)
        .map(|g| g.state != InstallState::Installed)
        .unwrap_or(true);
    let install_dir = st
        .installs
        .iter()
        .find(|g| g.id.0 == install_id)
        .map(|g| g.install_dir.clone())
        .unwrap_or_default();
    let libraries_dir = st.paths.shared_libraries_dir.clone();
    let assets_dir = st.paths.shared_assets_dir.clone();
    let shared_versions_dir = st.paths.shared_versions_dir.clone();
    drop(st);
    refresh_cb();

    if should_install {
        start_install(
            (**tx).clone(),
            install_id,
            mc_version,
            install_dir,
            libraries_dir,
            assets_dir,
            shared_versions_dir,
            Some(mc_url),
            loader_kind,
            loader_version,
        );
    } else {
        let _ = tx.send(crate::app::events::AppEvent::Toast {
            message: format!("Created {inst_name}. Install already ready."),
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn start_install(
    tx: windui::prelude::Sender<crate::app::events::AppEvent>,
    install_id: String,
    version_id: String,
    install_dir: String,
    libraries_dir: std::path::PathBuf,
    assets_dir: std::path::PathBuf,
    shared_versions_dir: std::path::PathBuf,
    url: Option<String>,
    loader: crate::domain::game::LoaderKind,
    loader_version: Option<String>,
) {
    std::thread::spawn(move || {
        let _ = tx.send(crate::app::events::AppEvent::InstallProgress {
            install_id: install_id.clone(),
            stage: "Preparing install...".into(),
            progress: 0.0,
        });
        let result = crate::services::minecraft::installation::install_version_with_loader(
            std::path::Path::new(&install_dir),
            &libraries_dir,
            &assets_dir,
            &shared_versions_dir,
            &version_id,
            url.as_deref(),
            loader,
            loader_version.as_deref(),
            &mut |stage, progress| {
                let _ = tx.send(crate::app::events::AppEvent::InstallProgress {
                    install_id: install_id.clone(),
                    stage: stage.to_string(),
                    progress,
                });
            },
        );
        match result {
            Ok(summary) => {
                let msg = format!(
                    "Installed {} ({} files downloaded, {} reused, {} assets)",
                    version_id, summary.files_downloaded, summary.files_skipped, summary.assets
                );
                let _ = tx.send(crate::app::events::AppEvent::InstallFinished {
                    install_id,
                    success: true,
                    message: msg,
                });
            }
            Err(e) => {
                let _ = tx.send(crate::app::events::AppEvent::InstallFinished {
                    install_id,
                    success: false,
                    message: e.to_string(),
                });
            }
        }
    });
}
