use super::SharedState;
use crate::app::events::AppEvent;

pub(super) fn handle_launch(state: &SharedState, event: AppEvent) {
    match event {
        AppEvent::LaunchStarted {
            instance_id,
            started_at_ms,
        } => {
            let mut st = state.borrow_mut();
            st.mark_launching(&instance_id);
            let mut name = instance_id.clone();
            if let Some(inst) = st.instances.iter_mut().find(|i| i.id.0 == instance_id) {
                inst.last_launched_at_ms = Some(started_at_ms);
                name = inst.name.clone();
            }
            // Persist the launch as soon as the process is about to start. The
            // game outlives this process, so waiting for exit would lose the
            // timestamp and history row if Sparrow exits or crashes meanwhile.
            st.start_launch_record(
                &crate::domain::InstanceId(instance_id.clone()),
                started_at_ms,
            );
            let saved = st.save();
            st.notify(match saved {
                Ok(()) => format!("Launching {name}..."),
                Err(e) => format!("Launching {name}, but saving launch state failed: {e}"),
            });
        }
        AppEvent::LaunchExited {
            instance_id,
            started_at_ms,
            exit_code,
            error,
        } => {
            let mut st = state.borrow_mut();
            st.clear_launching(&instance_id);
            let success = exit_code == Some(0) && error.is_none();
            let error_summary = if success {
                None
            } else {
                Some(error.unwrap_or_else(|| match exit_code {
                    Some(code) => format!("game exited with code {code}"),
                    None => "game exited without an exit code".into(),
                }))
            };
            // LaunchStarted already inserted an in-progress row. Finalize it in
            // place; a duplicate exit event is a no-op instead of a second row.
            st.finish_launch_record(
                &crate::domain::InstanceId(instance_id.clone()),
                started_at_ms,
                success,
                exit_code,
                error_summary,
            );
            let mut name = instance_id.clone();
            if let Some(inst) = st.instances.iter_mut().find(|i| i.id.0 == instance_id) {
                inst.last_launched_at_ms = Some(started_at_ms);
                name = inst.name.clone();
            }
            let saved = st.save();
            st.notify(match (success, saved) {
                (true, Ok(())) => format!("{name} exited normally."),
                (true, Err(e)) => format!("{name} exited normally, but saving history failed: {e}"),
                (false, Err(e)) => {
                    format!("{name} exited with an error, and saving history failed: {e}")
                }
                (false, Ok(())) => format!("{name} exited with an error. See the game log."),
            });
        }
        AppEvent::LaunchAborted { instance_id, error } => {
            let mut st = state.borrow_mut();
            st.clear_launching(&instance_id);
            // Second auto-fix layer: failures inside the launch worker (missing
            // library, client jar, natives) mark the install Corrupt so the
            // Instances row shows Repair instead of silently staying Installed.
            let lower = error.to_ascii_lowercase();
            let looks_like_corruption = [
                "missing",
                "incomplete",
                "reinstall",
                "corrupt",
                "client.jar",
                "natives",
                "asset",
                "library",
                "version.json",
            ]
            .iter()
            .any(|k| lower.contains(k));
            if looks_like_corruption {
                if let Some(inst) = st.instances.iter().find(|i| i.id.0 == instance_id).cloned() {
                    let target_id = inst.game_install_id.clone();
                    let mut marked: Option<(String, String)> = None;
                    if let Some(install) = st.installs.iter_mut().find(|g| g.id == target_id) {
                        if install.state == crate::domain::game::InstallState::Installed {
                            install.state = crate::domain::game::InstallState::Corrupt;
                            install.verified_at_ms = None;
                            marked = Some((install.id.0.clone(), error.clone()));
                        }
                    }
                    if let Some((id, err)) = marked {
                        st.install_errors
                            .insert(id, format!("{err} Auto-repair available: press Repair."));
                    }
                }
            }
            let saved = st.save();
            st.notify(match saved {
                Ok(()) => format!("Launch not started: {error}"),
                Err(e) => format!("Launch not started: {error} (saving repair state failed: {e})"),
            });
        }
        _ => {}
    }
}
