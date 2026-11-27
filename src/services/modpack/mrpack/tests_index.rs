use super::index::{parse_index, read_index_from_zip};
use super::tests_common::{index_bytes, write_test_zip};

#[test]
fn parses_valid_index_with_camel_case() {
    let bytes = br#"{
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "2.0",
        "name": "Pack",
        "files": [],
        "dependencies": {"minecraft": "1.20.1"}
    }"#;
    let index = parse_index(bytes).unwrap();
    assert_eq!(index.version_id, "2.0");
    assert_eq!(index.name, "Pack");
    assert!(index.summary.is_none());
}

#[test]
fn rejects_bad_format_version_and_game() {
    let bad_version = br#"{
        "formatVersion": 2, "game": "minecraft", "versionId": "v",
        "name": "n", "files": [], "dependencies": {}
    }"#;
    assert!(parse_index(bad_version).is_err());
    let bad_game = br#"{
        "formatVersion": 1, "game": "other", "versionId": "v",
        "name": "n", "files": [], "dependencies": {}
    }"#;
    assert!(parse_index(bad_game).is_err());
    assert!(parse_index(b"not json").is_err());
}

#[test]
fn reads_index_from_root_and_nested_prefix() {
    let dir = std::env::temp_dir().join(format!(
        "sparrow-mrpack-test-{}",
        crate::domain::id::new_id("p")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let root = write_test_zip(&dir, &[("modrinth.index.json", &index_bytes())]);
    let (index, prefix) = read_index_from_zip(&root).unwrap();
    assert!(prefix.is_none());
    assert_eq!(index.name, "Zip Pack");

    let nested = write_test_zip(&dir, &[("repack/modrinth.index.json", &index_bytes())]);
    let (_, prefix) = read_index_from_zip(&nested).unwrap();
    assert_eq!(prefix.as_deref(), Some("repack"));

    let missing = write_test_zip(&dir, &[("other.txt", b"x")]);
    assert!(read_index_from_zip(&missing).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn detects_server_overrides_and_extracts_client_ones() {
    use super::extract::{extract_overrides, has_server_overrides};
    let dir = std::env::temp_dir().join(format!(
        "sparrow-mrpack-test-{}",
        crate::domain::id::new_id("p")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let pack = write_test_zip(
        &dir,
        &[
            ("modrinth.index.json", &index_bytes()),
            ("overrides/config/a.cfg", b"base"),
            ("client-overrides/config/a.cfg", b"client"),
            ("client-overrides/shaders/x.zip", b"s"),
            ("server-overrides/config/s.cfg", b"server"),
            ("overrides/../evil.txt", b"evil"),
        ],
    );
    assert!(has_server_overrides(&pack, &None));
    assert!(!has_server_overrides(&pack, &Some("repack".to_string())));
    let game_dir = dir.join("game");
    let outcome = extract_overrides(&pack, None, &game_dir).unwrap();
    assert_eq!(outcome.extracted, 3);
    assert_eq!(outcome.server_entries_ignored, 1);
    assert_eq!(
        std::fs::read(game_dir.join("config/a.cfg")).unwrap(),
        b"client"
    );
    assert!(game_dir.join("shaders/x.zip").is_file());
    assert!(!game_dir.join("config/s.cfg").exists());
    assert!(!dir.join("evil.txt").exists());
    assert!(!game_dir.join("evil.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn persists_meta_with_index_copy() {
    use super::install::persist_meta;
    use super::types::PackMeta;
    let dir = std::env::temp_dir().join(format!(
        "sparrow-mrpack-test-{}",
        crate::domain::id::new_id("p")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let meta = PackMeta {
        name: "P".to_string(),
        version_id: "1".to_string(),
        minecraft_version: "1.20.1".to_string(),
        loader: "fabric".to_string(),
        loader_version: Some("0.15.0".to_string()),
    };
    let meta_dir = persist_meta(&dir, &meta, b"{}").unwrap();
    assert!(meta_dir.join("meta.json").is_file());
    assert!(meta_dir.join("modrinth.index.json").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
