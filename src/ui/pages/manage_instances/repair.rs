use crate::domain::game::InstallState;
use crate::ui::shell::SharedState;
use std::rc::Rc;

/// Mark the install Corrupt and queue the idempotent repair pass. The
/// installer reuses verified files, so this is safe to trigger from Play and
/// from the Repair button without deleting user data.
#[allow(clippy::too_many_arguments)]
pub(super) fn auto_repair_install(
    state: &SharedState,
    install: &crate::domain::game::GameInstallation,
    assets_dir: &std::path::Path,
    libraries_dir: &std::path::Path,
    shared_versions_dir: &std::path::Path,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    refresh_cb: &Rc<dyn Fn()>,
    reason: &str,
) {
    let install_id = install.id.0.clone();
    let version_id = install.version_id.clone();
    let install_dir = install.install_dir.clone();
    let loader = install.loader;
    let loader_version = install.loader_version.clone();
    let libraries_dir = libraries_dir.to_path_buf();
    let assets_dir = assets_dir.to_path_buf();
    let shared_versions_dir = shared_versions_dir.to_path_buf();
    let url = {
        let s = state.borrow();
        s.available_versions
            .iter()
            .find(|(id, _, _)| id == &version_id)
            .map(|(_, _, url)| url.clone())
    };
    {
        let mut s = state.borrow_mut();
        if let Some(current) = s.installs.iter_mut().find(|g| g.id.0 == install_id) {
            // Do not interrupt a live worker; Play already guards this, the
            // Repair button disables itself while Installing.
            if current.state == InstallState::Installing {
                return;
            }
            current.state = InstallState::Corrupt;
            current.verified_at_ms = None;
        }
        s.install_errors.remove(&install_id);
        s.notify(format!("{reason} Repairing {version_id}..."));
        let _ = s.save();
    }
    refresh_cb();
    super::create_action::start_install(
        (**tx).clone(),
        install_id,
        version_id,
        install_dir,
        libraries_dir,
        assets_dir,
        shared_versions_dir,
        url,
        loader,
        loader_version,
    );
}

/// Repair button entry point: look up the install by id and run the same
/// auto-repair path Play uses, so a Corrupt row is one click from fixed.
pub(super) fn repair_install_by_id(
    state: &SharedState,
    install_id: &str,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
) {
    let (install, assets_dir, libraries_dir, shared_versions_dir) = {
        let s = state.borrow();
        let Some(install) = s.installs.iter().find(|g| g.id.0 == install_id).cloned() else {
            return;
        };
        if install.state == InstallState::Installing {
            return;
        }
        (
            install,
            s.paths.shared_assets_dir.clone(),
            s.paths.shared_libraries_dir.clone(),
            s.paths.shared_versions_dir.clone(),
        )
    };
    auto_repair_install(
        state,
        &install,
        &assets_dir,
        &libraries_dir,
        &shared_versions_dir,
        tx,
        refresh_cb,
        &format!(
            "Manual repair requested for Minecraft {}.",
            install.version_id
        ),
    );
}
