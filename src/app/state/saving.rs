use super::conversions::{
    domain_account_to_stored, domain_install_to_stored, domain_instance_to_stored,
    domain_launch_to_stored,
};
use super::AppState;
use crate::domain::errors::{AppError, AppResult};
use crate::persistence::models::{
    AccountsFile, InstallsFile, InstancesFile, LaunchHistoryFile, SCHEMA_VERSION,
};
use crate::persistence::storage::{write_bytes_atomic, write_json_atomic};
use std::fs;

#[cfg(test)]
thread_local! {
    /// Test-only failpoint: make `save` fail immediately before the file at
    /// this index is written, after the earlier files were already replaced.
    /// Thread-local so parallel tests cannot interfere with each other.
    pub(crate) static SAVE_FAIL_BEFORE: std::cell::Cell<Option<usize>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn save_failpoint(index: usize) -> AppResult<()> {
    if SAVE_FAIL_BEFORE.with(|f| f.get()) == Some(index) {
        return Err(AppError::Io(std::io::Error::other(format!(
            "injected save failure before file {index}"
        ))));
    }
    Ok(())
}

#[cfg(not(test))]
#[inline]
fn save_failpoint(_index: usize) -> AppResult<()> {
    Ok(())
}

impl AppState {
    pub fn save(&self) -> AppResult<()> {
        self.paths.ensure_dirs()?;
        // Five files are written one at a time and there is no atomic rename
        // across them. Keep the previous bytes so a failure halfway through
        // (disk full, permission change) does not leave a mix of old and new
        // state behind while the caller believes the save did nothing.
        let files = [
            self.paths.accounts_file(),
            self.paths.installs_file(),
            self.paths.instances_file(),
            self.paths.launch_history_file(),
            self.paths.config_file(),
        ];
        let mut snapshots: Vec<Option<Vec<u8>>> = Vec::with_capacity(files.len());
        for path in &files {
            match fs::read(path) {
                Ok(bytes) => snapshots.push(Some(bytes)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => snapshots.push(None),
                Err(e) => {
                    return Err(AppError::Io(std::io::Error::new(
                        e.kind(),
                        format!(
                            "cannot back up {} before saving: {e}. No files were changed.",
                            path.display()
                        ),
                    )))
                }
            }
        }

        let result = (|| -> AppResult<()> {
            // Referents first: an account/install must exist before something
            // points at it, and config last, so a crash mid-save leaves a
            // consistent prefix.
            save_failpoint(0)?;
            write_json_atomic(
                &files[0],
                &AccountsFile {
                    schema_version: SCHEMA_VERSION,
                    accounts: self.accounts.iter().map(domain_account_to_stored).collect(),
                },
            )?;
            save_failpoint(1)?;
            write_json_atomic(
                &files[1],
                &InstallsFile {
                    schema_version: SCHEMA_VERSION,
                    installs: self.installs.iter().map(domain_install_to_stored).collect(),
                },
            )?;
            save_failpoint(2)?;
            write_json_atomic(
                &files[2],
                &InstancesFile {
                    schema_version: SCHEMA_VERSION,
                    instances: self
                        .instances
                        .iter()
                        .map(domain_instance_to_stored)
                        .collect(),
                },
            )?;
            save_failpoint(3)?;
            write_json_atomic(
                &files[3],
                &LaunchHistoryFile {
                    schema_version: SCHEMA_VERSION,
                    records: self
                        .launch_history
                        .iter()
                        .map(domain_launch_to_stored)
                        .collect(),
                },
            )?;
            save_failpoint(4)?;
            write_json_atomic(&files[4], &self.config)?;
            Ok(())
        })();

        if let Err(error) = result {
            let mut rollback_error = None;
            for (path, snapshot) in files.iter().zip(&snapshots) {
                let restored = match snapshot {
                    Some(bytes) => write_bytes_atomic(path, bytes),
                    None => match fs::remove_file(path) {
                        Ok(()) => Ok(()),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                        Err(e) => Err(AppError::Io(std::io::Error::new(
                            e.kind(),
                            format!("{}: {e}", path.display()),
                        ))),
                    },
                };
                if let Err(e) = restored {
                    rollback_error.get_or_insert_with(|| format!("{}: {e}", path.display()));
                }
            }
            return Err(match rollback_error {
                None => error,
                Some(detail) => AppError::Config(format!(
                    "{error}; rollback of the partial save also failed ({detail}). Restart the launcher before making more changes."
                )),
            });
        }
        Ok(())
    }
}
