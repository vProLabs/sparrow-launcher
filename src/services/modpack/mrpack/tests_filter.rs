use super::duplicates::check_duplicate_paths;
use super::filter::{classify_files, filter_client_files};
use super::hashes::select_hash;
use super::tests_common::{file_entry, test_index};
use super::types::SelectedHash;

#[test]
fn classify_filters_env_and_collects_warnings() {
    let files = vec![
        file_entry("mods/required.jar", None),
        file_entry("mods/optional.jar", Some("optional")),
        file_entry("mods/server.jar", Some("unsupported")),
    ];
    let (kept, warnings) = classify_files(&files);
    assert_eq!(kept.len(), 2);
    assert_eq!(warnings.skipped_server_only, 1);
    assert_eq!(warnings.optional_files, 1);
    assert!(kept.iter().any(|file| file.optional));
    assert!(kept.iter().any(|file| !file.optional));
    assert!(warnings.untrusted_hosts.is_empty());
}

#[test]
fn classify_keeps_entries_without_hash_for_per_file_failure() {
    let mut no_hash = file_entry("mods/nohash.jar", None);
    no_hash.hashes.clear();
    let (kept, _) = classify_files(std::slice::from_ref(&no_hash));
    assert_eq!(kept.len(), 1);
    assert!(kept[0].hash.is_none());
}

#[test]
fn classify_flags_untrusted_hosts() {
    let mut entry = file_entry("mods/x.jar", None);
    entry.downloads = vec!["https://mirror.example.com/x.jar".to_string()];
    let (_, warnings) = classify_files(std::slice::from_ref(&entry));
    assert_eq!(
        warnings.untrusted_hosts,
        vec!["mirror.example.com".to_string()]
    );
}

#[test]
fn filter_rejects_unusable_entries_but_keeps_counts() {
    let mut index = test_index();
    let mut no_hash = file_entry("mods/nohash.jar", None);
    no_hash.hashes.clear();
    let mut no_url = file_entry("mods/nourl.jar", None);
    no_url.downloads.clear();
    index.files = vec![no_hash, no_url, file_entry("mods/ok.jar", None)];
    let filtered = filter_client_files(&index).unwrap();
    assert_eq!(filtered.files.len(), 1);
    assert_eq!(filtered.rejected.len(), 2);
}

#[test]
fn filter_fails_on_invalid_path() {
    let mut index = test_index();
    index.files = vec![file_entry("../escape.jar", None)];
    assert!(filter_client_files(&index).is_err());
}

#[test]
fn unknown_env_values_warn_and_install_as_required() {
    let mut index = test_index();
    index.files = vec![file_entry("mods/x.jar", Some("maybe"))];
    let filtered = filter_client_files(&index).unwrap();
    assert_eq!(filtered.files.len(), 1);
    assert!(!filtered.files[0].optional);
    assert_eq!(filtered.warnings.len(), 1);
}

#[test]
fn duplicates_are_detected_including_disabled_suffix() {
    let files = vec![
        file_entry("mods/a.jar", None),
        file_entry("mods/a.jar", None),
    ];
    let (kept, _) = classify_files(&files);
    assert!(check_duplicate_paths(&kept).is_err());

    let files = vec![
        file_entry("mods/a.jar", None),
        file_entry("mods/a.jar.disabled", None),
    ];
    let (kept, _) = classify_files(&files);
    assert!(check_duplicate_paths(&kept).is_err());

    let files = vec![
        file_entry("mods/a.jar", None),
        file_entry("mods/b.jar", None),
    ];
    let (kept, _) = classify_files(&files);
    assert!(check_duplicate_paths(&kept).is_ok());
}

#[test]
fn hash_selection_prefers_sha512() {
    let mut hashes = std::collections::HashMap::new();
    hashes.insert("sha1".to_string(), "b".repeat(40));
    hashes.insert("sha512".to_string(), "a".repeat(128));
    assert!(matches!(
        select_hash(&hashes).unwrap(),
        SelectedHash::Sha512(_)
    ));
    hashes.remove("sha512");
    assert!(matches!(
        select_hash(&hashes).unwrap(),
        SelectedHash::Sha1(_)
    ));
    hashes.insert("sha512".to_string(), "not-a-hash".to_string());
    assert!(matches!(
        select_hash(&hashes).unwrap(),
        SelectedHash::Sha1(_)
    ));
    hashes.clear();
    assert!(select_hash(&hashes).is_err());
}
