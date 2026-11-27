use crate::domain::errors::{AppError, AppResult};
use std::process::Command;

/// Open an https URL in the user's browser.
///
/// No shell is involved on any platform: on Windows `rundll32.exe` is spawned
/// directly (not `cmd /C start`), so `&`, `|`, `^` in a URL are never parsed by
/// cmd.exe as command separators.
pub fn open_url(url: &str) -> AppResult<()> {
    if !url.starts_with("https://") {
        return Err(AppError::InvalidInput("only https:// URLs allowed".into()));
    }
    if url.len() > 2048 {
        return Err(AppError::InvalidInput("URL is too long".into()));
    }
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '<' || c == '>')
    {
        return Err(AppError::InvalidInput(
            "URL contains characters that are not allowed".into(),
        ));
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map_err(AppError::Io)?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(AppError::Io)?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(AppError::Io)?;
        Ok(())
    }
}

/// Open a local directory in the default file manager.
///
/// No shell is involved on any platform, the path is passed as a single
/// argument. A missing directory is created first so the manager always
/// has something to show. Only absolute paths are accepted, a relative
/// path would resolve against an unspecified working directory.
pub fn open_path(path: &str) -> AppResult<()> {
    if path.is_empty() || path.len() > 4096 {
        return Err(AppError::InvalidInput("path is empty or too long".into()));
    }
    if path.chars().any(|c| c.is_control()) {
        return Err(AppError::InvalidInput(
            "path contains characters that are not allowed".into(),
        ));
    }
    let dir = std::path::Path::new(path);
    if !dir.is_absolute() {
        return Err(AppError::InvalidInput("only absolute paths allowed".into()));
    }
    std::fs::create_dir_all(dir).map_err(AppError::Io)?;
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(AppError::Io)?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .spawn()
            .map_err(AppError::Io)?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(AppError::Io)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{open_path, open_url};

    #[test]
    fn rejects_unsafe_urls_without_spawning_anything() {
        assert!(open_url("http://example.com").is_err());
        assert!(open_url("file:///etc/passwd").is_err());
        assert!(open_url("https://example.com/ calc").is_err());
        assert!(open_url("https://example.com/\"quoted\"").is_err());
        assert!(open_url(&format!("https://example.com/{}", "a".repeat(3000))).is_err());
    }

    #[test]
    fn rejects_unsafe_paths_without_spawning_anything() {
        assert!(open_path("").is_err());
        assert!(open_path("relative/dir").is_err());
        assert!(open_path("/tmp/some\ndir").is_err());
    }
}
