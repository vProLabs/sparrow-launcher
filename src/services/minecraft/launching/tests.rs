//! Launch plan characterization tests with Fabric fixtures.

use super::*;
use crate::domain::game::{GameInstallation, InstallState};
use crate::domain::id::now_ms;
use crate::domain::instance::Instance;
use crate::services::minecraft::metadata::{RuleTarget, VersionJson};
use std::path::PathBuf;

fn fabric_classpath_fixture() -> (
    Instance,
    GameInstallation,
    VersionJson,
    LaunchAccount,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
) {
    use crate::domain::{GameInstallationId, InstanceId};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!(
        "sparrow-fabric-cp-{}-{}-{}-{:?}",
        std::process::id(),
        now_ms(),
        unique,
        std::thread::current().id()
    ));
    let install_dir = base.join("game");
    let game_dir = base.join("instance");
    let libraries_dir = base.join("libraries");
    let assets_dir = base.join("assets");
    for dir in [&install_dir, &game_dir, &libraries_dir, &assets_dir] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::create_dir_all(install_dir.join("natives")).unwrap();
    std::fs::write(install_dir.join("client.jar"), b"client").unwrap();
    std::fs::create_dir_all(assets_dir.join("indexes")).unwrap();
    std::fs::write(assets_dir.join("indexes").join("26.3.json"), b"{}").unwrap();

    let mojang_rel = PathBuf::from("com/example/mojanglib/1.0/mojanglib-1.0.jar");
    let fabric_rel = PathBuf::from("net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar");
    for rel in [&mojang_rel, &fabric_rel] {
        let full = libraries_dir.join(rel);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, b"jar").unwrap();
    }

    let version: VersionJson = serde_json::from_value(serde_json::json!({
            "id": "fabric-loader-0.20.1-26.3",
            "type": "release",
            "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "assets": "26.3",
            "assetIndex": {"id": "26.3", "sha1": "a".repeat(40), "url": "https://example.com/index.json"},
            "downloads": {"client": {"sha1": "b".repeat(40), "url": "https://example.com/client.jar"}},
            "libraries": [
                {
                    "name": "com.example:mojanglib:1.0",
                    "downloads": {"artifact": {
                        "path": "com/example/mojanglib/1.0/mojanglib-1.0.jar",
                        "sha1": "c".repeat(40),
                        "url": "https://example.com/mojanglib.jar"
                    }}
                },
                {
                    "name": "net.fabricmc:fabric-loader:0.20.1",
                    "url": "https://maven.fabricmc.net/"
                }
            ]
        }))
        .unwrap();

    let instance = Instance {
        id: InstanceId("inst-fabric-cp".into()),
        name: "Test".into(),
        game_install_id: GameInstallationId("game-fabric-cp".into()),
        game_dir: game_dir.to_string_lossy().to_string(),
        java_path: None,
        jvm_args: Vec::new(),
        last_launched_at_ms: None,
        created_at_ms: 0,
        state: crate::domain::instance::InstanceState::Ready,
    };
    let install = GameInstallation {
        id: GameInstallationId("game-fabric-cp".into()),
        version_id: "26.3".into(),
        version_type: "release".into(),
        install_dir: install_dir.to_string_lossy().to_string(),
        state: InstallState::Installed,
        verified_at_ms: None,
        loader: crate::domain::game::LoaderKind::Fabric,
        loader_version: Some("0.20.1".into()),
    };
    let account = LaunchAccount {
        username: "Tester".into(),
        uuid: "00000000-0000-0000-0000-000000000000".into(),
        access_token: "token".into(),
        user_type: "legacy".into(),
        xuid: String::new(),
    };
    (
        instance,
        install,
        version,
        account,
        install_dir,
        libraries_dir,
        assets_dir,
        base,
    )
}

#[test]
fn fabric_loader_jar_reaches_the_classpath() {
    let (instance, install, version, account, _install_dir, libraries_dir, assets_dir, base) =
        fabric_classpath_fixture();
    let plan = build_launch_plan_for_target(
        &instance,
        &install,
        &version,
        &account,
        "java",
        &libraries_dir,
        &assets_dir,
        &RuleTarget::new("linux", "x86_64"),
    )
    .expect("launch plan builds with Fabric libraries present");
    let cp = classpath_from_plan(&plan).expect("plan has -cp");
    assert!(
        cp.contains("mojanglib-1.0.jar"),
        "vanilla library missing from classpath: {cp}"
    );
    assert!(
        cp.contains("fabric-loader-0.20.1.jar"),
        "Fabric loader missing from classpath (KnotClient would fail): {cp}"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn missing_fabric_loader_jar_fails_with_reinstall_hint() {
    let (instance, install, version, account, _install_dir, libraries_dir, assets_dir, base) =
        fabric_classpath_fixture();
    std::fs::remove_file(
        libraries_dir.join("net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"),
    )
    .unwrap();
    let err = build_launch_plan_for_target(
        &instance,
        &install,
        &version,
        &account,
        "java",
        &libraries_dir,
        &assets_dir,
        &RuleTarget::new("linux", "x86_64"),
    )
    .expect_err("missing Fabric jar must fail the launch plan");
    let message = err.to_string().to_ascii_lowercase();
    assert!(
        message.contains("fabric-loader"),
        "error names the jar: {message}"
    );
    assert!(
        message.contains("reinstall"),
        "error points at repair: {message}"
    );
    let _ = std::fs::remove_dir_all(&base);
}
