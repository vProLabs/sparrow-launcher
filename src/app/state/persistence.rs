use super::conversions::{
    stored_account_to_domain, stored_install_to_domain, stored_instance_to_domain,
    stored_launch_to_domain,
};
use super::recovery::load_json_or_recover;
use super::{AppState, MAX_LAUNCH_HISTORY};
use crate::domain::errors::AppResult;
use crate::domain::game::GameInstallation;
use crate::domain::instance::Instance;
use crate::domain::instance::{InstanceState, LaunchRecord};
use crate::persistence::models::{
    AccountsFile, AppConfigFile, InstallsFile, InstancesFile, LaunchHistoryFile,
};
use crate::persistence::paths::AppPaths;
use crate::persistence::storage::InstanceLock;
use std::collections::HashMap;
use std::sync::Arc;

impl AppState {
    /// Load state for a fresh process. Takes an exclusive lock so that a second
    /// launcher cannot interleave writes with this one.
    pub fn load_or_new() -> AppResult<Self> {
        let paths = AppPaths::detect()?;
        paths.ensure_dirs()?;
        let lock = Arc::new(InstanceLock::acquire(&paths.config_dir)?);
        let mut state = Self::load_from(paths)?;
        state.lock = Some(lock);
        Ok(state)
    }

    /// Load state from explicit paths (used by tests and alternate roots).
    pub fn load_from(paths: AppPaths) -> AppResult<Self> {
        paths.ensure_dirs()?;
        let mut warnings = Vec::new();
        let config = load_json_or_recover(
            &paths.config_file(),
            AppConfigFile::default(),
            &mut warnings,
        )?;
        let accounts_file = load_json_or_recover(
            &paths.accounts_file(),
            AccountsFile::default(),
            &mut warnings,
        )?;
        let instances_file = load_json_or_recover(
            &paths.instances_file(),
            InstancesFile::default(),
            &mut warnings,
        )?;
        let installs_file = load_json_or_recover(
            &paths.installs_file(),
            InstallsFile::default(),
            &mut warnings,
        )?;
        let history_file = load_json_or_recover(
            &paths.launch_history_file(),
            LaunchHistoryFile::default(),
            &mut warnings,
        )?;

        let mut accounts = Vec::new();
        for (idx, stored) in accounts_file.accounts.into_iter().enumerate() {
            match stored_account_to_domain(stored) {
                Ok(a) => accounts.push(a),
                Err(e) => warnings.push(format!("accounts.json entry {idx}: {e}")),
            }
        }
        let mut installs: Vec<GameInstallation> = Vec::new();
        for (idx, stored) in installs_file.installs.into_iter().enumerate() {
            match stored_install_to_domain(stored) {
                Ok(i) => installs.push(i),
                Err(e) => warnings.push(format!("installs.json entry {idx}: {e}")),
            }
        }
        let mut instances: Vec<Instance> = Vec::new();
        for (idx, stored) in instances_file.instances.into_iter().enumerate() {
            match stored_instance_to_domain(stored) {
                Ok(i) => instances.push(i),
                Err(e) => warnings.push(format!("instances.json entry {idx}: {e}")),
            }
        }
        let mut history: Vec<LaunchRecord> = history_file
            .records
            .into_iter()
            .map(stored_launch_to_domain)
            .collect();

        let mut config = config;
        // Repair dangling references instead of letting the UI show "Not signed in"
        // or phantom instances after a partial save.
        if let Some(id) = config.active_account_id.clone() {
            if !accounts.iter().any(|a| a.id.0 == id) {
                warnings.push(format!(
                    "Active account {id} no longer exists; selection cleared."
                ));
                config.active_account_id = None;
            }
        }
        for inst in instances.iter_mut() {
            if !installs.iter().any(|i| i.id == inst.game_install_id) {
                if inst.state != InstanceState::Broken {
                    warnings.push(format!(
                        "Instance '{}' references a missing game install; marked broken.",
                        inst.name
                    ));
                }
                inst.state = InstanceState::Broken;
            }
        }
        let before = history.len();
        history.retain(|r| instances.iter().any(|i| i.id == r.instance_id));
        if history.len() != before {
            warnings.push(format!(
                "Dropped {} launch record(s) for instances that no longer exist.",
                before - history.len()
            ));
        }
        history.sort_by_key(|r| std::cmp::Reverse(r.started_at_ms));
        history.truncate(MAX_LAUNCH_HISTORY);

        Ok(Self {
            paths,
            config,
            accounts,
            instances,
            installs,
            launch_history: history,
            available_versions: Vec::new(),
            versions_loading: false,
            loader_versions: HashMap::new(),
            loader_versions_loading: std::collections::HashSet::new(),
            last_toast: if warnings.is_empty() {
                None
            } else {
                Some(warnings.join(" | "))
            },
            notifications: Vec::new(),
            next_notification_id: 1,
            ms_sign_in: None,
            install_progress: HashMap::new(),
            install_errors: HashMap::new(),
            launching_instances: Vec::new(),
            lock: None,
        })
    }
}
