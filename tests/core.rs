use sparrow_launcher::domain::account::{Account, AccountKind, AuthState};
use sparrow_launcher::domain::game::{GameInstallation, InstallState};
use sparrow_launcher::domain::id::new_id;
use sparrow_launcher::domain::instance::{Instance, InstanceState, LaunchRecord};
use sparrow_launcher::domain::{AccountId, GameInstallationId, InstanceId};
use sparrow_launcher::persistence::models::{
    AppConfigFile, InstancesFile, StoredInstance, SCHEMA_VERSION,
};
use sparrow_launcher::persistence::storage::{read_json, write_json_atomic};
use sparrow_launcher::platform::filesystem::safe_join;
use sparrow_launcher::services::java::parse_major_version;
use sparrow_launcher::services::minecraft::downloads::verify_sha1;
use sparrow_launcher::services::minecraft::installation::extract_zip_safe;
use sparrow_launcher::services::minecraft::launching::{
    build_launch_plan, classpath_from_plan, classpath_separator, offline_uuid, LaunchAccount,
};
use sparrow_launcher::services::minecraft::metadata::{
    asset_object_rel_path, parse_asset_index, parse_version_json, RuleTarget, VersionJson,
};
use sparrow_launcher::services::minecraft::versions::VersionManifest;

#[test]
fn id_is_unique() {
    let a = new_id("t");
    let b = new_id("t");
    assert_ne!(a, b);
    assert!(a.starts_with("t-"));
}

#[test]
fn local_account_not_authenticated() {
    let a = Account {
        id: AccountId("1".into()),
        kind: AccountKind::Local,
        username: "P".into(),
        uuid: None,
        xuid: None,
        entitled: false,
        skin_ref: None,
        last_used_ms: None,
        auth_state: AuthState::Local,
    };
    assert!(a.is_local());
    assert!(!a.is_authenticated());
}

#[test]
fn ms_account_requires_entitlement_and_ready() {
    let mut a = Account {
        id: AccountId("1".into()),
        kind: AccountKind::Microsoft,
        username: "P".into(),
        uuid: Some("u".into()),
        xuid: None,
        entitled: false,
        skin_ref: None,
        last_used_ms: None,
        auth_state: AuthState::Ready,
    };
    assert!(!a.is_authenticated());
    a.entitled = true;
    assert!(a.is_authenticated());
}

#[test]
fn config_defaults_use_current_schema() {
    let c = AppConfigFile::default();
    assert_eq!(c.schema_version, SCHEMA_VERSION);
    assert!(c.ms_client_id.is_none());
}

#[test]
fn failed_launch_is_not_recent() {
    let paths = sparrow_launcher::persistence::paths::AppPaths::from_root(
        std::env::temp_dir().join(format!("sparrow-test-{}", new_id("p"))),
    );
    let mut state = sparrow_launcher::app::state::AppState::load_from(paths).unwrap();
    state.launch_history.push(LaunchRecord {
        instance_id: InstanceId("i1".into()),
        started_at_ms: 100,
        ended_at_ms: Some(200),
        success: false,
        exit_code: Some(1),
        error_summary: Some("crashed".into()),
    });
    assert!(state.recent_launches(3).is_empty());
}

#[test]
fn recent_launch_sorting_limit3() {
    let paths = sparrow_launcher::persistence::paths::AppPaths::from_root(
        std::env::temp_dir().join(format!("sparrow-test-{}", new_id("p"))),
    );
    let mut state = sparrow_launcher::app::state::AppState::load_from(paths).unwrap();
    state.launch_history = vec![
        LaunchRecord {
            instance_id: InstanceId("a".into()),
            started_at_ms: 1,
            ended_at_ms: None,
            success: true,
            exit_code: None,
            error_summary: None,
        },
        LaunchRecord {
            instance_id: InstanceId("b".into()),
            started_at_ms: 3,
            ended_at_ms: None,
            success: true,
            exit_code: None,
            error_summary: None,
        },
        LaunchRecord {
            instance_id: InstanceId("c".into()),
            started_at_ms: 2,
            ended_at_ms: None,
            success: false,
            exit_code: Some(1),
            error_summary: None,
        },
        LaunchRecord {
            instance_id: InstanceId("d".into()),
            started_at_ms: 4,
            ended_at_ms: None,
            success: true,
            exit_code: None,
            error_summary: None,
        },
        LaunchRecord {
            instance_id: InstanceId("e".into()),
            started_at_ms: 2,
            ended_at_ms: None,
            success: true,
            exit_code: None,
            error_summary: None,
        },
    ];
    let recent = state.recent_launches(3);
    assert_eq!(recent.len(), 3);
    assert_eq!(recent[0].instance_id.0, "d");
    assert_eq!(recent[1].instance_id.0, "b");
    assert_eq!(recent[2].instance_id.0, "e");
}

