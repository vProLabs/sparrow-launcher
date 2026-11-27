use super::candidates::detect_java_candidates;
use super::selection::{self, JavaCompatibleState};
use super::JavaRuntime;
use crate::domain::errors::{AppError, AppResult};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn inspect_java(path: &Path) -> AppResult<JavaRuntime> {
    let out = run_java_version(path, std::time::Duration::from_secs(10))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let text = if !stderr.trim().is_empty() {
        stderr.to_string()
    } else {
        stdout.to_string()
    };
    if !out.status.success() {
        return Err(AppError::Launch(format!(
            "java -version failed for {}: {}",
            path.display(),
            text.lines().next().unwrap_or("unknown error")
        )));
    }
    let version_line = text.lines().next().unwrap_or("").trim().to_string();
    let major_version = parse_major_version(&text);
    Ok(JavaRuntime {
        path: path.to_path_buf(),
        major_version,
        version_line,
    })
}

/// Run `java -version` with a hard timeout so a hung binary cannot freeze the
/// caller (Java detection runs on a worker thread, but must still terminate).
fn run_java_version(path: &Path, timeout: std::time::Duration) -> AppResult<std::process::Output> {
    use std::process::Stdio;
    let mut child = Command::new(path)
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| AppError::Launch(format!("failed to run {}: {e}", path.display())))?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(AppError::Launch(format!(
                    "java -version timed out for {}",
                    path.display()
                )));
            }
            Err(e) => return Err(AppError::Launch(format!("wait failed: {e}"))),
        }
    }
    child
        .wait_with_output()
        .map_err(|e| AppError::Launch(format!("read output failed: {e}")))
}

/// Resolve a candidate to a real file. A bare `java` name is a PATH lookup, not
/// a relative file: `Path::exists()` would only check the current directory and
/// silently skip the java the user expects, or worse, execute `./java`.
fn resolve_candidate(cand: &Path) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH");
    resolve_candidate_in(cand, path_var.as_deref())
}

pub(crate) fn resolve_candidate_in(
    cand: &Path,
    path_var: Option<&std::ffi::OsStr>,
) -> Option<PathBuf> {
    if cand.is_absolute() || cand.components().count() != 1 {
        return cand.is_file().then(|| cand.to_path_buf());
    }
    let path_var = path_var?;
    std::env::split_paths(path_var)
        .map(|dir| dir.join(cand))
        .find(|p| p.is_file())
}

/// Bare executable names mean "whatever is on PATH", not a user choice.
/// Callers treat these as auto so version-aware detection picks a JDK that
/// can actually run the game (26.x needs Java 25, PATH may give 21).
pub fn is_auto_java_path(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower == "java" || lower == "java.exe"
}

fn detect_all_runtimes() -> Vec<JavaRuntime> {
    let mut out = Vec::new();
    for cand in detect_java_candidates() {
        let Some(path) = resolve_candidate(&cand) else {
            continue;
        };
        if out.iter().any(|r: &JavaRuntime| r.path == path) {
            continue;
        }
        if let Ok(rt) = inspect_java(&path) {
            if rt.major_version.is_some() {
                out.push(rt);
            }
        }
    }
    out
}

pub fn find_compatible_java(required_major: u32) -> AppResult<JavaRuntime> {
    let pref = selection::preference_for(required_major, None, false);
    match selection::select_by_preference(&detect_all_runtimes(), &pref, None) {
        Some((rt, JavaCompatibleState::Matched)) => Ok(rt.clone()),
        _ => Err(AppError::Launch(format!(
            "no Java {} found; install a matching JDK or set the path in Settings",
            pref.requirement
        ))),
    }
}

/// Resolve the Java for one launch, mirroring XMCL `getAutoOrManuallJava`:
/// empty or bare-name paths mean auto, an explicit path is validated and
/// graded, and an unusable explicit path falls back to auto instead of
/// failing. Returns the runtime, its grade, and an optional UI warning.
pub fn resolve_java_for_launch(
    required_major: u32,
    mc_version: &str,
    forge_loader: bool,
    explicit_path: Option<String>,
) -> AppResult<(JavaRuntime, JavaCompatibleState, Option<String>)> {
    let pref = selection::preference_for(required_major, Some(mc_version), forge_loader);
    let runtimes = detect_all_runtimes();
    let auto_matched = || {
        selection::select_by_preference(&runtimes, &pref, None)
            .filter(|(_, s)| matches!(s, JavaCompatibleState::Matched))
    };
    let cleaned = explicit_path
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty() && !is_auto_java_path(p));
    if let Some(raw) = cleaned {
        if let Some(resolved) = resolve_candidate(Path::new(&raw)) {
            if let Ok(rt) = inspect_java(&resolved) {
                if let Some(major) = rt.major_version {
                    if pref.matches(major) {
                        return Ok((rt, JavaCompatibleState::Matched, None));
                    }
                    if pref.okay(major) {
                        return Ok((
                            rt,
                            JavaCompatibleState::MayIncompatible,
                            Some(format!(
                                "Java {major} at {} may not run Minecraft {mc_version} (needs Java {}).",
                                resolved.display(),
                                pref.requirement
                            )),
                        ));
                    }
                    return Err(AppError::Launch(format!(
                        "Java at {} is major {major}, but Minecraft {mc_version} needs Java {}. Pick a compatible JDK or clear the override to auto-detect.",
                        resolved.display(),
                        pref.requirement
                    )));
                }
            }
        }
        if let Some((rt, _)) = auto_matched() {
            return Ok((
                rt.clone(),
                JavaCompatibleState::Matched,
                Some(format!(
                    "Configured Java {raw} is unusable; using auto-detected {} instead.",
                    rt.path.display()
                )),
            ));
        }
    }
    match auto_matched() {
        Some((rt, _)) => Ok((rt.clone(), JavaCompatibleState::Matched, None)),
        None => {
            let newest = runtimes
                .iter()
                .filter_map(|r| r.major_version)
                .max()
                .map(|m| format!("newest installed is major {m}; "))
                .unwrap_or_default();
            Err(AppError::Launch(format!(
                "no Java {} found for Minecraft {mc_version} ({newest}install a matching JDK or set the path in Settings)",
                pref.requirement
            )))
        }
    }
}

pub fn parse_major_version(text: &str) -> Option<u32> {
    // Handles: version "21.0.1", version "1.8.0_392", openjdk 21 ...
    for token in text.split(|c: char| !c.is_ascii_digit() && c != '.' && c != '"') {
        let t = token.trim_matches('"');
        if t.is_empty() {
            continue;
        }
        if let Some((a, rest)) = t.split_once('.') {
            if let Ok(first) = a.parse::<u32>() {
                if first == 1 {
                    if let Some((b, _)) = rest.split_once('.') {
                        if let Ok(old) = b.parse::<u32>() {
                            return Some(old);
                        }
                    }
                } else {
                    return Some(first);
                }
            }
        } else if let Ok(n) = t.parse::<u32>() {
            if n >= 8 {
                return Some(n);
            }
        }
    }
    None
}
