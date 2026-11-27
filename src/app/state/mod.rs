//! Application state and persistence coordination.

pub(crate) mod conversions;
pub mod notifications;
pub(crate) mod persistence;
pub mod queries;
pub(crate) mod recovery;
pub(crate) mod saving;

#[cfg(test)]
mod tests_persistence;
#[cfg(test)]
mod tests_queries;

pub use notifications::{
    AppNotification, InstallProgressView, MsSignInMethod, MsSignInPhase, MsSignInUi,
};

use crate::domain::account::Account;
use crate::domain::game::GameInstallation;
use crate::domain::instance::{Instance, LaunchRecord};
use crate::persistence::models::AppConfigFile;
use crate::persistence::paths::AppPaths;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::persistence::storage::InstanceLock;

/// Keep persisted launch history bounded; the UI only ever shows the newest 3.
pub(crate) const MAX_LAUNCH_HISTORY: usize = 200;

#[derive(Debug, Clone)]
pub struct AppState {
    pub paths: AppPaths,
    pub config: AppConfigFile,
    pub accounts: Vec<Account>,
    pub instances: Vec<Instance>,
    pub installs: Vec<GameInstallation>,
    pub launch_history: Vec<LaunchRecord>,
    pub available_versions: Vec<(String, String, String)>,
    /// True while the version manifest fetch is in flight. Guards the
    /// automatic fetch so concurrent builds spawn only one worker.
    pub versions_loading: bool,
    /// Key: "mc_version|loader" -> [(version, channel)]
    pub loader_versions: HashMap<String, Vec<(String, String)>>,
    pub loader_versions_loading: HashSet<String>,
    pub last_toast: Option<String>,
    pub notifications: Vec<AppNotification>,
    pub next_notification_id: u64,
    pub ms_sign_in: Option<MsSignInUi>,
    pub install_progress: HashMap<String, InstallProgressView>,
    pub install_errors: HashMap<String, String>,
    pub launching_instances: Vec<String>,
    lock: Option<Arc<InstanceLock>>,
}
