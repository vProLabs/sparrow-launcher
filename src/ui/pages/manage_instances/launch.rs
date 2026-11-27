use crate::domain::game::InstallState;
use crate::ui::shell::SharedState;
use std::path::Path;
use std::rc::Rc;

pub fn launch_instance(
    state: &SharedState,
    instance_id: &str,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
) {
    let send_toast = |message: String| {
        let _ = tx.send(crate::app::events::AppEvent::Toast { message });
    };

    let (inst, install, account, java, client_id, libraries_dir, assets_dir, shared_versions_dir) = {
        let s = state.borrow();
        let Some(inst) = s.instances.iter().find(|i| i.id.0 == instance_id).cloned() else {
            drop(s);
            send_toast("Instance not found".into());
            return;
        };
        if s.is_launching(instance_id) {
            drop(s);
            send_toast(format!("{} is already starting or running.", inst.name));
            return;
        }
        let install = s
            .installs
            .iter()
            .find(|g| g.id == inst.game_install_id)
            .cloned();
        let account = s.active_account().cloned();
        let java = inst
            .java_path
            .clone()
            .or_else(|| s.config.java_path.clone());
        let client_id = s.config.ms_client_id.clone();
        let libraries_dir = s.paths.shared_libraries_dir.clone();
        let assets_dir = s.paths.shared_assets_dir.clone();
        let shared_versions_dir = s.paths.shared_versions_dir.clone();
        (
            inst,
            install,
            account,
            java,
            client_id,
            libraries_dir,
            assets_dir,
            shared_versions_dir,
        )
    };

    let Some(install) = install else {
        // Referential corruption: the install row is gone. Mark the instance
        // Broken so the next load keeps it consistent, then stop.
        {
            let mut s = state.borrow_mut();
            if let Some(inst_mut) = s.instances.iter_mut().find(|i| i.id.0 == instance_id) {
                inst_mut.state = crate::domain::instance::InstanceState::Broken;
            }
            s.notify(format!(
                "{} is assigned to a game install that no longer exists. It was marked broken. Create it again from Instances.",
                inst.name
            ));
            let _ = s.save();
        }
        refresh_cb();
        return;
    };
    // Self-heal the instance folder: deleting it by hand must not brick Play.
    if !Path::new(&inst.game_dir).is_dir() {
        if let Err(e) = std::fs::create_dir_all(&inst.game_dir) {
            send_toast(format!(
                "Instance folder is missing and could not be recreated: {e}"
            ));
            return;
        }
    }
    if install.state != InstallState::Installed {
        // Auto-fix: a Corrupt or half-installed row repairs itself on Play
        // instead of leaving a disabled button with no path forward.
        if install.state == InstallState::Installing {
            send_toast(format!(
                "Minecraft {} is still installing. Wait for it to finish.",
                install.version_id
            ));
            return;
        }
        super::repair::auto_repair_install(
            state,
            &install,
            &assets_dir,
            &libraries_dir,
            &shared_versions_dir,
            tx,
            refresh_cb,
            &format!(
                "Minecraft {} was {:?}; auto-repair started.",
                install.version_id, install.state
            ),
        );
        return;
    }
    let install_dir = Path::new(&install.install_dir);
    // Assets live in the shared cache, not inside the install dir, so check
    // the same shared path the launcher uses. Checking install_dir/assets here
    // falsely rejected every install created after the shared cache landed.
    let missing =
        crate::services::minecraft::installation::missing_install_files(install_dir, &assets_dir);
    if !missing.is_empty() {
        super::repair::auto_repair_install(
            state,
            &install,
            &assets_dir,
            &libraries_dir,
            &shared_versions_dir,
            tx,
            refresh_cb,
            &format!(
                "Minecraft {} is incomplete ({}). Auto-repair started.",
                install.version_id,
                missing.join(", ")
            ),
        );
        return;
    }
    if account.is_none() {
        send_toast(
            "No account selected. Sign in with Microsoft or create a local profile first.".into(),
        );
        return;
    }

    {
        let mut s = state.borrow_mut();
        s.mark_launching(instance_id);
        s.notify(format!("Launching {}...", inst.name));
    }
    let cfg = crate::services::authentication::MsAuthConfig::from_configured(client_id.as_deref());
    let sender = (**tx).clone();
    crate::services::minecraft::launching::spawn_launch(
        inst,
        install,
        account,
        java,
        cfg,
        libraries_dir,
        assets_dir,
        shared_versions_dir,
        sender,
    );
    refresh_cb();
}