#[test]
fn safe_join_rejects_traversal() {
    let base = std::env::temp_dir().join(format!("sparrow-safe-{}", new_id("s")));
    std::fs::create_dir_all(&base).unwrap();
    let bad = std::path::Path::new("../evil.txt");
    let r = safe_join(&base, bad);
    assert!(r.is_err());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn atomic_json_roundtrip() {
    let dir = std::env::temp_dir().join(format!("sparrow-json-{}", new_id("j")));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    let cfg = AppConfigFile {
        schema_version: SCHEMA_VERSION,
        active_account_id: Some("a".into()),
        java_path: Some("/bin/java".into()),
        ms_client_id: None,
        pending_token_deletions: Vec::new(),
        last_window_width: None,
        last_window_height: None,
    };
    write_json_atomic(&path, &cfg).unwrap();
    let mut second = cfg.clone();
    second.java_path = Some("/usr/bin/java".into());
    second
        .pending_token_deletions
        .push("00000000-0000-0000-0000-000000000000".into());
    write_json_atomic(&path, &second).unwrap();
    let read: Option<AppConfigFile> = read_json(&path).unwrap();
    let read = read.unwrap();
    assert_eq!(read.schema_version, SCHEMA_VERSION);
    assert_eq!(read.active_account_id.as_deref(), Some("a"));
    assert_eq!(read.java_path.as_deref(), Some("/usr/bin/java"));
    assert_eq!(read.pending_token_deletions.len(), 1);
    // Older config files, written before the field existed, must still load.
    let legacy = r#"{"schema_version":2,"active_account_id":null}"#;
    let parsed: AppConfigFile = serde_json::from_str(legacy).unwrap();
    assert!(parsed.pending_token_deletions.is_empty());
    let leftovers = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .count();
    assert_eq!(leftovers, 0, "atomic write left temp files behind");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn java_major_parsing() {
    assert_eq!(parse_major_version("openjdk version \"21.0.1\""), Some(21));
    assert_eq!(parse_major_version("java version \"1.8.0_392\""), Some(8));
    assert_eq!(parse_major_version("17.0.9"), Some(17));
}

const SYNTHETIC_VERSION: &str = r#"{
  "id": "1.21.1",
  "type": "release",
  "mainClass": "net.minecraft.client.main.Main",
  "assets": "17",
  "assetIndex": {
    "id": "17",
    "sha1": "7777777777777777777777777777777777777777",
    "size": 1234,
    "totalSize": 5678,
    "url": "https://example.invalid/indexes/17.json"
  },
  "downloads": {
    "client": {
      "sha1": "1111111111111111111111111111111111111111",
      "size": 10,
      "url": "https://example.invalid/client.jar"
    }
  },
  "libraries": [
    {
      "name": "com.example:alpha:1.0",
      "downloads": {
        "artifact": {
          "path": "com/example/alpha/1.0/alpha-1.0.jar",
          "sha1": "2222222222222222222222222222222222222222",
          "url": "https://example.invalid/alpha.jar"
        }
      }
    },
    {
      "name": "com.example:beta:1.0",
      "downloads": {
        "artifact": {
          "path": "com/example/beta/1.0/beta-1.0.jar",
          "sha1": "3333333333333333333333333333333333333333",
          "url": "https://example.invalid/beta.jar"
        }
      }
    },
    {
      "name": "com.example:always:1.0",
      "downloads": {
        "artifact": {
          "path": "com/example/always/1.0/always-1.0.jar",
          "sha1": "9999999999999999999999999999999999999999",
          "url": "https://example.invalid/always.jar"
        }
      },
      "rules": [
        { "action": "allow" },
        { "action": "disallow", "os": { "name": "windows" } }
      ]
    },
    {
      "name": "org.lwjgl:lwjgl:3.3.3",
      "downloads": {
        "artifact": {
          "path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
          "sha1": "4444444444444444444444444444444444444444",
          "url": "https://example.invalid/lwjgl.jar"
        },
        "classifiers": {
          "natives-linux": {
            "path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar",
            "sha1": "5555555555555555555555555555555555555555",
            "url": "https://example.invalid/lwjgl-natives.jar"
          }
        }
      },
      "natives": { "linux": "natives-linux" },
      "rules": [ { "action": "allow", "os": { "name": "linux" } } ]
    },
    {
      "name": "org.lwjgl:lwjgl-modern:3.3.3:natives-linux",
      "downloads": {
        "artifact": {
          "path": "org/lwjgl/lwjgl-modern/3.3.3/lwjgl-modern-3.3.3-natives-linux.jar",
          "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
          "url": "https://example.invalid/lwjgl-modern-natives.jar"
        }
      },
      "rules": [ { "action": "allow", "os": { "name": "linux" } } ]
    },
    {
      "name": "com.example:winonly:1.0",
      "downloads": {
        "artifact": {
          "path": "com/example/winonly/1.0/winonly-1.0.jar",
          "sha1": "6666666666666666666666666666666666666666",
          "url": "https://example.invalid/winonly.jar"
        }
      },
      "rules": [ { "action": "allow", "os": { "name": "windows" } } ]
    }
  ],
  "arguments": {
    "jvm": [
      "-Djava.library.path=${natives_directory}",
      "-Dminecraft.launcher.brand=${launcher_name}",
      "-cp",
      "${classpath}"
    ],
    "game": [
      "--username", "${auth_player_name}",
      "--version", "${version_name}",
      "--gameDir", "${game_directory}",
      "--assetsDir", "${assets_root}",
      "--assetIndex", "${assets_index_name}",
      "--uuid", "${auth_uuid}",
      "--accessToken", "${auth_access_token}",
      "--userType", "${user_type}",
      "--versionType", "${version_type}",
      {
        "rules": [ { "action": "allow", "features": { "has_custom_resolution": true } } ],
        "value": [ "--width", "${resolution_width}", "--height", "${resolution_height}" ]
      }
    ]
  },
  "logging": {
    "client": {
      "argument": "-Dlog4j.configurationFile=${path}",
      "file": {
        "id": "client-1.21.xml",
        "sha1": "8888888888888888888888888888888888888888",
        "url": "https://example.invalid/log.xml"
      },
      "type": "log4j2-xml"
    }
  },
  "javaVersion": { "majorVersion": 21 }
}"#;

fn scratch_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sparrow-plan-{tag}-{}", new_id("p")));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(path: &std::path::Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, contents).unwrap();
}

