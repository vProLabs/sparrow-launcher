use crate::domain::account::{Account, AccountKind, AuthState};
use crate::domain::game::{GameInstallation, InstallState};
use crate::domain::instance::{Instance, InstanceState, LaunchRecord};
use crate::domain::{AccountId, GameInstallationId, InstanceId};
use crate::persistence::models::StoredLaunchRecord;

pub(crate) fn stored_account_to_domain(
    s: crate::persistence::models::StoredAccount,
) -> Result<Account, String> {
    let kind = match s.kind.as_str() {
        "local" => AccountKind::Local,
        "microsoft" => AccountKind::Microsoft,
        other => return Err(format!("unknown account kind '{other}'")),
    };
    let auth_state = if kind == AccountKind::Local {
        AuthState::Local
    } else {
        AuthState::SignedOut
    };
    Ok(Account {
        id: AccountId(s.id),
        kind,
        username: s.username,
        uuid: s.uuid,
        xuid: s.xuid,
        entitled: s.entitled,
        skin_ref: s.skin_ref,
        last_used_ms: s.last_used_ms,
        auth_state,
    })
}

pub(crate) fn domain_account_to_stored(a: &Account) -> crate::persistence::models::StoredAccount {
    crate::persistence::models::StoredAccount {
        id: a.id.0.clone(),
        kind: match a.kind {
            AccountKind::Local => "local".into(),
            AccountKind::Microsoft => "microsoft".into(),
        },
        username: a.username.clone(),
        uuid: a.uuid.clone(),
        xuid: a.xuid.clone(),
        entitled: a.entitled,
        skin_ref: a.skin_ref.clone(),
        last_used_ms: a.last_used_ms,
    }
}

pub(crate) fn stored_instance_to_domain(
    s: crate::persistence::models::StoredInstance,
) -> Result<Instance, String> {
    let state = match s.state.as_str() {
        "ready" => InstanceState::Ready,
        "broken" => InstanceState::Broken,
        "installing" => InstanceState::Installing,
        other => return Err(format!("unknown instance state '{other}'")),
    };
    Ok(Instance {
        id: InstanceId(s.id),
        name: s.name,
        game_install_id: GameInstallationId(s.game_install_id),
        game_dir: s.game_dir,
        java_path: s.java_path,
        jvm_args: s.jvm_args,
        last_launched_at_ms: s.last_launched_at_ms,
        created_at_ms: s.created_at_ms,
        state,
    })
}

pub(crate) fn domain_instance_to_stored(
    i: &Instance,
) -> crate::persistence::models::StoredInstance {
    crate::persistence::models::StoredInstance {
        id: i.id.0.clone(),
        name: i.name.clone(),
        game_install_id: i.game_install_id.0.clone(),
        game_dir: i.game_dir.clone(),
        java_path: i.java_path.clone(),
        jvm_args: i.jvm_args.clone(),
        last_launched_at_ms: i.last_launched_at_ms,
        created_at_ms: i.created_at_ms,
        state: match i.state {
            InstanceState::Ready => "ready".into(),
            InstanceState::Broken => "broken".into(),
            InstanceState::Installing => "installing".into(),
        },
    }
}

pub(crate) fn stored_install_to_domain(
    s: crate::persistence::models::StoredGameInstall,
) -> Result<GameInstallation, String> {
    let state = match s.state.as_str() {
        "installed" => InstallState::Installed,
        "installing" => InstallState::Installing,
        "corrupt" => InstallState::Corrupt,
        "not_installed" => InstallState::NotInstalled,
        other => return Err(format!("unknown install state '{other}'")),
    };
    let loader = crate::domain::game::LoaderKind::parse(&s.loader);
    Ok(GameInstallation {
        id: GameInstallationId(s.id),
        version_id: s.version_id,
        version_type: s.version_type,
        install_dir: s.install_dir,
        state,
        verified_at_ms: s.verified_at_ms,
        loader,
        loader_version: s.loader_version,
    })
}

pub(crate) fn domain_install_to_stored(
    i: &GameInstallation,
) -> crate::persistence::models::StoredGameInstall {
    crate::persistence::models::StoredGameInstall {
        id: i.id.0.clone(),
        version_id: i.version_id.clone(),
        version_type: i.version_type.clone(),
        install_dir: i.install_dir.clone(),
        state: match i.state {
            InstallState::Installed => "installed".into(),
            InstallState::Installing => "installing".into(),
            InstallState::Corrupt => "corrupt".into(),
            InstallState::NotInstalled => "not_installed".into(),
        },
        verified_at_ms: i.verified_at_ms,
        loader: i.loader.as_str().to_string(),
        loader_version: i.loader_version.clone(),
    }
}

pub(crate) fn stored_launch_to_domain(s: StoredLaunchRecord) -> LaunchRecord {
    LaunchRecord {
        instance_id: InstanceId(s.instance_id),
        started_at_ms: s.started_at_ms,
        ended_at_ms: s.ended_at_ms,
        success: s.success,
        exit_code: s.exit_code,
        error_summary: s.error_summary,
    }
}

pub(crate) fn domain_launch_to_stored(r: &LaunchRecord) -> StoredLaunchRecord {
    StoredLaunchRecord {
        instance_id: r.instance_id.0.clone(),
        started_at_ms: r.started_at_ms,
        ended_at_ms: r.ended_at_ms,
        success: r.success,
        exit_code: r.exit_code,
        error_summary: r.error_summary.clone(),
    }
}
