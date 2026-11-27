use super::SharedState;
use crate::app::events::AppEvent;

pub(super) fn handle_install(state: &SharedState, event: AppEvent) {
    match event {
        AppEvent::InstallProgress {
            install_id,
            stage,
            progress,
        } => {
            let mut st = state.borrow_mut();
            st.set_install_progress(&install_id, stage, progress);
            if let Some(inst) = st.installs.iter_mut().find(|i| i.id.0 == install_id) {
                if inst.state != crate::domain::game::InstallState::Installing {
                    inst.state = crate::domain::game::InstallState::Installing;
                }
            }
        }
        AppEvent::InstallFinished {
            install_id,
            success,
            message,
        } => {
            let mut st = state.borrow_mut();
            st.clear_install_progress(&install_id);
            st.install_errors.remove(&install_id);
            let mut version = install_id.clone();
            if let Some(inst) = st.installs.iter_mut().find(|i| i.id.0 == install_id) {
                version = inst.version_id.clone();
                if success {
                    inst.state = crate::domain::game::InstallState::Installed;
                    inst.verified_at_ms = Some(crate::domain::id::now_ms());
                } else {
                    inst.state = crate::domain::game::InstallState::Corrupt;
                    st.install_errors
                        .insert(install_id.clone(), message.clone());
                }
            }
            let saved = st.save();
            st.notify(match (success, saved) {
                (true, Ok(())) => format!("Installed Minecraft {version}. {message}"),
                (true, Err(e)) => {
                    format!("Installed Minecraft {version}, but saving state failed: {e}")
                }
                (false, _) => format!("Install failed for Minecraft {version}: {message}"),
            });
        }
        _ => {}
    }
}
