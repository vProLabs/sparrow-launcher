use crate::domain::game::InstallState;
use crate::ui::format::fmt_ms;
use crate::ui::shell::SharedState;
use std::collections::HashMap;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn install_list(
    state: SharedState,
    refresh_cb: Rc<dyn Fn()>,
    tx: Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    installs: Vec<crate::domain::game::GameInstallation>,
    progress: HashMap<String, crate::app::state::InstallProgressView>,
    errors: HashMap<String, String>,
) -> Element {
    let mut install_list = Element::col().width_match().spacing(6);
    if installs.is_empty() {
        install_list = install_list
            .child(Element::label("No game installations registered.").fg_role(Role::TextMuted));
    } else {
        for inst in &installs {
            let install_id = inst.id.0.clone();
            let mut active_progress = None;
            let mut installed = false;
            let status = match inst.state {
                InstallState::Installed => {
                    installed = true;
                    let verified = inst
                        .verified_at_ms
                        .map(fmt_ms)
                        .unwrap_or_else(|| "unknown time".into());
                    format!("Installed, verified {verified}")
                }
                InstallState::Installing => match progress.get(&install_id) {
                    Some(p) => {
                        active_progress = Some(p.clone());
                        format!(
                            "{} ({:.0}%)",
                            p.stage,
                            (p.progress * 100.0).clamp(0.0, 100.0)
                        )
                    }
                    None => "Install was interrupted. Press Install to resume.".into(),
                },
                InstallState::Corrupt => {
                    "Incomplete or corrupt install. Reinstall to repair.".into()
                }
                InstallState::NotInstalled => {
                    "Not installed yet. Press Install to download game files.".into()
                }
            };
            let is_installing = inst.state == InstallState::Installing && active_progress.is_some();
            let stage = active_progress
                .as_ref()
                .map(|p| p.stage.clone())
                .unwrap_or_else(|| status.clone());
            let progress_text = active_progress
                .as_ref()
                .map(|p| {
                    format!(
                        "{} ({:.0}%)",
                        p.stage,
                        (p.progress * 100.0).clamp(0.0, 100.0)
                    )
                })
                .unwrap_or_default();
            let error_text = errors.get(&install_id).cloned();

            let mut install_button = Element::button(if installed {
                "Reinstall"
            } else if is_installing {
                "Installing..."
            } else {
                "Install"
            })
            .neutral()
            .outline()
            .enabled(!is_installing);
            if is_installing {
                install_button =
                    install_button.tooltip("Game files are downloading. Wait for this to finish.");
            }
            let action = install_button.on_click({
                let state2 = state.clone();
                let refresh2 = refresh_cb.clone();
                let tx2 = tx.clone();
                let target = inst.clone();
                move |_| {
                    start_install(&state2, &target, &refresh2, &tx2);
                }
            });

            let mut label_col = Element::col()
                .weight(1.0)
                .spacing(2)
                .child(
                    Element::label({
                        let loader = if inst.loader == crate::domain::game::LoaderKind::Vanilla {
                            String::new()
                        } else if let Some(v) = &inst.loader_version {
                            format!(" · {} {}", inst.loader.label(), v)
                        } else {
                            format!(" · {}", inst.loader.label())
                        };
                        format!(
                            "Minecraft {} [{}]{}",
                            inst.version_id, inst.version_type, loader
                        )
                    })
                    .font_weight(600)
                    .fg_role(Role::Text),
                )
                .child(
                    Element::label(stage)
                        .font_size(12.0)
                        .fg_role(Role::TextMuted),
                );
            if !progress_text.is_empty() {
                label_col = label_col.child(
                    Element::label(progress_text)
                        .font_size(12.0)
                        .fg_role(Role::TextMuted),
                );
            }
            if let Some(error) = error_text {
                label_col = label_col.child(
                    Element::label(format!("Last error: {error}"))
                        .font_size(12.0)
                        .fg_role(Role::TextMuted),
                );
            }

            install_list = install_list.child(
                Element::row()
                    .width_match()
                    .padding(8)
                    .corner(6.0)
                    .bg_role(Role::Surface)
                    .border_role(Role::Border, 1)
                    .child(label_col)
                    .child(action),
            );
        }
    }
    install_list
}

/// Start a full install on a worker thread. The registered version URL is used
/// when versions were already fetched; otherwise the worker resolves it from the
/// manifest. Re-running is a repair pass: verified files are reused, never
/// deleted, and a failed download leaves the previous install intact.
pub(super) fn start_install(
    state: &SharedState,
    install: &crate::domain::game::GameInstallation,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
) {
    use std::path::Path;
    let install_id = install.id.0.clone();
    let version_id = install.version_id.clone();
    let install_dir = install.install_dir.clone();
    let loader = install.loader;
    let loader_version = install.loader_version.clone();
    let (url, libraries_dir, assets_dir, shared_versions_dir) = {
        let s = state.borrow();
        let Some(current) = s.installs.iter().find(|g| g.id.0 == install_id) else {
            return;
        };
        if current.state == InstallState::Installing && s.install_progress.contains_key(&install_id)
        {
            return;
        }
        let url = s
            .available_versions
            .iter()
            .find(|(id, _, _)| id == &version_id)
            .map(|(_, _, url)| url.clone());
        (
            url,
            s.paths.shared_libraries_dir.clone(),
            s.paths.shared_assets_dir.clone(),
            s.paths.shared_versions_dir.clone(),
        )
    };
    if install_dir.trim().is_empty() {
        state.borrow_mut().notify(format!(
            "Install directory is not configured for {version_id}."
        ));
        refresh_cb();
        return;
    }
    {
        let mut s = state.borrow_mut();
        if let Some(current) = s.installs.iter_mut().find(|g| g.id.0 == install_id) {
            current.state = InstallState::Installing;
            current.verified_at_ms = None;
        }
        s.install_errors.remove(&install_id);
        s.set_install_progress(&install_id, "Starting install".into(), 0.0);
        if let Err(e) = s.save() {
            s.notify(format!("Could not save install state: {e}"));
        }
    }
    refresh_cb();

    let sender = (**tx).clone();
    std::thread::spawn(move || {
        let report_tx = sender.clone();
        let report_id = install_id.clone();
        let mut report = move |stage: &str, progress: f32| {
            let _ = report_tx.send(crate::app::events::AppEvent::InstallProgress {
                install_id: report_id.clone(),
                stage: stage.to_string(),
                progress,
            });
        };
        let result = crate::services::minecraft::installation::install_version_with_loader(
            Path::new(&install_dir),
            &libraries_dir,
            &assets_dir,
            &shared_versions_dir,
            &version_id,
            url.as_deref(),
            loader,
            loader_version.as_deref(),
            &mut report,
        );
        let (success, message) = match result {
            Ok(summary) => (
                true,
                format!(
                    "{} file(s) downloaded, {} reused, {} asset(s), {} native jar(s).",
                    summary.files_downloaded,
                    summary.files_skipped,
                    summary.assets,
                    summary.natives
                ),
            ),
            Err(e) => (false, e.to_string()),
        };
        let _ = sender.send(crate::app::events::AppEvent::InstallFinished {
            install_id,
            success,
            message,
        });
    });
}
