use crate::ui::shell::SharedState;

/// Comparable snapshot of everything the Instances page renders. The switcher
/// is keyed on this rather than the global `refresh` counter, so install and
/// download progress (which bumps `refresh` on every tick) cannot rebuild the
/// page and re-stat every install directory. Version data is part of the key
/// so the Create dialog refreshes when background fetches land.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct InstancesKey {
    pub(super) instances: Vec<InstanceRow>,
    pub(super) installs: Vec<InstallRow>,
    pub(super) launching: Vec<String>,
    pub(super) versions: Vec<(String, String, String)>,
    pub(super) loader_versions: Vec<(String, Vec<(String, String)>)>,
    pub(super) loader_loading: Vec<String>,
    /// Live repair feedback: (install id, stage, percent 0-100). Percent is
    /// rounded to an integer so the key stays Eq and Hash (f32 is neither).
    pub(super) progress: Vec<(String, String, u8)>,
    /// Install failure text by install id, shown when an install is Corrupt.
    pub(super) errors: Vec<(String, String)>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct InstanceRow {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) install_id: String,
    pub(super) last_launched_at_ms: Option<i64>,
    pub(super) created_at_ms: i64,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct InstallRow {
    pub(super) id: String,
    pub(super) version_id: String,
    pub(super) version_type: String,
    pub(super) loader: String,
    pub(super) loader_version: String,
    pub(super) state: String,
    pub(super) install_dir: String,
}

impl InstancesKey {
    pub(super) fn progress_for(&self, install_id: &str) -> Option<(&str, u8)> {
        self.progress
            .iter()
            .find(|(id, _, _)| id == install_id)
            .map(|(_, stage, percent)| (stage.as_str(), *percent))
    }

    pub(super) fn error_for(&self, install_id: &str) -> Option<&str> {
        self.errors
            .iter()
            .find(|(id, _)| id == install_id)
            .map(|(_, message)| message.as_str())
    }

    /// Explains why Play is disabled for an instance row. The disabled logic
    /// itself lives in list.rs and is unchanged; this only provides the text.
    pub(super) fn play_hint(
        &self,
        install_id: &str,
        install_state: Option<&str>,
        installed_ready: bool,
        is_launching: bool,
    ) -> Option<String> {
        if installed_ready && !is_launching {
            return None;
        }
        if is_launching {
            return Some("Starting: wait".to_string());
        }
        if install_state.is_none() {
            return Some("No install assigned".to_string());
        }
        if install_state == Some("Installing") {
            return match self.progress_for(install_id) {
                Some((_, percent)) => Some(format!("Installing {percent}%: wait")),
                None => Some("Installing: wait".to_string()),
            };
        }
        if install_state == Some("Corrupt") {
            return Some("Corrupt: press Repair".to_string());
        }
        Some("Not installed: press Repair".to_string())
    }
}

pub(super) fn capture(state: &SharedState) -> InstancesKey {
    let s = state.borrow();
    let mut instances: Vec<InstanceRow> = s
        .instances
        .iter()
        .map(|i| InstanceRow {
            id: i.id.0.clone(),
            name: i.name.clone(),
            install_id: i.game_install_id.0.clone(),
            last_launched_at_ms: i.last_launched_at_ms,
            created_at_ms: i.created_at_ms,
        })
        .collect();
    instances.sort_by(|a, b| {
        b.last_launched_at_ms
            .cmp(&a.last_launched_at_ms)
            .then_with(|| a.created_at_ms.cmp(&b.created_at_ms))
    });
    let installs = s
        .installs
        .iter()
        .map(|g| InstallRow {
            id: g.id.0.clone(),
            version_id: g.version_id.clone(),
            version_type: g.version_type.clone(),
            loader: g.loader.label().to_string(),
            loader_version: g.loader_version.clone().unwrap_or_default(),
            state: format!("{:?}", g.state),
            install_dir: g.install_dir.clone(),
        })
        .collect();
    let mut launching = s.launching_instances.clone();
    launching.sort();
    let versions = s.available_versions.clone();
    let mut loader_versions: Vec<(String, Vec<(String, String)>)> = s
        .loader_versions
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    loader_versions.sort_by(|a, b| a.0.cmp(&b.0));
    let mut loader_loading: Vec<String> = s.loader_versions_loading.iter().cloned().collect();
    loader_loading.sort();
    let mut progress: Vec<(String, String, u8)> = s
        .install_progress
        .iter()
        .map(|(id, view)| {
            let percent = (view.progress * 100.0).clamp(0.0, 100.0).round() as u8;
            (id.clone(), view.stage.clone(), percent)
        })
        .collect();
    progress.sort_by(|a, b| a.0.cmp(&b.0));
    let mut errors: Vec<(String, String)> = s
        .install_errors
        .iter()
        .map(|(id, message)| (id.clone(), message.clone()))
        .collect();
    errors.sort_by(|a, b| a.0.cmp(&b.0));
    InstancesKey {
        instances,
        installs,
        launching,
        versions,
        loader_versions,
        loader_loading,
        progress,
        errors,
    }
}
