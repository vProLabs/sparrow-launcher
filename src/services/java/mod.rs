//! Java detection and compatibility.

use std::path::PathBuf;

pub mod candidates;
pub mod runtime;
pub mod selection;

pub use candidates::detect_java_candidates;
pub use runtime::{
    find_compatible_java, inspect_java, is_auto_java_path, parse_major_version,
    resolve_java_for_launch,
};
pub use selection::{preference_for, select_by_preference, JavaCompatibleState};

#[derive(Debug, Clone)]
pub struct JavaRuntime {
    pub path: PathBuf,
    pub major_version: Option<u32>,
    pub version_line: String,
}

#[cfg(test)]
mod tests {
    use crate::services::java::runtime::{parse_major_version, resolve_candidate_in};
    use std::ffi::OsStr;
    use std::path::Path;
    #[test]
    fn parses_modern() {
        assert_eq!(parse_major_version("openjdk version \"21.0.1\""), Some(21));
    }
    #[test]
    fn parses_old() {
        assert_eq!(parse_major_version("java version \"1.8.0_392\""), Some(8));
    }

    #[test]
    fn bare_name_resolves_through_path_not_cwd() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-java-path-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("java");
        std::fs::write(&fake, b"#!/bin/sh\nexit 0\n").unwrap();

        let found = resolve_candidate_in(Path::new("java"), Some(OsStr::new(&dir)));
        assert_eq!(found, Some(fake.clone()));

        // Absolute candidates are used only if they are an existing file.
        assert_eq!(resolve_candidate_in(&fake, None), Some(fake.clone()));
        assert_eq!(resolve_candidate_in(&dir.join("missing-java"), None), None);
        // A bare name never falls back to the current directory.
        assert_eq!(
            resolve_candidate_in(
                Path::new("java"),
                Some(OsStr::new("/nonexistent-sparrow-dir"))
            ),
            None
        );

        let _ = std::fs::remove_file(&fake);
        let _ = std::fs::remove_dir(&dir);
    }
}
