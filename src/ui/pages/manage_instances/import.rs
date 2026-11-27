use crate::domain::game::InstallState;
use crate::domain::id::{new_id, now_ms};
use crate::ui::shell::SharedState;
use std::path::Path;
use std::rc::Rc;

/// Single import funnel for `.mrpack` files (research section 3). Parsing,
/// validation, and row creation run on the UI thread so errors show
/// immediately; the long runtime install plus the backend pack file step
/// run on a worker thread that reports through `InstallProgress`.
/// Fresh install only for v1: matching an already tracked pack to offer
/// update in place is a later task, so every import creates an instance.
/// The backend persists pack meta next to the game dir for future updates.
pub(super) fn import_mrpack(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    path: std::path::PathBuf,
) {
    use crate::services::modpack::mrpack as packs;

    let is_pack = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mrpack"));
    if !is_pack {
        state.borrow_mut().notify("Pick an .mrpack file to import.");
        refresh_cb();
        return;
    }
    let (index, prefix) = match packs::read_index_from_zip(&path) {
        Ok(v) => v,
        Err(e) => {
            state
                .borrow_mut()
                .notify(format!("Could not read the modpack: {e}"));
            refresh_cb();
            return;
        }
    };
    let runtime = match packs::resolve_runtime(&index.dependencies) {
        Ok(r) => r,
        Err(e) => {
            state
                .borrow_mut()
                .notify(format!("Could not resolve the pack runtime: {e}"));
            refresh_cb();
            return;
        }
    };
    let (pack_files, mut warnings) = packs::classify_files(&index.files);
    warnings.server_overrides_present = packs::has_server_overrides(&path, &prefix);
    warnings.quilt_present = runtime.quilt_present;
    for f in &pack_files {
        if let Err(e) = packs::validate_pack_path(&f.path) {
            state
                .borrow_mut()
                .notify(format!("Unsafe path in pack: {e}. Import stopped."));
            refresh_cb();
            return;
        }
        if f.downloads.is_empty() {
            state.borrow_mut().notify(format!(
                "Pack file {} has no download URL. Import stopped.",
                f.path
            ));
            refresh_cb();
            return;
        }
    }

    let pack_name = index.name.trim().to_string();
    let base = packs::instance_name_for_index(&index.name, &path);
    let mc_version = runtime.mc_version.clone();
    let loader = runtime.loader;
    let loader_version = runtime.loader_version.clone();

    let mut st = state.borrow_mut();
    let existing: Vec<String> = st.instances.iter().map(|i| i.name.clone()).collect();
    let inst_name = packs::dedup_instance_name(&base, &existing);
    let (mc_type, version_url) = st
        .available_versions
        .iter()
        .find(|(id, _, _)| id == &mc_version)
        .map(|(_, t, u)| (t.clone(), u.clone()))
        .unwrap_or_else(|| ("release".to_string(), String::new()));
    let version_url = if version_url.is_empty() {
        None
    } else {
        Some(version_url)
    };

    let install_id = if let Some(existing) = st.installs.iter().find(|g| {
        g.version_id == mc_version && g.loader == loader && g.loader_version == loader_version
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
            loader,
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
    if let Err(e) = std::fs::create_dir_all(&game_dir) {
        st.notify(format!("Failed to create instance dir: {e}"));
        drop(st);
        refresh_cb();
        return;
    }
    let java_path = st.config.java_path.clone();
    st.instances.push(crate::domain::instance::Instance {
        id: crate::domain::InstanceId(inst_id.clone()),
        name: inst_name.clone(),
        game_install_id: crate::domain::GameInstallationId(install_id.clone()),
        game_dir: game_dir.clone(),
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

    let notes = super::import_support::pack_notes(&warnings);
    let sender = (**tx).clone();
    std::thread::spawn(move || {
        let _ = sender.send(crate::app::events::AppEvent::InstallProgress {
            install_id: install_id.clone(),
            stage: "Installing pack runtime...".into(),
            progress: 0.0,
        });
        let install_id_for_loader = install_id.clone();
        let sender_for_loader = sender.clone();
        let mut forward_loader = move |stage: &str, progress: f32| {
            let _ = sender_for_loader.send(crate::app::events::AppEvent::InstallProgress {
                install_id: install_id_for_loader.clone(),
                stage: stage.to_string(),
                progress: progress * 0.7,
            });
        };
        let loader_result = crate::services::minecraft::installation::install_version_with_loader(
            Path::new(&install_dir),
            &libraries_dir,
            &assets_dir,
            &shared_versions_dir,
            &mc_version,
            version_url.as_deref(),
            loader,
            loader_version.as_deref(),
            &mut forward_loader,
        );
        match loader_result {
            Err(e) => {
                let _ = sender.send(crate::app::events::AppEvent::InstallFinished {
                    install_id,
                    success: false,
                    message: format!("pack runtime failed: {e}"),
                });
            }
            Ok(_) => {
                let _ = sender.send(crate::app::events::AppEvent::InstallProgress {
                    install_id: install_id.clone(),
                    stage: "Fetching pack files...".into(),
                    progress: 0.75,
                });
                let install_id_for_pack = install_id.clone();
                let sender_for_pack = sender.clone();
                let mut forward_pack = move |stage: &str, progress: f32| {
                    let _ = sender_for_pack.send(crate::app::events::AppEvent::InstallProgress {
                        install_id: install_id_for_pack.clone(),
                        stage: stage.to_string(),
                        progress: 0.75 + progress.clamp(0.0, 1.0) * 0.25,
                    });
                };
                let pack_result = packs::install_mrpack_files(
                    &path,
                    &prefix,
                    &pack_files,
                    Path::new(&game_dir),
                    &mut forward_pack,
                );
                let message = match pack_result {
                    Ok(count) => format!(
                        "Imported {pack_name} as {inst_name}: {count} pack files installed."
                    ),
                    Err(e) => format!(
                        "Imported {pack_name} as {inst_name}: runtime ready, but pack files failed: {e}"
                    ),
                };
                let _ = sender.send(crate::app::events::AppEvent::InstallFinished {
                    install_id,
                    success: true,
                    message,
                });
                if !notes.is_empty() {
                    let _ = sender.send(crate::app::events::AppEvent::Toast {
                        message: format!("Pack notes: {notes}"),
                    });
                }
            }
        }
    });
}
