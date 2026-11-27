use crate::domain::errors::{AppError, AppResult};
use crate::persistence::models::{
    AccountsFile, AppConfigFile, InstallsFile, InstancesFile, LaunchHistoryFile, SCHEMA_VERSION,
};
use crate::persistence::storage::{is_corrupt, read_json};
use std::fs;

fn quarantine_corrupt(path: &std::path::Path) -> AppResult<std::path::PathBuf> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let backup = path.with_extension(format!("corrupt-{ts}.json"));
    fs::rename(path, &backup).map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!(
                "refusing to overwrite unreadable {} (backup {} failed: {e})",
                path.display(),
                backup.display()
            ),
        ))
    })?;
    Ok(backup)
}

/// Read one state file, quarantining genuinely corrupt content.
///
/// IO errors (permissions, disk failure) are propagated: the launcher must not
/// silently continue with empty defaults and then overwrite the user's data.
pub(crate) fn load_json_or_recover<T>(
    path: &std::path::Path,
    default: T,
    warnings: &mut Vec<String>,
) -> AppResult<T>
where
    T: serde::de::DeserializeOwned + serde::Serialize + HasSchemaVersion,
{
    // Probe the schema version from raw JSON before typed decoding. A file from
    // a newer build is refused rather than quarantined or overwritten.
    if path.exists() {
        let raw = fs::read(path)?;
        // Invalid JSON is corruption, not a compatibility problem: let read_json
        // classify it so the file gets quarantined instead of aborting startup.
        if let Ok(probe) = serde_json::from_slice::<serde_json::Value>(&raw) {
            let version = probe
                .get("schema_version")
                .and_then(|v| v.as_u64())
                .unwrap_or(u64::from(SCHEMA_VERSION)) as u32;
            if version > SCHEMA_VERSION {
                return Err(AppError::Config(format!(
                    "{} was written by a newer Sparrow Launcher (schema {version} > {SCHEMA_VERSION}). Update the launcher; the file was left untouched.",
                    path.display()
                )));
            }
        }
    }
    match read_json::<T>(path) {
        Ok(Some(v)) => {
            if v.schema_version() != SCHEMA_VERSION && v.schema_version() != 0 {
                let backup = quarantine_corrupt(path)?;
                warnings.push(format!(
                    "Unsupported schema in {}; backup: {}",
                    path.display(),
                    backup.display()
                ));
                Ok(default)
            } else {
                Ok(v)
            }
        }
        Ok(None) => Ok(default),
        Err(e) if is_corrupt(&e) => {
            let backup = quarantine_corrupt(path)?;
            warnings.push(format!(
                "Corrupt state file {}; backup: {}",
                path.display(),
                backup.display()
            ));
            Ok(default)
        }
        Err(e) => Err(e),
    }
}

pub(crate) trait HasSchemaVersion {
    fn schema_version(&self) -> u32;
}
impl HasSchemaVersion for AppConfigFile {
    fn schema_version(&self) -> u32 {
        self.schema_version
    }
}
impl HasSchemaVersion for AccountsFile {
    fn schema_version(&self) -> u32 {
        self.schema_version
    }
}
impl HasSchemaVersion for InstancesFile {
    fn schema_version(&self) -> u32 {
        self.schema_version
    }
}
impl HasSchemaVersion for InstallsFile {
    fn schema_version(&self) -> u32 {
        self.schema_version
    }
}
impl HasSchemaVersion for LaunchHistoryFile {
    fn schema_version(&self) -> u32 {
        self.schema_version
    }
}
