//! Game process spawning and exit reporting.

use super::account::{acquire_refresh_slot, resolve_launch_account};
use super::plan::build_launch_plan;
use super::version::load_installed_version;
use super::LaunchPlan;
use crate::app::events::AppEvent;
use crate::domain::account::{Account, AccountKind};
use crate::domain::errors::{AppError, AppResult};
use crate::domain::game::{GameInstallation, LoaderKind};
use crate::domain::id::now_ms;
use crate::domain::instance::Instance;
use crate::services::authentication::MsAuthConfig;
use crate::services::java;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub fn launch_plan(plan: &LaunchPlan) -> AppResult<Child> {
    let java = Path::new(&plan.java_path);
    if plan.java_path.trim().is_empty() {
        return Err(AppError::Launch("Java path is not configured".into()));
    }
    if java.is_absolute() && !java.is_file() {
        return Err(AppError::Launch(format!(
            "Java executable not found: {}",
            plan.java_path
        )));
    }
    let log_path = Path::new(&plan.log_path);
    let log_dir = log_path
        .parent()
        .ok_or_else(|| AppError::Launch(format!("invalid launch log path: {}", plan.log_path)))?;
    fs::create_dir_all(log_dir).map_err(|e| {
        AppError::Launch(format!(
            "cannot create instance log directory {}: {e}",
            log_dir.display()
        ))
    })?;
    let log_file = File::create(log_path).map_err(|e| {
        AppError::Launch(format!(
            "cannot create launch log {}: {e}",
            log_path.display()
        ))
    })?;
    let stderr_file = log_file.try_clone().map_err(|e| {
        AppError::Launch(format!(
            "cannot duplicate launch log handle {}: {e}",
            log_path.display()
        ))
    })?;

    let mut cmd = Command::new(java);
    cmd.args(&plan.args)
        .current_dir(&plan.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr_file));
    cmd.spawn()
        .map_err(|e| AppError::Launch(format!("failed to start Java ({}): {e}", plan.java_path)))
}

/// Wait for the game and emit exactly one `LaunchExited` event. The caller has
/// already emitted `LaunchStarted`; spawn failures are reported by the caller
/// as an exit with `exit_code: None`.
#[allow(clippy::too_many_arguments)]
pub fn spawn_launch(
    instance: Instance,
    install: GameInstallation,
    account: Option<Account>,
    java_override: Option<String>,
    auth_config: MsAuthConfig,
    libraries_dir: PathBuf,
    assets_dir: PathBuf,
    shared_versions_dir: PathBuf,
    tx: windui::prelude::Sender<AppEvent>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let instance_id = instance.id.0.clone();
        let started_at_ms = now_ms();
        let prepared = (|| -> AppResult<LaunchPlan> {
            let _refresh_permit = acquire_refresh_slot(account.as_ref())?;
            let version =
                load_installed_version(Path::new(&install.install_dir), &shared_versions_dir)?;
            let resolved = resolve_launch_account(account.as_ref(), &auth_config)?;
            if let Some(warning) = resolved.warning {
                let _ = tx.send(AppEvent::Toast { message: warning });
            }
            // Per-instance auto Java in the XMCL style: a bare "java" or an
            // empty override means auto, which resolves the smallest JDK that
            // satisfies the version metadata (26.x needs Java 25). An
            // explicit path is validated and graded instead of trusted blind.
            let forge_loader = matches!(install.loader, LoaderKind::Forge);
            let (java_rt, _, java_note) = java::resolve_java_for_launch(
                version.java_major(),
                &install.version_id,
                forge_loader,
                java_override,
            )?;
            if let Some(note) = java_note {
                let _ = tx.send(AppEvent::Toast { message: note });
            }
            let java = java_rt.path.to_string_lossy().to_string();
            build_launch_plan(
                &instance,
                &install,
                &version,
                &resolved.account,
                &java,
                &libraries_dir,
                &assets_dir,
            )
        })();
        let plan = match prepared {
            Ok(plan) => plan,
            Err(e) => {
                // A failed Microsoft refresh means the stored session is no
                // longer usable. Reflect that in Accounts instead of leaving the
                // account labelled "signed in".
                if matches!(e, AppError::Auth(_)) {
                    if let Some(account) = account
                        .as_ref()
                        .filter(|a| a.kind == AccountKind::Microsoft)
                    {
                        let _ = tx.send(AppEvent::AuthRefreshFailed {
                            account_id: account.id.0.clone(),
                            error: e.to_string(),
                        });
                    }
                }
                let _ = tx.send(AppEvent::LaunchAborted {
                    instance_id,
                    error: e.to_string(),
                });
                return;
            }
        };

        // The game is about to be spawned. From this point on an exit belongs in
        // launch history even if spawning itself fails.
        let _ = tx.send(AppEvent::LaunchStarted {
            instance_id: instance_id.clone(),
            started_at_ms,
        });
        let spawned = launch_plan(&plan);
        drop(plan);
        let (exit_code, error) = match spawned {
            Ok(mut child) => match child.wait() {
                Ok(status) => {
                    let code = status.code();
                    let error = if status.success() {
                        None
                    } else if let Some(code) = code {
                        Some(format!("game exited with code {code}"))
                    } else {
                        Some("game terminated without an exit code (signal)".to_string())
                    };
                    (code, error)
                }
                Err(e) => (
                    None,
                    Some(format!("failed to wait for the game process: {e}")),
                ),
            },
            Err(e) => (None, Some(e.to_string())),
        };
        let _ = tx.send(AppEvent::LaunchExited {
            instance_id,
            started_at_ms,
            exit_code,
            error,
        });
    })
}
