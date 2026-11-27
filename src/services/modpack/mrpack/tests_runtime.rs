use std::path::Path;

use super::hashes::verify_sha512;
use super::hosts::{host_is_trusted, host_of};
use super::naming::{dedup_instance_name, instance_name_for_index};
use super::paths::validate_pack_path;
use super::runtime::resolve_runtime;
use super::tests_common::{test_dependencies, test_index};
use super::types::PackLoader;
use crate::domain::game::LoaderKind;

#[test]
fn runtime_resolution_accepts_index_or_map() {
    let from_index = resolve_runtime(&test_index()).unwrap();
    let from_map = resolve_runtime(&test_dependencies()).unwrap();
    assert_eq!(from_index.loader, LoaderKind::Fabric);
    assert_eq!(from_map.loader, PackLoader::Fabric);
    assert_eq!(from_index.minecraft_version, "1.20.1");
    assert_eq!(from_map.mc_version, "1.20.1");
    assert_eq!(from_index.loader_version.as_deref(), Some("0.15.0"));
    assert!(!from_index.quilt_present);
}

#[test]
fn runtime_resolution_covers_known_loaders() {
    let mut index = test_index();
    index.dependencies.remove("fabric-loader");
    index
        .dependencies
        .insert("neo-forge".to_string(), "21.1.0".to_string());
    let runtime = resolve_runtime(&index).unwrap();
    assert_eq!(runtime.loader, LoaderKind::NeoForge);

    let mut index = test_index();
    index.dependencies.remove("fabric-loader");
    index
        .dependencies
        .insert("quilt-loader".to_string(), "0.22.0".to_string());
    let runtime = resolve_runtime(&index).unwrap();
    assert_eq!(runtime.loader, LoaderKind::Vanilla);
    assert!(runtime.quilt_present);
    assert!(runtime.loader_version.is_none());
    assert!(!runtime.warnings.is_empty());

    let mut index = test_index();
    index.dependencies.remove("fabric-loader");
    let runtime = resolve_runtime(&index).unwrap();
    assert_eq!(runtime.loader, LoaderKind::Vanilla);
    assert!(runtime.loader_version.is_none());
}

#[test]
fn runtime_resolution_rejects_bad_dependencies() {
    let mut index = test_index();
    index.dependencies.remove("minecraft");
    assert!(resolve_runtime(&index).is_err());

    let mut index = test_index();
    index
        .dependencies
        .insert("forge".to_string(), "47.0.0".to_string());
    assert!(resolve_runtime(&index).is_err());

    let mut index = test_index();
    index
        .dependencies
        .insert("mystery-loader".to_string(), "9".to_string());
    let runtime = resolve_runtime(&index).unwrap();
    assert_eq!(runtime.loader, LoaderKind::Fabric);
    assert!(!runtime.warnings.is_empty());
}

#[test]
fn host_parsing_and_trust() {
    assert_eq!(
        host_of("https://cdn.modrinth.com/data/x.jar").as_deref(),
        Some("cdn.modrinth.com")
    );
    assert_eq!(
        host_of("https://EDGE.forgecdn.net:443/x").as_deref(),
        Some("edge.forgecdn.net")
    );
    assert!(host_of("http://cdn.modrinth.com/x").is_none());
    assert!(host_of("https://").is_none());
    assert!(host_is_trusted("cdn.modrinth.com"));
    assert!(host_is_trusted("mirror.cdn.modrinth.com"));
    assert!(!host_is_trusted("staging.modrinth.com"));
    assert!(!host_is_trusted("example.com"));
}

#[test]
fn naming_helpers_behave() {
    assert_eq!(
        instance_name_for_index("  My Pack ", Path::new("x.mrpack")),
        "My Pack"
    );
    assert_eq!(
        instance_name_for_index("", Path::new("Epic-Pack-1.20.1.mrpack")),
        "Epic-Pack"
    );
    assert_eq!(
        instance_name_for_index("   ", Path::new("pack_v2.3.mrpack")),
        "pack"
    );
    assert_eq!(
        dedup_instance_name("Pack", &["Pack".to_string(), "Other".to_string()]),
        "Pack (2)".to_string()
    );
    assert_eq!(
        dedup_instance_name("Pack", &["Other".to_string()]),
        "Pack".to_string()
    );
    assert_eq!(dedup_instance_name("  ", &[]), "modpack".to_string());
}

#[test]
fn path_guard_rejects_unsafe_paths() {
    for raw in [
        "",
        "/absolute.jar",
        "../escape.jar",
        "mods/../../escape.jar",
        "..",
        "mods\\windows.jar",
        "C:/mods/x.jar",
        "C:foo.jar",
        "mods//double.jar",
        "mods/",
        "mods/./dot.jar",
        "mods/../dotdot.jar",
    ] {
        assert!(
            validate_pack_path(raw).is_err(),
            "expected rejection: {raw:?}"
        );
    }
}

#[test]
fn path_guard_accepts_normal_relative_paths() {
    for raw in [
        "mods/foo.jar",
        "resourcepacks/pack.zip",
        "config/dir/file.cfg",
        "shaderpacks/a b.c",
    ] {
        assert!(validate_pack_path(raw).is_ok(), "expected accept: {raw:?}");
    }
}

#[test]
fn verify_sha512_roundtrip() {
    use sha2::{Digest, Sha512};
    let dir = std::env::temp_dir().join(format!(
        "sparrow-mrpack-test-{}",
        crate::domain::id::new_id("p")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("data.bin");
    std::fs::write(&file, b"pack-content").unwrap();
    let mut hasher = Sha512::new();
    hasher.update(b"pack-content");
    let expected = format!("{:x}", hasher.finalize());
    assert!(verify_sha512(&file, &expected).unwrap());
    assert!(!verify_sha512(&file, &"0".repeat(128)).unwrap());
    assert!(verify_sha512(&file, "short").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