fn synthetic_version() -> VersionJson {
    parse_version_json(SYNTHETIC_VERSION).unwrap()
}

fn dummy_install(id: &str, install_dir: &str) -> GameInstallation {
    GameInstallation {
        id: GameInstallationId(id.into()),
        version_id: "1.21.1".into(),
        version_type: "release".into(),
        install_dir: install_dir.into(),
        state: InstallState::Installed,
        verified_at_ms: Some(1),
        loader: sparrow_launcher::domain::game::LoaderKind::Vanilla,
        loader_version: None,
    }
}

fn dummy_instance(install_id: &str, game_dir: &str) -> Instance {
    Instance {
        id: InstanceId("i".into()),
        name: "I".into(),
        game_install_id: GameInstallationId(install_id.into()),
        game_dir: game_dir.into(),
        java_path: None,
        jvm_args: vec![],
        last_launched_at_ms: None,
        created_at_ms: 0,
        state: InstanceState::Ready,
    }
}

/// Create every file the launch-plan validator and classpath builder expects.
fn make_installed_layout(root: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let install_dir = root.join("install");
    let game_dir = root.join("game");
    std::fs::create_dir_all(&game_dir).unwrap();
    write_file(&install_dir.join("client.jar"), b"fake client");
    write_file(
        &install_dir.join("assets/indexes/17.json"),
        b"{\"objects\":{}}",
    );
    std::fs::create_dir_all(install_dir.join("assets/objects")).unwrap();
    std::fs::create_dir_all(install_dir.join("natives")).unwrap();
    for rel in [
        "com/example/alpha/1.0/alpha-1.0.jar",
        "com/example/beta/1.0/beta-1.0.jar",
        "com/example/always/1.0/always-1.0.jar",
        "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
        "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar",
        "org/lwjgl/lwjgl-modern/3.3.3/lwjgl-modern-3.3.3-natives-linux.jar",
    ] {
        write_file(&install_dir.join(rel), b"fake library");
    }
    write_file(&install_dir.join("logging/client-1.21.xml"), b"<xml/>");
    (install_dir, game_dir)
}

