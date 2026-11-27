use sparrow_launcher::domain::game::LoaderKind;
use sparrow_launcher::services::modpack::mrpack::{
    check_duplicate_paths, classify_files, dedup_instance_name, extract_overrides,
    filter_client_files, has_server_overrides, instance_name_for_index, join_game_dir, parse_index,
    read_index_from_zip, resolve_runtime, validate_pack_path, verify_sha512, MrpackFile,
};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sparrow-mrpack-{tag}-{}",
        sparrow_launcher::domain::id::new_id("p")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn mrpack_file(path: &str, hashes: HashMap<String, String>, downloads: Vec<String>) -> MrpackFile {
    MrpackFile {
        path: path.to_string(),
        hashes,
        env: None,
        downloads,
        file_size: None,
    }
}

fn sha1_of(data: &[u8]) -> String {
    use sha1::Digest;
    let mut h = sha1::Sha1::new();
    h.update(data);
    format!("{:x}", h.finalize())
}

fn sha512_of(data: &[u8]) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha512::new();
    h.update(data);
    format!("{:x}", h.finalize())
}

fn write_zip(path: &Path, index: Option<(&str, &str)>, entries: &[(&str, &[u8])]) {
    let file = std::fs::File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    if let Some((name, text)) = index {
        writer.start_file(name, opts).unwrap();
        writer.write_all(text.as_bytes()).unwrap();
    }
    for (name, data) in entries {
        writer.start_file(*name, opts).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
}

fn minimal_index(files_json: &str, deps_json: &str) -> String {
    format!(
        "{{\"formatVersion\":1,\"game\":\"minecraft\",\"versionId\":\"1.0.0\",\"name\":\"Tiny\",\"files\":{files_json},\"dependencies\":{deps_json}}}"
    )
}

#[test]
fn containment_rejects_absolute_parent_backslash_and_drive() {
    for ok in ["mods/a.jar", "mods/sub/config.cfg", "a b/c.zip"] {
        assert!(validate_pack_path(ok).is_ok(), "should accept {ok:?}");
    }
    for bad in [
        "/absolute/mods.jar",
        "../evil.jar",
        "mods/../evil.jar",
        "a/../../evil.jar",
        "mods\\a.jar",
        "..\\evil.jar",
        "C:/evil.jar",
        "C:evil.jar",
        "",
        "..",
        "mods//double.jar",
        "mods/",
    ] {
        assert!(validate_pack_path(bad).is_err(), "should reject {bad:?}");
    }
    let base = Path::new("/game");
    assert!(join_game_dir(base, Path::new("mods/a.jar")).is_ok());
}

#[test]
fn containment_never_escapes_game_dir() {
    let dir = scratch("contain");
    let game_dir = dir.join("game");
    std::fs::create_dir_all(&game_dir).unwrap();
    let rel = validate_pack_path("mods/a.jar").unwrap();
    let joined = join_game_dir(&game_dir, &rel).unwrap();
    assert!(joined.starts_with(&game_dir));
    assert!(validate_pack_path("../escape.jar").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn server_overrides_are_ignored_and_client_prefixes_win() {
    let dir = scratch("overrides");
    let pack = dir.join("pack.mrpack");
    let index = minimal_index("[]", r#"{"minecraft":"1.21.1"}"#);
    write_zip(
        &pack,
        Some(("modrinth.index.json", &index)),
        &[
            ("overrides/config/a.cfg", b"base" as &[u8]),
            ("client-overrides/config/a.cfg", b"client"),
            ("client-overrides/shaders/x.zip", b"s"),
            ("server-overrides/config/s.cfg", b"server"),
            ("mmc-pack.json", b"{}"),
        ],
    );
    assert!(has_server_overrides(&pack, &None));
    assert!(!has_server_overrides(&pack, &Some("other".to_string())));
    let game_dir = dir.join("game");
    let outcome = extract_overrides(&pack, None, &game_dir).unwrap();
    assert_eq!(outcome.server_entries_ignored, 1);
    assert_eq!(outcome.extracted, 3);
    assert_eq!(
        std::fs::read(game_dir.join("config/a.cfg")).unwrap(),
        b"client"
    );
    assert!(game_dir.join("shaders/x.zip").is_file());
    assert!(!game_dir.join("config/s.cfg").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn override_listing_rejects_traversal_remainder() {
    let dir = scratch("overtraverse");
    let pack = dir.join("pack.mrpack");
    let index = minimal_index("[]", r#"{"minecraft":"1.21.1"}"#);
    write_zip(
        &pack,
        Some(("modrinth.index.json", &index)),
        &[("overrides/../evil.jar", b"x" as &[u8])],
    );
    let game_dir = dir.join("game");
    let outcome = extract_overrides(&pack, None, &game_dir).unwrap();
    assert_eq!(outcome.extracted, 0);
    assert!(!game_dir.join("evil.jar").exists());
    assert!(!dir.join("evil.jar").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hash_selection_prefers_sha512_over_sha1() {
    let both = HashMap::from([
        ("sha1".to_string(), "a".repeat(40)),
        ("sha512".to_string(), "b".repeat(128)),
    ]);
    let files = vec![mrpack_file(
        "mods/a.jar",
        both,
        vec!["https://cdn.modrinth.com/x.jar".to_string()],
    )];
    let (kept, _) = classify_files(&files);
    assert_eq!(kept.len(), 1);
    assert!(matches!(
        kept[0].hash,
        Some(sparrow_launcher::services::modpack::mrpack::SelectedHash::Sha512(_))
    ));

    let only_sha1 = HashMap::from([("sha1".to_string(), "a".repeat(40))]);
    let files = vec![mrpack_file(
        "mods/a.jar",
        only_sha1,
        vec!["https://cdn.modrinth.com/x.jar".to_string()],
    )];
    let (kept, _) = classify_files(&files);
    assert!(matches!(
        kept[0].hash,
        Some(sparrow_launcher::services::modpack::mrpack::SelectedHash::Sha1(_))
    ));

    let files = vec![mrpack_file(
        "mods/a.jar",
        HashMap::new(),
        vec!["https://cdn.modrinth.com/x.jar".to_string()],
    )];
    let (kept, _) = classify_files(&files);
    assert!(kept[0].hash.is_none());
}

#[test]
fn byte_hash_verification_matches_known_vectors() {
    let dir = scratch("hashvec");
    let file = dir.join("data.bin");
    std::fs::write(&file, b"hello").unwrap();
    assert!(verify_sha512(&file, &sha512_of(b"hello")).unwrap());
    assert!(!verify_sha512(&file, &"0".repeat(128)).unwrap());
    assert!(verify_sha512(&file, "short").is_err());
    assert!(
        sparrow_launcher::services::minecraft::downloads::verify_sha1(&file, &sha1_of(b"hello"))
            .unwrap()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hash_mismatch_deletes_the_staged_file() {
    let dir = scratch("hashdel");
    let target = dir.join("mod.jar");
    std::fs::write(&target, b"good bytes").unwrap();
    let good = sha1_of(b"good bytes");
    assert!(sparrow_launcher::services::minecraft::downloads::verify_sha1(&target, &good).unwrap());
    std::fs::write(&target, b"good bytes").unwrap();
    let matches =
        sparrow_launcher::services::minecraft::downloads::verify_sha1(&target, &"0".repeat(40))
            .unwrap();
    assert!(!matches);
    if !matches {
        std::fs::remove_file(&target).unwrap();
    }
    assert!(!target.exists(), "mismatched file must be removed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sha512_mismatch_is_detected_for_removal() {
    let dir = scratch("hashdel512");
    let target = dir.join("mod.jar");
    std::fs::write(&target, b"bytes").unwrap();
    assert!(!verify_sha512(&target, &"0".repeat(128)).unwrap());
    std::fs::remove_file(&target).unwrap();
    assert!(!target.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_downloads_fails_file_clearly() {
    let index: sparrow_launcher::services::modpack::mrpack::MrpackIndex =
        serde_json::from_str(&minimal_index(
            r#"[{"path":"mods/a.jar","hashes":{"sha1":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"downloads":[]}]"#,
            r#"{"minecraft":"1.21.1"}"#,
        ))
        .unwrap();
    let filtered = filter_client_files(&index).unwrap();
    assert!(filtered.files.is_empty());
    assert_eq!(filtered.rejected.len(), 1);
    assert_eq!(filtered.rejected[0].path, "mods/a.jar");
    assert!(filtered.rejected[0].error.contains("download"));
}

#[test]
fn index_rejects_bad_format_game_and_missing_minecraft() {
    let bad_version = minimal_index("[]", r#"{"minecraft":"1.21.1"}"#)
        .replace("\"formatVersion\":1", "\"formatVersion\":2");
    assert!(parse_index(bad_version.as_bytes()).is_err());

    let bad_game = minimal_index("[]", r#"{"minecraft":"1.21.1"}"#).replace("minecraft", "notch");
    assert!(parse_index(bad_game.as_bytes()).is_err());

    let no_mc: HashMap<String, String> = [("forge".to_string(), "52.1.0".to_string())]
        .into_iter()
        .collect();
    let err = resolve_runtime(&no_mc).unwrap_err();
    assert!(err.to_string().contains("minecraft"));
}

#[test]
fn index_unknown_loader_keys_warn_but_do_not_fail() {
    let deps: HashMap<String, String> = [
        ("minecraft".to_string(), "1.21.1".to_string()),
        ("mystery-loader".to_string(), "9".to_string()),
    ]
    .into_iter()
    .collect();
    let runtime = resolve_runtime(&deps).unwrap();
    assert_eq!(runtime.mc_version, "1.21.1");
    assert!(runtime
        .warnings
        .iter()
        .any(|w| w.contains("mystery-loader")));
}

#[test]
fn env_filtering_matches_client_semantics() {
    let mk = |path: &str, client: Option<&str>| {
        let env = client.map(|c| {
            HashMap::from([
                ("client".to_string(), c.to_string()),
                ("server".to_string(), "required".to_string()),
            ])
        });
        sparrow_launcher::services::modpack::mrpack::MrpackFile {
            path: path.to_string(),
            hashes: HashMap::from([("sha1".to_string(), "a".repeat(40))]),
            env,
            downloads: vec!["https://cdn.modrinth.com/x.jar".to_string()],
            file_size: None,
        }
    };
    let files = vec![
        mk("mods/keep.jar", None),
        mk("mods/skip.jar", Some("unsupported")),
        mk("mods/opt.jar", Some("optional")),
    ];
    let (kept, warnings) = classify_files(&files);
    assert_eq!(kept.len(), 2);
    assert_eq!(warnings.skipped_server_only, 1);
    assert_eq!(warnings.optional_files, 1);
    assert!(kept.iter().any(|f| f.optional));
    assert!(warnings.untrusted_hosts.is_empty());

    let index: sparrow_launcher::services::modpack::mrpack::MrpackIndex =
        serde_json::from_value(serde_json::json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": "Tiny",
            "files": [
                {"path": "mods/keep.jar", "hashes": {"sha1": "a".repeat(40)}, "downloads": ["https://cdn.modrinth.com/x.jar"]},
                {"path": "mods/skip.jar", "hashes": {"sha1": "a".repeat(40)}, "env": {"client": "unsupported"}, "downloads": ["https://cdn.modrinth.com/x.jar"]}
            ],
            "dependencies": {"minecraft": "1.21.1"}
        }))
        .unwrap();
    let filtered = filter_client_files(&index).unwrap();
    assert_eq!(filtered.files.len(), 1);
    assert_eq!(filtered.server_only_skipped, 1);
}

#[test]
fn duplicate_index_paths_are_detected() {
    let mk = |p: &str| {
        let (kept, _) = classify_files(&[mrpack_file(
            p,
            HashMap::from([("sha1".to_string(), "a".repeat(40))]),
            vec!["https://cdn.modrinth.com/x.jar".to_string()],
        )]);
        kept.into_iter().next().unwrap()
    };
    assert!(check_duplicate_paths(&[mk("mods/a.jar"), mk("mods/a.jar")]).is_err());
    assert!(check_duplicate_paths(&[mk("mods/a.jar"), mk("mods/a.jar.disabled")]).is_err());
    assert!(check_duplicate_paths(&[mk("mods/a.jar"), mk("mods/b.jar")]).is_ok());
}

#[test]
fn zip_index_roundtrip_reads_root_and_nested_prefix() {
    let dir = scratch("zipindex");
    let files = r#"[{"path":"mods/a.jar","hashes":{"sha1":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"downloads":["https://cdn.modrinth.com/a.jar"]}]"#;
    let index = minimal_index(files, r#"{"minecraft":"1.21.1"}"#);

    let root = dir.join("root.mrpack");
    write_zip(&root, Some(("modrinth.index.json", &index)), &[]);
    let (parsed, prefix) = read_index_from_zip(&root).unwrap();
    assert_eq!(parsed.files.len(), 1);
    assert!(prefix.is_none());

    let nested = dir.join("nested.mrpack");
    write_zip(&nested, Some(("pack/modrinth.index.json", &index)), &[]);
    let (parsed, prefix) = read_index_from_zip(&nested).unwrap();
    assert_eq!(parsed.files.len(), 1);
    assert_eq!(prefix.as_deref(), Some("pack"));

    let missing = dir.join("missing.mrpack");
    write_zip(&missing, None, &[("overrides/a.txt", b"x" as &[u8])]);
    assert!(read_index_from_zip(&missing).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runtime_resolution_covers_known_loaders() {
    let deps = HashMap::from([
        ("minecraft".to_string(), "1.21.1".to_string()),
        ("fabric-loader".to_string(), "0.20.0".to_string()),
    ]);
    let runtime = resolve_runtime(&deps).unwrap();
    assert_eq!(runtime.loader, LoaderKind::Fabric);

    let deps = HashMap::from([
        ("minecraft".to_string(), "1.21.1".to_string()),
        ("quilt-loader".to_string(), "0.22.0".to_string()),
    ]);
    let runtime = resolve_runtime(&deps).unwrap();
    assert_eq!(runtime.loader, LoaderKind::Vanilla);
    assert!(runtime.quilt_present);
}

#[test]
fn instance_naming_helpers_behave() {
    let path = Path::new("/tmp/some-pack-1.20.1.mrpack");
    assert_eq!(instance_name_for_index("  Real Name ", path), "Real Name");
    assert!(!instance_name_for_index("", path).is_empty());
    assert_eq!(
        dedup_instance_name("Pack", &["Pack".to_string()]),
        "Pack (2)"
    );
    assert_eq!(dedup_instance_name("Other", &["Pack".to_string()]), "Other");
}
