//! Launch plan validation and assembly.

use super::account::LaunchAccount;
use super::args::{build_game_args, build_jvm_args, classpath_separator, ensure_pair};
use super::classpath::{collect_classpath, strip_prefix_path};
use super::LaunchPlan;
use crate::domain::errors::{AppError, AppResult};
use crate::domain::game::{GameInstallation, InstallState};
use crate::domain::id::now_ms;
use crate::domain::instance::Instance;
use crate::services::minecraft::metadata::{
    RuleTarget, VersionJson, LAUNCHER_NAME, LAUNCHER_VERSION,
};
use std::path::Path;

pub fn build_launch_plan(
    instance: &Instance,
    install: &GameInstallation,
    version: &VersionJson,
    account: &LaunchAccount,
    java_path: &str,
    libraries_dir: &Path,
    assets_dir: &Path,
) -> AppResult<LaunchPlan> {
    build_launch_plan_for_target(
        instance,
        install,
        version,
        account,
        java_path,
        libraries_dir,
        assets_dir,
        &RuleTarget::current(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_launch_plan_for_target(
    instance: &Instance,
    install: &GameInstallation,
    version: &VersionJson,
    account: &LaunchAccount,
    java_path: &str,
    libraries_dir: &Path,
    assets_dir: &Path,
    target: &RuleTarget,
) -> AppResult<LaunchPlan> {
    if java_path.trim().is_empty() {
        return Err(AppError::Launch("Java path is not configured".into()));
    }
    if instance.game_dir.trim().is_empty() {
        return Err(AppError::Launch(
            "Instance game directory is not configured".into(),
        ));
    }
    if instance.game_install_id.0 == "unassigned" {
        return Err(AppError::Launch(
            "Instance has no game installation assigned".into(),
        ));
    }
    if instance.game_install_id != install.id {
        return Err(AppError::Launch(
            "Instance is assigned to a different game installation".into(),
        ));
    }
    if install.state != InstallState::Installed {
        return Err(AppError::Launch(format!(
            "Install {} first.",
            install.version_id
        )));
    }
    if install.install_dir.trim().is_empty() {
        return Err(AppError::Launch(
            "Game installation has no directory configured".into(),
        ));
    }
    let install_dir = Path::new(&install.install_dir);
    if !install_dir.is_dir() {
        return Err(AppError::Launch(format!(
            "Game installation directory is missing: {}",
            install.install_dir
        )));
    }
    if !Path::new(&instance.game_dir).is_dir() {
        return Err(AppError::Launch(format!(
            "Instance game directory is missing: {}",
            instance.game_dir
        )));
    }

    let client_path = install_dir.join(version.client_jar_path());
    if !client_path.is_file() {
        return Err(AppError::Launch(format!(
            "client.jar is missing for {}; reinstall it from Instances",
            install.version_id
        )));
    }
    let shared_assets_dir = assets_dir;
    if !shared_assets_dir.is_dir() {
        return Err(AppError::Launch(format!(
            "assets are missing for {}; reinstall the game files",
            install.version_id
        )));
    }
    let natives_dir = install_dir.join("natives");
    if !natives_dir.is_dir() {
        return Err(AppError::Launch(format!(
            "native libraries are missing for {}; reinstall the game files",
            install.version_id
        )));
    }
    let index_rel = version.asset_index_rel_path()?;
    let index_path = shared_assets_dir.join(strip_prefix_path(&index_rel, "assets"));
    let legacy_index = install_dir.join(&index_rel);
    if !index_path.is_file() && !legacy_index.is_file() {
        return Err(AppError::Launch(format!(
            "asset index is missing for {}; reinstall the game files",
            install.version_id
        )));
    }

    let classpath_paths =
        collect_classpath(version, target, &client_path, install_dir, libraries_dir)?;
    let classpath = classpath_paths
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(classpath_separator());

    let logging_path = match version.logging_rel_path()? {
        Some(rel) => {
            let path = install_dir.join(rel);
            if !path.is_file() {
                return Err(AppError::Launch(format!(
                    "logging configuration is missing for {}; reinstall the game files",
                    install.version_id
                )));
            }
            path.to_string_lossy().to_string()
        }
        None => String::new(),
    };

    let assets_root = shared_assets_dir.to_string_lossy().to_string();
    let natives = natives_dir.to_string_lossy().to_string();
    let version_name = if version.id.is_empty() {
        install.version_id.clone()
    } else {
        version.id.clone()
    };
    let version_type = if install.version_type.is_empty() {
        version.version_type.clone()
    } else {
        install.version_type.clone()
    };

    let substitutions = vec![
        ("${auth_player_name}", account.username.as_str()),
        ("${version_name}", version_name.as_str()),
        ("${game_directory}", instance.game_dir.as_str()),
        ("${assets_root}", assets_root.as_str()),
        ("${game_assets}", assets_root.as_str()),
        (
            "${assets_index_name}",
            version.asset_index_ref()?.id.as_str(),
        ),
        ("${auth_uuid}", account.uuid.as_str()),
        ("${auth_access_token}", account.access_token.as_str()),
        ("${auth_session}", account.access_token.as_str()),
        ("${user_type}", account.user_type.as_str()),
        ("${version_type}", version_type.as_str()),
        ("${natives_directory}", natives.as_str()),
        ("${launcher_name}", LAUNCHER_NAME),
        ("${launcher_version}", LAUNCHER_VERSION),
        ("${classpath}", classpath.as_str()),
        ("${classpath_separator}", classpath_separator()),
        ("${path}", logging_path.as_str()),
        ("${auth_xuid}", account.xuid.as_str()),
        ("${xuid}", account.xuid.as_str()),
        ("${clientid}", ""),
        ("${user_properties}", "{}"),
        ("${profile_name}", account.username.as_str()),
        // Resolution arguments are normally gated by the
        // has_custom_resolution feature (off). These values keep legacy
        // metadata from passing a literal placeholder to the game.
        ("${resolution_width}", "854"),
        ("${resolution_height}", "480"),
    ];

    let jvm_args = build_jvm_args(
        &instance.jvm_args,
        version,
        &substitutions,
        target,
        &natives,
        classpath.as_str(),
    )?;

    let mut game_args = build_game_args(version, &substitutions, target)?;

    ensure_pair(&mut game_args, "--username", &account.username);
    ensure_pair(&mut game_args, "--version", &version_name);
    ensure_pair(&mut game_args, "--gameDir", &instance.game_dir);
    ensure_pair(&mut game_args, "--assetsDir", &assets_root);
    ensure_pair(
        &mut game_args,
        "--assetIndex",
        &version.asset_index_ref()?.id,
    );
    ensure_pair(&mut game_args, "--uuid", &account.uuid);
    ensure_pair(&mut game_args, "--accessToken", &account.access_token);
    ensure_pair(&mut game_args, "--userType", &account.user_type);
    ensure_pair(&mut game_args, "--versionType", &version_type);

    let mut args = jvm_args;
    args.extend(game_args);
    for arg in &args {
        if arg.contains("${") {
            return Err(AppError::Launch(format!(
                "version metadata contains an unsupported argument placeholder: {arg}"
            )));
        }
    }

    Ok(LaunchPlan {
        java_path: java_path.to_string(),
        args,
        game_dir: instance.game_dir.clone(),
        log_path: Path::new(&instance.game_dir)
            .join("logs")
            .join(format!("sparrow-game-{}.log", now_ms()))
            .to_string_lossy()
            .to_string(),
    })
}
