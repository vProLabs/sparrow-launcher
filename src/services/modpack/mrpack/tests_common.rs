use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::types::{MrpackFile, MrpackIndex};

pub(crate) fn test_dependencies() -> HashMap<String, String> {
    let mut deps = HashMap::new();
    deps.insert("minecraft".to_string(), "1.20.1".to_string());
    deps.insert("fabric-loader".to_string(), "0.15.0".to_string());
    deps
}

pub(crate) fn test_index() -> MrpackIndex {
    serde_json::from_value(serde_json::json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "1.2.3",
        "name": "Test Pack",
        "summary": "summary",
        "files": [],
        "dependencies": test_dependencies()
    }))
    .unwrap()
}

pub(crate) fn file_entry(path: &str, client: Option<&str>) -> MrpackFile {
    let env = client.map(|value| {
        let mut env = HashMap::new();
        env.insert("client".to_string(), value.to_string());
        env.insert("server".to_string(), "required".to_string());
        env
    });
    let mut hashes = HashMap::new();
    hashes.insert("sha512".to_string(), "a".repeat(128));
    hashes.insert("sha1".to_string(), "b".repeat(40));
    MrpackFile {
        path: path.to_string(),
        hashes,
        env,
        downloads: vec!["https://cdn.modrinth.com/x.jar".to_string()],
        file_size: Some(8),
    }
}

pub(crate) fn write_test_zip(dir: &Path, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join(format!("pack-{}.mrpack", crate::domain::id::new_id("p")));
    let file = std::fs::File::create(&path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    for (name, data) in entries {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
    path
}

pub(crate) fn index_bytes() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "1.0",
        "name": "Zip Pack",
        "files": [],
        "dependencies": {"minecraft": "1.20.1"}
    }))
    .unwrap()
}
