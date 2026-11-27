use crate::domain::{GameInstallationId, InstanceId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstanceState {
    Ready,
    Installing,
    Broken,
}

#[derive(Debug, Clone)]
pub struct Instance {
    pub id: InstanceId,
    pub name: String,
    pub game_install_id: GameInstallationId,
    pub game_dir: String,
    pub java_path: Option<String>,
    pub jvm_args: Vec<String>,
    pub last_launched_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub state: InstanceState,
}

#[derive(Debug, Clone)]
pub struct LaunchRecord {
    pub instance_id: InstanceId,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub error_summary: Option<String>,
}
