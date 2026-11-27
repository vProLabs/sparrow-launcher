use crate::domain::errors::{AppError, AppResult};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

pub fn safe_join(base: &Path, untrusted: &Path) -> AppResult<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in untrusted.components() {
        match comp {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::InvalidInput(format!(
                    "unsafe path component in {}",
                    untrusted.display()
                )));
            }
        }
    }
    Ok(out)
}

pub fn ensure_dir(path: &Path) -> AppResult<()> {
    fs::create_dir_all(path)?;
    Ok(())
}

pub fn remove_file_if_exists(path: &Path) -> AppResult<()> {
    match fs::remove_file(path) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(AppError::Io(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_accepts_nested_relative_paths() {
        let joined = safe_join(Path::new("/base"), Path::new("a/./b/c.txt")).unwrap();
        assert_eq!(joined, Path::new("/base/a/b/c.txt"));
    }

    #[test]
    fn safe_join_rejects_parent_and_absolute_components() {
        assert!(safe_join(Path::new("/base"), Path::new("../escape")).is_err());
        assert!(safe_join(Path::new("/base"), Path::new("a/../../escape")).is_err());
        assert!(safe_join(Path::new("/base"), Path::new("/etc/passwd")).is_err());
    }

    #[test]
    fn remove_file_if_exists_is_idempotent() {
        let dir = std::env::temp_dir().join(format!(
            "sparrow-fs-test-{}",
            crate::domain::id::new_id("p")
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f");
        fs::write(&file, b"x").unwrap();
        remove_file_if_exists(&file).unwrap();
        remove_file_if_exists(&file).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
