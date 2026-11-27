//! XMCL-style Java version preference and selection.
//!
//! Port of the selection core in XMCL `xmcl-runtime-api/src/util/java.ts`
//! (`getVersionPreference` and `selectJavaByPreference`). Requirements at or
//! above [`FORWARD_COMPAT_THRESHOLD`] accept any newer major, older ones stay
//! exact, Forge on 1.18 through 1.20.4 is pinned to 17, and an explicit user
//! path is honored only when it fully matches.

use super::JavaRuntime;

/// First JDK with the modular cleanup Minecraft 1.17+ targets. Mojang accepts
/// any newer JDK from here on, so these requirements are forward compatible.
/// Java 8 stays exact: legacy game versions depend on internals removed in 9.
pub const FORWARD_COMPAT_THRESHOLD: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaCompatibleState {
    Matched,
    MayIncompatible,
    VeryLikelyIncompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreferenceKind {
    Exact(u32),
    Forward(u32),
    Range { min: u32, max: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionPreference {
    pub requirement: String,
    kind: PreferenceKind,
}

impl VersionPreference {
    fn exact(v: u32) -> Self {
        Self {
            requirement: format!("={v}"),
            kind: PreferenceKind::Exact(v),
        }
    }

    fn forward(v: u32) -> Self {
        Self {
            requirement: format!(">={v}"),
            kind: PreferenceKind::Forward(v),
        }
    }

    pub fn matches(&self, major: u32) -> bool {
        match self.kind {
            PreferenceKind::Exact(v) => major == v,
            PreferenceKind::Forward(v) => major >= v,
            PreferenceKind::Range { min, max } => major >= min && major <= max,
        }
    }

    /// Tolerable but not ideal. Modern requirements accept anything (XMCL
    /// flags a manual pick and still launches); legacy Java 8 tolerates 9-11.
    pub fn okay(&self, major: u32) -> bool {
        match self.kind {
            PreferenceKind::Exact(v) if v < FORWARD_COMPAT_THRESHOLD => (8..=11).contains(&major),
            _ => true,
        }
    }
}

fn parse_mc_version(mc: &str) -> Option<(u32, u32, u32)> {
    let mut parts = mc.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// Forge bundles bytecode tooling tied to a JDK generation: 1.18 through
/// 1.20.4 must stay on exactly 17 unless version metadata says otherwise.
fn forge_pinned(mc_version: Option<&str>, forge: bool, required: u32) -> bool {
    if !forge || required != 17 {
        return false;
    }
    match mc_version.and_then(parse_mc_version) {
        Some((1, 18, _)) | Some((1, 19, _)) => true,
        Some((1, 20, patch)) => patch <= 4,
        _ => false,
    }
}

pub fn preference_for(required: u32, mc_version: Option<&str>, forge: bool) -> VersionPreference {
    if forge_pinned(mc_version, forge, required) {
        return VersionPreference::exact(17);
    }
    if required >= FORWARD_COMPAT_THRESHOLD {
        return VersionPreference::forward(required);
    }
    if let Some(text) = mc_version {
        if let Some((1, minor, _)) = parse_mc_version(text) {
            if minor < 13 {
                return VersionPreference::exact(8);
            }
            if minor < 17 {
                return VersionPreference {
                    requirement: ">=8,<=16".into(),
                    kind: PreferenceKind::Range { min: 8, max: 16 },
                };
            }
        }
    }
    VersionPreference::exact(required)
}

fn is_openj9(path: &std::path::Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .contains("openj9")
}

/// Bucket valid runtimes into matched, tolerable, and bad, mirroring XMCL.
/// The explicit path wins only when it fully matches. Among matches the
/// smallest major wins and OpenJ9 sorts last (HotSpot is the baseline).
pub fn select_by_preference<'a>(
    runtimes: &'a [JavaRuntime],
    pref: &VersionPreference,
    preferred_path: Option<&str>,
) -> Option<(&'a JavaRuntime, JavaCompatibleState)> {
    let mut matched: Vec<&JavaRuntime> = Vec::new();
    let mut fine: Vec<&JavaRuntime> = Vec::new();
    let mut bad: Vec<&JavaRuntime> = Vec::new();
    for rt in runtimes {
        let Some(major) = rt.major_version else {
            continue;
        };
        if pref.matches(major) {
            matched.push(rt);
        } else if pref.okay(major) {
            fine.push(rt);
        } else {
            bad.push(rt);
        }
    }
    if !matched.is_empty() {
        if let Some(want) = preferred_path {
            if let Some(hit) = matched.iter().find(|r| r.path.to_string_lossy() == want) {
                return Some((hit, JavaCompatibleState::Matched));
            }
        }
        matched.sort_by_key(|r| {
            (
                r.major_version.unwrap_or(u32::MAX),
                is_openj9(&r.path) as u8,
                r.path.as_os_str().len(),
            )
        });
        return Some((matched[0], JavaCompatibleState::Matched));
    }
    if !fine.is_empty() {
        return Some((fine[0], JavaCompatibleState::MayIncompatible));
    }
    if !bad.is_empty() {
        return Some((bad[0], JavaCompatibleState::VeryLikelyIncompatible));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn rt(major: Option<u32>, path: &str) -> JavaRuntime {
        JavaRuntime {
            path: PathBuf::from(path),
            major_version: major,
            version_line: String::new(),
        }
    }

    #[test]
    fn modern_requirements_are_forward_compatible() {
        let pref = preference_for(25, Some("26.3"), false);
        assert_eq!(pref.requirement, ">=25");
        assert!(pref.matches(25) && pref.matches(26) && !pref.matches(21));
    }

    #[test]
    fn legacy_versions_stay_exact_with_narrow_tolerance() {
        let pref = preference_for(8, Some("1.12.2"), false);
        assert!(pref.matches(8) && !pref.matches(11));
        assert!(pref.okay(11) && !pref.okay(16));
        let mid = preference_for(8, Some("1.16.5"), false);
        assert!(mid.matches(8) && mid.matches(16) && !mid.matches(17));
    }

    #[test]
    fn forge_generation_pins_to_17() {
        let pinned = preference_for(17, Some("1.20.1"), true);
        assert!(pinned.matches(17) && !pinned.matches(21));
        let later = preference_for(17, Some("1.20.5"), true);
        assert!(later.matches(21));
        let other = preference_for(21, Some("1.19.2"), true);
        assert!(other.matches(21));
    }

    #[test]
    fn preferred_path_wins_only_when_matched() {
        let all = vec![
            rt(Some(21), "/jvm/21/bin/java"),
            rt(Some(25), "/jvm/25/bin/java"),
        ];
        let pref = preference_for(25, Some("26.3"), false);
        let (hit, state) = select_by_preference(&all, &pref, Some("/jvm/21/bin/java")).unwrap();
        assert_eq!(hit.major_version, Some(25));
        assert_eq!(state, JavaCompatibleState::Matched);
    }

    #[test]
    fn smallest_match_wins_and_openj9_sorts_last() {
        let all = vec![
            rt(Some(25), "/jvm/openj9-25/bin/java"),
            rt(Some(26), "/jvm/26/bin/java"),
            rt(Some(25), "/jvm/25/bin/java"),
        ];
        let pref = preference_for(25, Some("26.3"), false);
        let (hit, _) = select_by_preference(&all, &pref, None).unwrap();
        assert_eq!(hit.path, PathBuf::from("/jvm/25/bin/java"));
    }

    #[test]
    fn empty_and_bad_buckets_report_correctly() {
        let pref = preference_for(25, Some("26.3"), false);
        assert!(select_by_preference(&[], &pref, None).is_none());
        let all = vec![rt(Some(8), "/jvm/8/bin/java")];
        let legacy = preference_for(8, Some("1.12.2"), false);
        let (_, state) = select_by_preference(&all, &legacy, None).unwrap();
        assert_eq!(state, JavaCompatibleState::Matched);
        let (_, state) = select_by_preference(&all, &pref, None).unwrap();
        assert_eq!(state, JavaCompatibleState::MayIncompatible);
        let modern = vec![rt(Some(16), "/jvm/16/bin/java")];
        let (_, state) = select_by_preference(&modern, &legacy, None).unwrap();
        assert_eq!(state, JavaCompatibleState::VeryLikelyIncompatible);
    }
}
