use crate::domain::GameInstallationId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallState {
    NotInstalled,
    Installing,
    Installed,
    Corrupt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoaderKind {
    Vanilla,
    Forge,
    NeoForge,
    Fabric,
}

impl LoaderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
            Self::Fabric => "fabric",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "forge" => Self::Forge,
            "neoforge" | "neo_forge" | "neo-forge" => Self::NeoForge,
            "fabric" => Self::Fabric,
            _ => Self::Vanilla,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
            Self::Fabric => "Fabric",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameInstallation {
    pub id: GameInstallationId,
    pub version_id: String,
    pub version_type: String,
    pub install_dir: String,
    pub state: InstallState,
    pub verified_at_ms: Option<i64>,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
}
