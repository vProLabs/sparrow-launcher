use super::saving::SAVE_FAIL_BEFORE;
use super::AppState;
use crate::domain::account::{Account, AccountKind, AuthState};
use crate::domain::game::{GameInstallation, InstallState};
use crate::domain::instance::{Instance, InstanceState, LaunchRecord};
use crate::domain::{AccountId, GameInstallationId, InstanceId};
use crate::persistence::paths::AppPaths;
use std::fs;

fn scratch(name: &str) -> AppPaths {
    let dir = std::env::temp_dir().join(format!(
        "sparrow-state-test-{}-{}",
        std::process::id(),
        name
    ));
    let _ = fs::remove_dir_all(&dir);
    AppPaths::from_root(dir)
}

#[test]
fn state_roundtrips_all_five_files() {
    let paths = scratch("roundtrip");
    let mut st = AppState::load_from(paths.clone()).unwrap();
    st.accounts.push(Account {
        id: AccountId("acct-1".into()),
        kind: AccountKind::Local,
        username: "Tester".into(),
        uuid: None,
        xuid: None,
        entitled: false,
        skin_ref: None,
        last_used_ms: Some(1),
        auth_state: AuthState::Local,
    });
    st.config.active_account_id = Some("acct-1".into());
    st.installs.push(GameInstallation {
        id: GameInstallationId("inst-1".into()),
        version_id: "1.21".into(),
        version_type: "release".into(),
        install_dir: "/tmp/g".into(),
        state: InstallState::Installed,
        verified_at_ms: None,
        loader: crate::domain::game::LoaderKind::Vanilla,
        loader_version: None,
    });
    st.instances.push(Instance {
        id: InstanceId("instance-1".into()),
        name: "Main".into(),
        game_install_id: GameInstallationId("inst-1".into()),
        game_dir: "/tmp/i".into(),
        java_path: None,
        jvm_args: vec![],
        last_launched_at_ms: Some(10),
        created_at_ms: 1,
        state: InstanceState::Ready,
    });
    st.push_launch_record(LaunchRecord {
        instance_id: InstanceId("instance-1".into()),
        started_at_ms: 10,
        ended_at_ms: Some(20),
        success: true,
        exit_code: Some(0),
        error_summary: None,
    });
    st.save().unwrap();
    drop(st);

    let st = AppState::load_from(paths).unwrap();
    assert_eq!(st.accounts.len(), 1);
    assert_eq!(st.instances.len(), 1);
    assert_eq!(st.installs.len(), 1);
    assert_eq!(st.launch_history.len(), 1);
    assert_eq!(
        st.active_account().map(|a| a.username.as_str()),
        Some("Tester")
    );
    assert!(st.last_toast.is_none());
}

#[test]
fn failed_save_rolls_back_files_written_before_the_failure() {
    let paths = scratch("rollback");
    let mut st = AppState::load_from(paths.clone()).unwrap();
    st.accounts.push(Account {
        id: AccountId("acct-1".into()),
        kind: AccountKind::Local,
        username: "Before".into(),
        uuid: None,
        xuid: None,
        entitled: false,
        skin_ref: None,
        last_used_ms: Some(1),
        auth_state: AuthState::Local,
    });
    st.config.active_account_id = Some("acct-1".into());
    st.save().unwrap();

    st.accounts[0].username = "After".into();
    // Config is written last. Fail right before it so the four earlier
    // files have already been replaced and the rollback path is exercised.
    SAVE_FAIL_BEFORE.with(|f| f.set(Some(4)));
    let error = st.save().unwrap_err().to_string();
    SAVE_FAIL_BEFORE.with(|f| f.set(None));
    assert!(
        error.contains("injected save failure before file 4"),
        "unexpected error: {error}"
    );

    let accounts = fs::read_to_string(paths.accounts_file()).unwrap();
    assert!(accounts.contains("\"Before\""), "{accounts}");
    assert!(!accounts.contains("\"After\""), "{accounts}");
    let leftovers = fs::read_dir(paths.config_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .count();
    assert_eq!(leftovers, 0);
}

#[test]
fn corrupt_file_is_quarantined_and_reported() {
    let paths = scratch("corrupt");
    paths.ensure_dirs().unwrap();
    fs::write(paths.config_file(), "{broken").unwrap();
    let st = AppState::load_from(paths.clone()).unwrap();
    assert!(st.last_toast.as_deref().unwrap().contains("Corrupt"));
    let backups = fs::read_dir(paths.config_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".corrupt-"))
        .count();
    assert_eq!(backups, 1);
}

#[test]
fn dangling_references_are_repaired_on_load() {
    let paths = scratch("dangling");
    let mut st = AppState::load_from(paths.clone()).unwrap();
    st.config.active_account_id = Some("gone".into());
    st.instances.push(Instance {
        id: InstanceId("i1".into()),
        name: "Broken".into(),
        game_install_id: GameInstallationId("missing-install".into()),
        game_dir: "/tmp/i".into(),
        java_path: None,
        jvm_args: vec![],
        last_launched_at_ms: None,
        created_at_ms: 1,
        state: InstanceState::Ready,
    });
    st.push_launch_record(LaunchRecord {
        instance_id: InstanceId("ghost".into()),
        started_at_ms: 1,
        ended_at_ms: None,
        success: true,
        exit_code: None,
        error_summary: None,
    });
    st.save().unwrap();
    drop(st);

    let st = AppState::load_from(paths).unwrap();
    assert!(st.config.active_account_id.is_none());
    assert_eq!(st.instances[0].state, InstanceState::Broken);
    assert!(st.launch_history.is_empty());
    let toast = st.last_toast.unwrap();
    assert!(toast.contains("Active account"));
    assert!(toast.contains("missing game install"));
}

#[test]
fn newer_schema_is_refused_not_overwritten() {
    let paths = scratch("newer");
    paths.ensure_dirs().unwrap();
    let body = r#"{"schema_version":999,"accounts":[]}"#;
    fs::write(paths.accounts_file(), body).unwrap();
    let err = AppState::load_from(paths.clone()).unwrap_err();
    assert!(format!("{err}").contains("newer"));
    assert_eq!(fs::read_to_string(paths.accounts_file()).unwrap(), body);
}

#[test]
fn unreadable_file_is_an_error_not_defaults() {
    let paths = scratch("unreadable");
    paths.ensure_dirs().unwrap();
    fs::create_dir(paths.accounts_file()).unwrap();
    assert!(AppState::load_from(paths).is_err());
}