#[test]
fn synthetic_version_json_parses_rules_and_natives() {
    let version = synthetic_version();
    assert_eq!(version.id, "1.21.1");
    assert_eq!(version.main_class, "net.minecraft.client.main.Main");
    assert_eq!(version.asset_index.as_ref().unwrap().id, "17");
    assert_eq!(version.java_major(), 21);

    let linux = RuleTarget::new("linux", "x86_64");
    let names: Vec<&str> = version
        .allowed_libraries(&linux)
        .iter()
        .map(|l| l.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "com.example:alpha:1.0",
            "com.example:beta:1.0",
            "com.example:always:1.0",
            "org.lwjgl:lwjgl:3.3.3",
            "org.lwjgl:lwjgl-modern:3.3.3:natives-linux"
        ],
        "windows-only library must not be on the Linux classpath"
    );

    let windows = RuleTarget::new("windows", "x86_64");
    let win_names: Vec<&str> = version
        .allowed_libraries(&windows)
        .iter()
        .map(|l| l.name.as_str())
        .collect();
    assert!(win_names.contains(&"com.example:winonly:1.0"));
    assert!(
        !win_names.contains(&"org.lwjgl:lwjgl:3.3.3"),
        "linux-only library must not be on the Windows classpath"
    );
    assert!(
        !win_names.contains(&"com.example:always:1.0"),
        "last matching rule must be able to disallow Windows"
    );

    let lwjgl = version
        .libraries
        .iter()
        .find(|l| l.name.contains("lwjgl"))
        .unwrap();
    assert_eq!(
        lwjgl.native_classifier(&linux).as_deref(),
        Some("natives-linux")
    );
    assert!(lwjgl.native_artifact(&linux).is_some());
    assert!(lwjgl.native_artifact(&windows).is_none());

    let modern = version
        .libraries
        .iter()
        .find(|l| l.name.contains("lwjgl-modern"))
        .unwrap();
    assert!(modern.is_native_library());
    assert_eq!(modern.name_classifier(), Some("natives-linux"));
    assert!(!lwjgl.is_native_library());
}

#[test]
fn synthetic_version_json_rejects_malformed_documents() {
    let broken = SYNTHETIC_VERSION.replace(
        "\"sha1\": \"1111111111111111111111111111111111111111\"",
        "\"sha1\": \"not-a-sha1\"",
    );
    let err = parse_version_json(&broken).unwrap_err();
    assert!(err.to_string().contains("sha1"), "err={err}");

    let no_main =
        SYNTHETIC_VERSION.replace("\"mainClass\": \"net.minecraft.client.main.Main\",", "");
    assert!(parse_version_json(&no_main).is_err());
    assert!(parse_version_json("{not json").is_err());
    assert!(parse_version_json("").is_err());
}

