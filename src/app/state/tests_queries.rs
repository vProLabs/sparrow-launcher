use super::AppState;
use crate::domain::instance::{Instance, InstanceState, LaunchRecord};
use crate::domain::{GameInstallationId, InstanceId};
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
fn launch_start_row_is_hidden_until_the_launch_finishes() {
    let paths = scratch("launch-lifecycle");
    let mut st = AppState::load_from(paths).unwrap();
    let id = InstanceId("i1".into());
    st.start_launch_record(&id, 100);
    assert_eq!(st.launch_history.len(), 1);
    assert!(st.launch_history[0].ended_at_ms.is_none());
    assert!(
        st.recent_launches(3).is_empty(),
        "an in-progress launch must not appear as recent"
    );

    assert!(st.finish_launch_record(&id, 100, true, Some(0), None));
    assert_eq!(st.recent_launches(3).len(), 1);

    // A duplicated exit event must not append or overwrite the row.
    assert!(!st.finish_launch_record(&id, 100, false, Some(1), Some("dup".into())));
    assert_eq!(st.launch_history.len(), 1);
    assert!(st.launch_history[0].success);
}

#[test]
fn finish_without_a_start_row_still_records_the_launch() {
    let paths = scratch("launch-no-start");
    let mut st = AppState::load_from(paths).unwrap();
    let id = InstanceId("i1".into());
    assert!(st.finish_launch_record(&id, 50, false, None, Some("no start".into())));
    assert_eq!(st.launch_history.len(), 1);
    assert!(st.launch_history[0].ended_at_ms.is_some());
    assert!(!st.launch_history[0].success);
}

#[test]
fn top_played_excludes_never_launched_and_honors_limit() {
    let paths = scratch("top-played");
    let mut st = AppState::load_from(paths).unwrap();
    for (idx, last) in [(0, None), (1, Some(100)), (2, Some(300)), (3, Some(200))] {
        st.instances.push(Instance {
            id: InstanceId(format!("i{idx}")),
            name: format!("Instance {idx}"),
            game_install_id: GameInstallationId("g".into()),
            game_dir: "/tmp/i".into(),
            java_path: None,
            jvm_args: vec![],
            last_launched_at_ms: last,
            created_at_ms: idx,
            state: InstanceState::Ready,
        });
    }
    st.launch_history.clear();
    st.launch_history.push(LaunchRecord {
        instance_id: InstanceId("i1".into()),
        started_at_ms: 10,
        ended_at_ms: Some(20),
        success: true,
        exit_code: Some(0),
        error_summary: None,
    });
    st.launch_history.push(LaunchRecord {
        instance_id: InstanceId("i2".into()),
        started_at_ms: 30,
        ended_at_ms: Some(40),
        success: true,
        exit_code: Some(0),
        error_summary: None,
    });
    st.launch_history.push(LaunchRecord {
        instance_id: InstanceId("i2".into()),
        started_at_ms: 50,
        ended_at_ms: Some(60),
        success: true,
        exit_code: Some(0),
        error_summary: None,
    });
    st.launch_history.push(LaunchRecord {
        instance_id: InstanceId("i3".into()),
        started_at_ms: 70,
        ended_at_ms: Some(80),
        success: true,
        exit_code: Some(0),
        error_summary: None,
    });

    let top = st.top_played_instances(2);
    assert_eq!(top.len(), 2);
    assert_eq!(top[0].id.0, "i2");
    assert_eq!(top[1].id.0, "i3");
    assert!(st.top_played_instances(10).iter().all(|i| i.id.0 != "i0"));
}
