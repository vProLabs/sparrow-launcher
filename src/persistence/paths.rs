use crate::domain::errors::{AppError, AppResult};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub config_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub games_dir: PathBuf,
    pub instances_dir: PathBuf,
    pub skins_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub shared_dir: PathBuf,
    pub shared_libraries_dir: PathBuf,
    pub shared_assets_dir: PathBuf,
    pub shared_versions_dir: PathBuf,
}

impl AppPaths {
    pub fn detect() -> AppResult<Self> {
        let root = default_root()?;
        Ok(Self::from_root(root))
    }

    pub fn from_root(root: PathBuf) -> Self {
        let shared_dir = root.join("shared");
        Self {
            config_dir: root.join("config"),
            logs_dir: root.join("logs"),
            cache_dir: root.join("cache"),
            downloads_dir: root.join("downloads"),
            games_dir: root.join("games"),
            instances_dir: root.join("instances"),
            skins_dir: root.join("skins"),
            backups_dir: root.join("backups"),
            shared_libraries_dir: shared_dir.join("libraries"),
            shared_assets_dir: shared_dir.join("assets"),
            shared_versions_dir: shared_dir.join("versions"),
            shared_dir,
            root,
        }
    }

    pub fn ensure_dirs(&self) -> AppResult<()> {
        for dir in [
            &self.root,
            &self.config_dir,
            &self.logs_dir,
            &self.cache_dir,
            &self.downloads_dir,
            &self.games_dir,
            &self.instances_dir,
            &self.skins_dir,
            &self.backups_dir,
            &self.shared_dir,
            &self.shared_libraries_dir,
            &self.shared_assets_dir,
            &self.shared_versions_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn accounts_file(&self) -> PathBuf {
        self.config_dir.join("accounts.json")
    }

    pub fn instances_file(&self) -> PathBuf {
        self.config_dir.join("instances.json")
    }

    pub fn installs_file(&self) -> PathBuf {
        self.config_dir.join("installs.json")
    }

    pub fn launch_history_file(&self) -> PathBuf {
        self.config_dir.join("launch_history.json")
    }
}

fn non_empty_absolute(var: &str) -> Option<PathBuf> {
    let value = std::env::var_os(var)?;
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Some(path)
    } else {
        // XDG spec: relative values must be ignored, otherwise state lands in cwd.
        None
    }
}

fn default_root() -> AppResult<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let base = non_empty_absolute("APPDATA")
            .ok_or_else(|| AppError::Config("APPDATA is not set to an absolute path".into()))?;
        return Ok(base.join("SparrowLauncher"));
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = non_empty_absolute("XDG_DATA_HOME") {
            return Ok(xdg.join("sparrow-launcher"));
        }
        let home = non_empty_absolute("HOME")
            .ok_or_else(|| AppError::Config("HOME is not set to an absolute path".into()))?;
        Ok(home.join(".local/share/sparrow-launcher"))
    }
}

pub fn is_safe_child_path(base: &Path, candidate: &Path) -> bool {
    let Ok(base) = base.canonicalize() else {
        return false;
    };
    let Ok(cand) = candidate.canonicalize() else {
        return false;
    };
    cand.starts_with(base)
}
