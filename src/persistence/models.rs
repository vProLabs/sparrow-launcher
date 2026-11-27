use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfigFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub active_account_id: Option<String>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub ms_client_id: Option<String>,
    /// Account ids whose refresh token still needs to be removed from secure
    /// storage. Recorded before the account row is saved away, so a crash or a
    /// keyring failure cannot strand a long-lived token without a retry path.
    #[serde(default)]
    pub pending_token_deletions: Vec<String>,
    #[serde(default)]
    pub last_window_width: Option<u32>,
    #[serde(default)]
    pub last_window_height: Option<u32>,
}

impl Default for AppConfigFile {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            active_account_id: None,
            java_path: None,
            ms_client_id: None,
            pending_token_deletions: Vec::new(),
            last_window_width: None,
            last_window_height: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAccount {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String, // "microsoft" | "local"
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub xuid: Option<String>,
    #[serde(default)]
    pub entitled: bool,
    #[serde(default)]
    pub skin_ref: Option<String>,
    #[serde(default)]
    pub last_used_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AccountsFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub accounts: Vec<StoredAccount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredInstance {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub game_install_id: String,
    #[serde(default)]
    pub game_dir: String,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    #[serde(default)]
    pub last_launched_at_ms: Option<i64>,
    #[serde(default)]
    pub created_at_ms: i64,
    #[serde(default)]
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstancesFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub instances: Vec<StoredInstance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredGameInstall {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub version_id: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub install_dir: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub verified_at_ms: Option<i64>,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub loader_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstallsFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub installs: Vec<StoredGameInstall>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredLaunchRecord {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub started_at_ms: i64,
    #[serde(default)]
    pub ended_at_ms: Option<i64>,
    #[serde(default)]
    pub success: bool,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub error_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LaunchHistoryFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub records: Vec<StoredLaunchRecord>,
}
