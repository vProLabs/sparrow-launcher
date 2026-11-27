use super::confirm::RemoveConfirm;
use super::key::{InstanceRow, InstancesKey};
use crate::ui::format::fmt_ms;
use crate::ui::shell::SharedState;
use std::rc::Rc;
use windui::prelude::*;

pub(super) fn instance_row(
    state: &SharedState,
    refresh_cb: &Rc<dyn Fn()>,
    tx: &Rc<windui::prelude::Sender<crate::app::events::AppEvent>>,
    key: &InstancesKey,
    inst: &InstanceRow,
    confirm: RemoveConfirm,
) -> Element {
    let install_label = key
        .installs
        .iter()
        .find(|g| g.id == inst.install_id)
        .map(|g| {
            let base = if g.version_type.is_empty() || g.version_type == "release" {
                g.version_id.clone()
            } else {
                format!("{} ({})", g.version_id, g.version_type)
            };
            if g.loader == "Vanilla" || g.loader.is_empty() {
                base
            } else if g.loader_version.is_empty() {
                format!("{base} · {}", g.loader)
            } else {
                format!("{base} · {} {}", g.loader, g.loader_version)
            }
        })
        .unwrap_or_else(|| "No install assigned".to_string());
    let install_state = key
        .installs
        .iter()
        .find(|g| g.id == inst.install_id)
        .map(|g| g.state.clone());
    let installed_ready = install_state.as_deref() == Some("Installed");
    let is_installing = install_state.as_deref() == Some("Installing");
    let is_corrupt = install_state.as_deref() == Some("Corrupt");
    let inst_id = inst.id.clone();
    let is_launching = key.launching.iter().any(|id| id == &inst.id);
    let play_tooltip = if is_launching {
        "Starting...".to_string()
    } else {
        "Play".to_string()
    };
    let repair_progress = key.progress_for(&inst.install_id);
    let repair_error = key.error_for(&inst.install_id);
    // Play stays disabled exactly as before; this only explains why.
    let play_reason = key.play_hint(
        &inst.install_id,
        install_state.as_deref(),
        installed_ready,
        is_launching,
    );

    let state_for_play = state.clone();
    let refresh_for_play = refresh_cb.clone();
    let tx_for_play = tx.clone();
    let play_id = inst_id.clone();

    let state_for_dup = state.clone();
    let refresh_for_dup = refresh_cb.clone();
    let dup_id = inst_id.clone();

    let state_for_folder = state.clone();
    let folder_id = inst_id.clone();

    let confirm_for_remove = confirm;
    let remove_id = inst_id.clone();
    let remove_name = inst.name.clone();

    let last_played = inst
        .last_launched_at_ms
        .map(fmt_ms)
        .unwrap_or_else(|| "Never".to_string());

    let state_for_repair = state.clone();
    let refresh_for_repair = refresh_cb.clone();
    let tx_for_repair = tx.clone();
    let repair_install_id = inst.install_id.clone();

    let repair_button = if installed_ready || is_launching {
        None
    } else {
        Some(
            Element::icon_button_content(super::icons::repair())
                .tooltip("Repair install")
                .on_click(move |_| {
                    super::repair::repair_install_by_id(
                        &state_for_repair,
                        &repair_install_id,
                        &refresh_for_repair,
                        &tx_for_repair,
                    );
                }),
        )
    };

    let mut play_button = Element::button("\u{25b6}")
        .intent(Intent::Success)
        .disabled(!installed_ready || is_launching)
        .tooltip(play_tooltip);
    if let Some(reason) = play_reason {
        play_button = play_button.tooltip(reason);
    }
    let mut actions = Element::row()
        .spacing(8)
        .child(play_button.on_click(move |_| {
            super::launch::launch_instance(
                &state_for_play,
                &play_id,
                &refresh_for_play,
                &tx_for_play,
            );
        }));
    if let Some(btn) = repair_button {
        actions = actions.child(btn);
    }
    let mut info_col = Element::col()
        .weight(1.0)
        .spacing(4)
        .child(
            Element::label(&inst.name)
                .font_size(16.0)
                .font_weight(600)
                .fg_role(Role::Text),
        )
        .child(
            Element::label(&install_label)
                .font_size(12.0)
                .fg_role(Role::TextMuted),
        );
    if is_installing {
        let progress_line = match repair_progress {
            Some((stage, percent)) => format!("{stage} {percent}%"),
            None => "Installing...".to_string(),
        };
        info_col = info_col.child(
            Element::label(progress_line)
                .font_size(11.0)
                .fg_role(Role::TextMuted),
        );
    }
    if is_corrupt {
        let error_line = match repair_error {
            Some(message) => format!("Install error: {message}"),
            None => "Corrupt: press Repair".to_string(),
        };
        info_col = info_col.child(
            Element::label(error_line)
                .font_size(11.0)
                .fg_role(Role::TextMuted),
        );
    }
    info_col = info_col.child(
        Element::label(format!("Last played: {last_played}"))
            .font_size(11.0)
            .fg_role(Role::TextDisabled),
    );
    Element::row()
        .width_match()
        .corner(10.0)
        .bg_role(Role::Surface)
        .border_role(Role::Border, 1)
        .padding(14)
        .spacing(12)
        .child(info_col)
        .child(
            actions
                .child(
                    Element::icon_button_content(super::icons::folder())
                        .tooltip("Open instance folder")
                        .on_click(move |_| {
                            super::ops::open_instance_folder(&state_for_folder, &folder_id);
                        }),
                )
                .child(
                    Element::icon_button_content(super::icons::duplicate())
                        .tooltip("Duplicate instance")
                        .on_click(move |_| {
                            super::ops::duplicate_instance(
                                &state_for_dup,
                                &dup_id,
                                &refresh_for_dup,
                            );
                        }),
                )
                .child(
                    Element::icon_button_content(super::icons::trash())
                        .tooltip("Remove instance")
                        .on_click(move |_| {
                            confirm_for_remove.ask(&remove_id, &remove_name);
                        }),
                ),
        )
}
