//! Shared characterization tests for metadata rules and paths.

use super::*;
use std::collections::HashMap;
use std::path::PathBuf;

fn rule(action: &str, os: Option<&str>, arch: Option<&str>) -> Rule {
    // An arch-only constraint still needs an OsRule; collapsing to None
    // when `os` was absent silently turned the rule into "match everything".
    let os = if os.is_some() || arch.is_some() {
        Some(OsRule {
            name: os.map(str::to_string),
            arch: arch.map(str::to_string),
            version: None,
        })
    } else {
        None
    };
    Rule {
        action: action.into(),
        os,
        features: None,
    }
}

fn target(os: &str) -> RuleTarget {
    RuleTarget::new(os, "x86_64")
}

#[test]
fn last_matching_rule_wins() {
    // allow everything, then deny Windows: Windows is denied.
    let deny_windows = vec![
        rule("allow", None, None),
        rule("disallow", Some("windows"), None),
    ];
    assert!(!rules_allow(&deny_windows, &target("windows")));
    assert!(rules_allow(&deny_windows, &target("linux")));

    // deny Windows first, allow everything second: Windows is allowed.
    let allow_windows = vec![
        rule("disallow", Some("windows"), None),
        rule("allow", None, None),
    ];
    assert!(rules_allow(&allow_windows, &target("windows")));
    assert!(rules_allow(&allow_windows, &target("linux")));
}

#[test]
fn non_matching_rules_default_to_deny() {
    let linux_only = vec![rule("allow", Some("linux"), None)];
    assert!(rules_allow(&linux_only, &target("linux")));
    assert!(!rules_allow(&linux_only, &target("windows")));
}

fn native(name: &str) -> Library {
    Library {
        name: name.into(),
        downloads: None,
        natives: None,
        rules: None,
        url: None,
        sha1: None,
        size: None,
    }
}

#[test]
fn modern_native_classifiers_filter_by_arch() {
    let win = target("windows");
    let arm = RuleTarget::new("windows", "aarch64");
    let x86 = RuleTarget::new("windows", "x86");
    let generic = native("org.lwjgl:lwjgl:3.3.3:natives-windows");
    let arm64 = native("org.lwjgl:lwjgl:3.3.3:natives-windows-arm64");
    let x86_lib = native("org.lwjgl:lwjgl:3.3.3:natives-windows-x86");

    assert!(generic.native_arch_matches(&win));
    assert!(!generic.native_arch_matches(&arm));
    assert!(arm64.native_arch_matches(&arm));
    assert!(!arm64.native_arch_matches(&win));
    assert!(x86_lib.native_arch_matches(&x86));
    assert!(!x86_lib.native_arch_matches(&win));

    let linux_arm = RuleTarget::new("linux", "aarch64");
    assert!(
        native("org.lwjgl:lwjgl:3.3.3:natives-linux").native_arch_matches(&linux_arm),
        "Linux metadata only ships the generic build; do not drop it"
    );
}

#[test]
fn arch_and_feature_rules_are_evaluated() {
    let x64 = vec![rule("allow", None, Some("x86_64"))];
    assert!(rules_allow(&x64, &target("linux")));
    let x86 = vec![rule("allow", None, Some("x86"))];
    assert!(!rules_allow(&x86, &target("linux")));

    let needs_resolution = vec![Rule {
        action: "allow".into(),
        os: None,
        features: Some(HashMap::from([("has_custom_resolution".into(), true)])),
    }];
    assert!(!rules_allow(&needs_resolution, &target("linux")));
    let no_resolution = vec![Rule {
        action: "allow".into(),
        os: None,
        features: Some(HashMap::from([("has_custom_resolution".into(), false)])),
    }];
    assert!(rules_allow(&no_resolution, &target("linux")));
}

#[test]
fn assets_map_to_two_character_prefix() {
    let hash = "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d";
    let path = asset_object_rel_path(hash).unwrap();
    assert_eq!(path, PathBuf::from(format!("assets/objects/aa/{hash}")));
    assert_eq!(
        asset_object_url(hash).unwrap(),
        format!("https://resources.download.minecraft.net/aa/{hash}")
    );
    assert!(asset_object_rel_path("not-a-hash").is_err());
}

#[test]
fn maven_names_become_repository_paths() {
    let path = maven_artifact_path("org.lwjgl:lwjgl:3.3.3", None).unwrap();
    assert_eq!(path, PathBuf::from("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"));
    let native = maven_artifact_path("org.lwjgl:lwjgl:3.3.3", Some("natives-linux")).unwrap();
    assert_eq!(
        native,
        PathBuf::from("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar")
    );
}

#[test]
fn fabric_style_maven_url_library_resolves_download() {
    let lib: Library = serde_json::from_str(
        r#"{
                "name":"net.fabricmc:fabric-loader:0.20.1",
                "url":"https://maven.fabricmc.net/"
            }"#,
    )
    .unwrap();
    let dl = lib.download(None).unwrap().expect("download");
    assert_eq!(
        dl.url,
        "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"
    );
    assert_eq!(
        dl.rel_path,
        PathBuf::from("net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar")
    );
    assert!(dl.sha1.is_empty(), "sidecar hash resolved at install time");
}
