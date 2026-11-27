//! Real end-to-end check against Mojang servers: resolve metadata, install a
//! vanilla version (client jar, libraries, natives, assets), build the launch
//! plan, and start Java with a local profile. The game window is only allowed to
//! live for `SPARROW_E2E_SECS` seconds (default 25), then the process is killed.
//!
//! Everything is written under `SPARROW_E2E_ROOT` (default `~/scratch/sparrow-e2e`),
//! never into the launcher's real data directory.
//!
//! Run with:
//!   cargo run --release --example e2e_install_launch -- 1.21.1
//!   SPARROW_E2E_INSTALL_ONLY=1 cargo run --release --example e2e_install_launch

use sparrow_launcher::domain::game::{GameInstallation, InstallState};
use sparrow_launcher::domain::instance::{Instance, InstanceState};
use sparrow_launcher::domain::{GameInstallationId, InstanceId};
use sparrow_launcher::services::java;
use sparrow_launcher::services::minecraft::installation;
use sparrow_launcher::services::minecraft::launching::{self, LaunchAccount};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn main() {
    let version_id = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "1.21.1".to_string());
    let root = std::env::var("SPARROW_E2E_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").expect("HOME is set");
            PathBuf::from(home).join("scratch/sparrow-e2e")
        });
    let install_dir = root.join("games").join(&version_id);
    let game_dir = root.join("instances").join("e2e");
    let install_only = std::env::var("SPARROW_E2E_INSTALL_ONLY").is_ok();
    let run_secs: u64 = std::env::var("SPARROW_E2E_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(25);

    println!("root        = {}", root.display());
    println!("version     = {version_id}");
    println!("install dir = {}", install_dir.display());

    let libraries_dir = root.join("shared").join("libraries");
    let assets_dir = root.join("shared").join("assets");
    let shared_versions_dir = root.join("shared").join("versions");
    std::fs::create_dir_all(&libraries_dir).expect("create shared libraries dir");
    std::fs::create_dir_all(&assets_dir).expect("create shared assets dir");
    std::fs::create_dir_all(&shared_versions_dir).expect("create shared versions dir");
    let mut last_pct = 255u8;
    let started = Instant::now();
    let summary = installation::install_version(
        &install_dir,
        &libraries_dir,
        &assets_dir,
        &version_id,
        None,
        &mut |msg, frac| {
            let pct = (frac * 100.0).clamp(0.0, 100.0) as u8;
            if pct / 5 != last_pct / 5 || pct == 100 {
                last_pct = pct;
                println!("[{pct:3}%] {msg}");
            }
        },
    )
    .expect("install failed");
    println!(
        "install ok in {:.1}s: {} downloaded, {} already present, {} assets, {} native jars",
        started.elapsed().as_secs_f64(),
        summary.files_downloaded,
        summary.files_skipped,
        summary.assets,
        summary.natives
    );

    if install_only {
        println!("E2E_INSTALL_OK");
        return;
    }

    let version = launching::load_installed_version(&install_dir, &shared_versions_dir)
        .expect("installed version.json");
    let major = version.java_major();
    let runtime = java::find_compatible_java(major).expect("no compatible Java");
    println!(
        "java        = {} (major {:?}, needs {major}+)",
        runtime.path.display(),
        runtime.major_version
    );

    let install = GameInstallation {
        id: GameInstallationId("e2e-install".into()),
        version_id: version_id.clone(),
        version_type: "release".into(),
        install_dir: install_dir.to_string_lossy().into_owned(),
        state: InstallState::Installed,
        verified_at_ms: Some(now_ms()),
        loader: sparrow_launcher::domain::game::LoaderKind::Vanilla,
        loader_version: None,
    };
    let instance = Instance {
        id: InstanceId("e2e-instance".into()),
        name: "E2E".into(),
        game_install_id: install.id.clone(),
        game_dir: game_dir.to_string_lossy().into_owned(),
        java_path: Some(runtime.path.to_string_lossy().into_owned()),
        jvm_args: Vec::new(),
        last_launched_at_ms: None,
        created_at_ms: now_ms(),
        state: InstanceState::Ready,
    };
    std::fs::create_dir_all(&game_dir).expect("create game dir");

    let account = LaunchAccount::local("SparrowTest").expect("local account");
    let plan = launching::build_launch_plan(
        &instance,
        &install,
        &version,
        &account,
        &runtime.path.to_string_lossy(),
        &libraries_dir,
        &assets_dir,
    )
    .expect("launch plan");
    println!(
        "plan        = {} java args, log {}",
        plan.args.len(),
        plan.log_path
    );

    let mut child = launching::launch_plan(&plan).expect("spawn java");
    let deadline = Instant::now() + Duration::from_secs(run_secs);
    let mut exited = None;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().expect("try_wait") {
            exited = Some(status);
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    let log_path = PathBuf::from(&plan.log_path);
    let log = std::fs::read_to_string(&log_path).unwrap_or_default();
    let tail: String = log
        .lines()
        .rev()
        .take(25)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    println!("--- game log tail ---\n{tail}\n---------------------");

    match exited {
        Some(status) => {
            println!("E2E_FAIL: game exited early with {status}");
            std::process::exit(1);
        }
        None => {
            let _ = child.kill();
            let _ = child.wait();
            let ready = log.contains("Created:")
                || log.contains("Starting Minecraft")
                || log.contains("OpenAL initialized")
                || log.contains("Backend library");
            if ready {
                println!("E2E_LAUNCH_OK: game stayed alive {run_secs}s and initialized");
            } else {
                println!("E2E_LAUNCH_UNCONFIRMED: no initialization marker in log");
                std::process::exit(2);
            }
        }
    }
}
