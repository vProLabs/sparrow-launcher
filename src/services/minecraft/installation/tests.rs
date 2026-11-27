//! Extraction safety and install probe tests.

use super::*;
use crate::domain::errors::AppError;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sparrow-zip-{tag}-{}",
        crate::domain::id::new_id("p")
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn build_zip(path: &Path, entries: &[(&str, &[u8], Option<u32>)]) {
    let file = File::create(path).unwrap();
    let mut writer = ZipWriter::new(file);
    for (name, data, mode) in entries {
        let mut opts = SimpleFileOptions::default();
        if let Some(mode) = mode {
            opts = opts.unix_permissions(*mode);
        }
        if *mode == Some(0o120777) {
            // `unix_permissions` masks the file-type bits, so a readable
            // symlink entry must be added through the dedicated API.
            writer
                .add_symlink(*name, String::from_utf8_lossy(data), opts)
                .unwrap();
            continue;
        }
        writer.start_file(*name, opts).unwrap();
        use std::io::Write;
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn extracts_a_normal_archive_atomically() {
    let dir = scratch("ok");
    let zip_path = dir.join("a.zip");
    build_zip(
        &zip_path,
        &[
            ("dir/file.txt", b"hello", None),
            ("root.txt", b"world", None),
        ],
    );
    let dest = dir.join("out");
    extract_zip_safe(&zip_path, &dest).unwrap();
    assert_eq!(fs::read(dest.join("dir/file.txt")).unwrap(), b"hello");
    assert_eq!(fs::read(dest.join("root.txt")).unwrap(), b"world");
    let staging = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".extract-"))
        .count();
    assert_eq!(staging, 0, "staging directory was not cleaned up");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_parent_traversal_and_leaves_no_output() {
    let dir = scratch("slip");
    let zip_path = dir.join("evil.zip");
    build_zip(&zip_path, &[("../escape.txt", b"owned", None)]);
    let dest = dir.join("out");
    let err = extract_zip_safe(&zip_path, &dest).unwrap_err();
    assert!(matches!(err, AppError::Integrity(_)));
    assert!(!dest.exists());
    assert!(!dir.join("escape.txt").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_symlink_entries() {
    let dir = scratch("symlink");
    let zip_path = dir.join("links.zip");
    // 0o120777 = S_IFLNK | 0777
    build_zip(&zip_path, &[("link", b"/etc/passwd", Some(0o120777))]);
    let dest = dir.join("out");
    let err = extract_zip_safe(&zip_path, &dest).unwrap_err();
    assert!(matches!(err, AppError::Integrity(_)));
    assert!(!dest.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn merges_into_an_existing_destination_without_deleting_user_files() {
    let dir = scratch("merge");
    let zip_path = dir.join("a.zip");
    build_zip(&zip_path, &[("new.txt", b"new", None)]);
    let dest = dir.join("out");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("user.txt"), b"keep").unwrap();
    extract_zip_safe(&zip_path, &dest).unwrap();
    assert_eq!(fs::read(dest.join("user.txt")).unwrap(), b"keep");
    assert_eq!(fs::read(dest.join("new.txt")).unwrap(), b"new");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_install_files_reports_each_gap() {
    let root = std::env::temp_dir().join(format!(
        "sparrow-missing-{}",
        crate::domain::id::new_id("p")
    ));
    let install_dir = root.join("game");
    let assets_dir = root.join("shared-assets");
    // Missing install folder short-circuits with a single reason.
    assert_eq!(missing_install_files(&install_dir, &assets_dir).len(), 1);
    std::fs::create_dir_all(&install_dir).unwrap();
    std::fs::create_dir_all(&assets_dir).unwrap();
    // Empty install dir: client, metadata, natives missing; assets present.
    let missing = missing_install_files(&install_dir, &assets_dir);
    assert!(missing.iter().any(|m| m.contains("client.jar")));
    assert!(missing.iter().any(|m| m.contains("metadata")));
    assert!(missing.iter().any(|m| m.contains("natives")));
    // Complete layout reports no gaps.
    std::fs::write(install_dir.join("client.jar"), b"x").unwrap();
    std::fs::write(install_dir.join("version.json"), b"{}").unwrap();
    std::fs::create_dir_all(install_dir.join("natives")).unwrap();
    assert!(missing_install_files(&install_dir, &assets_dir).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