#[test]
fn asset_index_parses_objects_and_maps_to_prefix_paths() {
    let index = parse_asset_index(
        r#"{"objects":{"minecraft/lang/en_us.json":{"hash":"aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d","size":10}}}"#,
    )
    .unwrap();
    assert_eq!(index.objects.len(), 1);
    let object = &index.objects["minecraft/lang/en_us.json"];
    assert_eq!(
        asset_object_rel_path(&object.hash).unwrap(),
        std::path::PathBuf::from("assets/objects/aa/aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d")
    );
    assert!(parse_asset_index(r#"{"objects":{"x":{"hash":"bad"}}}"#).is_err());
}

#[test]
fn launch_plan_builds_classpath_and_substitutes_every_argument() {
    let root = scratch_dir("classpath");
    let (install_dir, game_dir) = make_installed_layout(&root);
    let version = synthetic_version();
    let install = dummy_install("g1", &install_dir.to_string_lossy());
    let inst = dummy_instance("g1", &game_dir.to_string_lossy());
    let account = LaunchAccount::local("Tester").unwrap();

    let libraries_dir = install_dir.clone();
    let assets_dir = install_dir.join("assets");
    let plan = build_launch_plan(
        &inst,
        &install,
        &version,
        &account,
        "/usr/bin/java",
        &libraries_dir,
        &assets_dir,
    )
    .unwrap();

    let classpath = classpath_from_plan(&plan).expect("plan has a classpath");
    let entries: Vec<&str> = classpath.split(classpath_separator()).collect();
    let expected: Vec<String> = [
        install_dir.join("client.jar"),
        install_dir.join("com/example/alpha/1.0/alpha-1.0.jar"),
        install_dir.join("com/example/beta/1.0/beta-1.0.jar"),
        install_dir.join("com/example/always/1.0/always-1.0.jar"),
        install_dir.join("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"),
    ]
    .iter()
    .map(|p| p.to_string_lossy().to_string())
    .collect();
    assert_eq!(entries, expected, "client jar first, then metadata order");
    assert!(
        !classpath.contains("winonly") && !classpath.contains("natives-linux"),
        "filtered and native libraries must not be on the classpath"
    );
    assert!(
        !classpath.contains("lwjgl-modern"),
        "modern natives (classifier in the Maven name) must be extracted, not put on the classpath"
    );

    for arg in &plan.args {
        assert!(
            !arg.contains("${"),
            "unsubstituted placeholder reached the command line: {arg}"
        );
    }
    assert!(plan.args.iter().any(|a| a == "-Xmx2G"));
    assert!(plan.args.iter().any(|a| a
        == &format!(
            "-Djava.library.path={}",
            install_dir.join("natives").display()
        )));
    assert!(plan.args.iter().any(|a| a
        == &format!(
            "-Dlog4j.configurationFile={}",
            install_dir.join("logging/client-1.21.xml").display()
        )));
    let username = plan.args.iter().position(|a| a == "--username").unwrap();
    assert_eq!(plan.args[username + 1], "Tester");
    let token = plan.args.iter().position(|a| a == "--accessToken").unwrap();
    assert_eq!(plan.args[token + 1], "0");
    let user_type = plan.args.iter().position(|a| a == "--userType").unwrap();
    assert_eq!(plan.args[user_type + 1], "legacy");
    let uuid = plan.args.iter().position(|a| a == "--uuid").unwrap();
    assert_eq!(plan.args[uuid + 1], offline_uuid("Tester"));
    assert!(
        !plan.args.iter().any(|a| a == "--width"),
        "feature-gated resolution arguments must stay disabled"
    );
    assert!(plan
        .args
        .iter()
        .any(|a| a == "net.minecraft.client.main.Main"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn launch_plan_respects_user_jvm_args() {
    let root = scratch_dir("jvm");
    let (install_dir, game_dir) = make_installed_layout(&root);
    let version = synthetic_version();
    let install = dummy_install("g1", &install_dir.to_string_lossy());
    let mut inst = dummy_instance("g1", &game_dir.to_string_lossy());
    inst.jvm_args = vec!["-Xmx4G".into(), "-XX:+UseG1GC".into()];
    let account = LaunchAccount::local("Tester").unwrap();

    let libraries_dir = install_dir.clone();
    let assets_dir = install_dir.join("assets");
    let plan = build_launch_plan(
        &inst,
        &install,
        &version,
        &account,
        "/usr/bin/java",
        &libraries_dir,
        &assets_dir,
    )
    .unwrap();
    assert!(plan.args.iter().any(|a| a == "-Xmx4G"));
    assert!(plan.args.iter().any(|a| a == "-XX:+UseG1GC"));
    assert!(!plan.args.iter().any(|a| a == "-Xmx2G"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn launch_plan_rejects_unassigned_install() {
    let version = synthetic_version();
    let inst = dummy_instance("unassigned", "/tmp/game");
    let install = dummy_install("g1", "/tmp/game");
    let account = LaunchAccount::local("Tester").unwrap();
    let err = build_launch_plan(
        &inst,
        &install,
        &version,
        &account,
        "/usr/bin/java",
        std::path::Path::new("/tmp"),
        std::path::Path::new("/tmp"),
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("no game installation"));
}

#[test]
fn launch_plan_rejects_empty_java() {
    let version = synthetic_version();
    let inst = dummy_instance("g1", "/tmp/game");
    let install = dummy_install("g1", "/tmp/game");
    let account = LaunchAccount::local("Tester").unwrap();
    let err = build_launch_plan(
        &inst,
        &install,
        &version,
        &account,
        "",
        std::path::Path::new("/tmp"),
        std::path::Path::new("/tmp"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Java path"));
}

#[test]
fn launch_plan_rejects_not_installed_state() {
    let version = synthetic_version();
    let inst = dummy_instance("g1", "/tmp/game");
    let mut install = dummy_install("g1", "/tmp/game");
    install.state = InstallState::NotInstalled;
    let account = LaunchAccount::local("Tester").unwrap();
    let err = build_launch_plan(
        &inst,
        &install,
        &version,
        &account,
        "/usr/bin/java",
        std::path::Path::new("/tmp"),
        std::path::Path::new("/tmp"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Install 1.21.1 first"));
}

#[test]
fn instance_serialization_roundtrip() {
    let f = InstancesFile {
        schema_version: SCHEMA_VERSION,
        instances: vec![StoredInstance {
            id: "i1".into(),
            name: "N".into(),
            game_install_id: "g1".into(),
            game_dir: "/tmp/g".into(),
            java_path: None,
            jvm_args: vec!["-Xmx2G".into()],
            last_launched_at_ms: Some(1),
            created_at_ms: 0,
            state: "ready".into(),
        }],
    };
    let json = serde_json::to_string(&f).unwrap();
    let back: InstancesFile = serde_json::from_str(&json).unwrap();
    assert_eq!(back.instances[0].name, "N");
    assert_eq!(back.instances[0].jvm_args, vec!["-Xmx2G"]);
}

#[test]
fn verify_sha1_matches() {
    let dir = std::env::temp_dir().join(format!("sparrow-sha1-{}", new_id("s")));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("f.bin");
    std::fs::write(&p, b"hello").unwrap();
    // sha1("hello") = aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d
    assert!(verify_sha1(&p, "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d").unwrap());
    assert!(!verify_sha1(&p, "0000000000000000000000000000000000000000").unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn extract_zip_safe_rejects_path_traversal() {
    let dir = std::env::temp_dir().join(format!("sparrow-zip-{}", new_id("z")));
    std::fs::create_dir_all(&dir).unwrap();
    let zip_path = dir.join("bad.zip");
    {
        let f = std::fs::File::create(&zip_path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("../evil.txt", opts).unwrap();
        use std::io::Write;
        z.write_all(b"evil").unwrap();
        z.finish().unwrap();
    }
    let out = dir.join("out");
    let err = extract_zip_safe(&zip_path, &out).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("unsafe") || msg.contains("invalid") || msg.contains("path"),
        "msg={msg}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_parses_release_and_latest() {
    let json = r#"{"latest":{"release":"1.21.1","snapshot":"24w33a"},"versions":[{"id":"24w33a","type":"snapshot","url":"https://example/s.json","time":"","releaseTime":"","sha1":"a"},{"id":"1.21.1","type":"release","url":"https://example/r.json","time":"","releaseTime":"","sha1":"b"}]}"#;
    let m: VersionManifest = serde_json::from_str(json).unwrap();
    assert_eq!(m.latest.release, "1.21.1");
    let latest = sparrow_launcher::services::minecraft::versions::latest_release(&m).unwrap();
    assert_eq!(latest.id, "1.21.1");
    let recent = sparrow_launcher::services::minecraft::versions::recent_releases(&m, 10);
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].id, "1.21.1");
}
