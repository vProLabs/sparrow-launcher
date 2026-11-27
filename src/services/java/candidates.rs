use std::path::PathBuf;

/// Host JVM roots visible from inside a Flatpak sandbox. A Flatpak `/usr`
/// belongs to the runtime, which ships no JDK, so the host mounts under
/// `/run/host` are the only place system JDKs can be found. Mirrors XMCL
/// `FLATPAK_HOST_JVM_ROOTS` in `javaPaths.ts`.
#[cfg(not(target_os = "windows"))]
const FLATPAK_HOST_JVM_ROOTS: [&str; 3] = [
    "/var/run/host/usr/lib/jvm",
    "/var/run/host/usr/lib64/jvm",
    "/var/run/host/usr/java",
];

fn push_java_in_dirs(out: &mut Vec<PathBuf>, roots: &[PathBuf]) {
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for e in entries.flatten() {
            out.push(e.path().join("bin").join(java_exe_name()));
        }
    }
}

pub fn detect_java_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = std::env::var_os("JAVA_HOME") {
        let bin = PathBuf::from(p).join("bin").join(java_exe_name());
        out.push(bin);
    }
    out.push(PathBuf::from(java_exe_name()));
    #[cfg(not(target_os = "windows"))]
    {
        for p in [
            "/usr/bin/java",
            "/usr/lib/jvm/default/bin/java",
            "/usr/lib/jvm/java-21-openjdk/bin/java",
            "/usr/lib/jvm/java-17-openjdk/bin/java",
        ] {
            out.push(PathBuf::from(p));
        }
        // Distributions install each JDK under its own directory; scan them so a
        // non-default JDK (e.g. java-25-openjdk) is still found.
        let mut roots = vec![PathBuf::from("/usr/lib/jvm")];
        if std::env::var_os("FLATPAK_ID").is_some() {
            roots.extend(FLATPAK_HOST_JVM_ROOTS.iter().map(PathBuf::from));
        }
        push_java_in_dirs(&mut out, &roots);
        // SDKMAN per-user JDKs, mirroring XMCL `getJavaPathsLinuxSDK`.
        if let Some(home) = std::env::var_os("HOME") {
            push_java_in_dirs(
                &mut out,
                &[PathBuf::from(home).join(".sdkman/candidates/java")],
            );
        }
    }
    #[cfg(target_os = "windows")]
    {
        // Adoptium under every Program Files root, like XMCL `getAdoptiumJavaPaths`.
        {
            use std::collections::HashSet;
            let mut roots = HashSet::new();
            for key in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
                if let Some(v) = std::env::var_os(key) {
                    roots.insert(PathBuf::from(v).join("Eclipse Adoptium"));
                }
            }
            if roots.is_empty() {
                roots.insert(PathBuf::from(r"C:\Program Files\Eclipse Adoptium"));
            }
            push_java_in_dirs(&mut out, &roots.into_iter().collect::<Vec<_>>());
        }
        // Oracle, stock OpenJDK, and Zulu installs.
        for p in [
            r"C:\Program Files\Java",
            r"C:\Program Files\AdoptOpenJDK",
            r"C:\Program Files\Zulu",
        ] {
            let Ok(entries) = std::fs::read_dir(p) else {
                continue;
            };
            for e in entries.flatten() {
                out.push(e.path().join("bin").join("java.exe"));
            }
        }
        // Mojang launcher bundled runtimes, like XMCL `getMojangJavaPaths`:
        // runtime/<component>/windows-<arch>/<component>/bin/java.exe.
        if let Ok(components) =
            std::fs::read_dir(r"C:\Program Files (x86)\Minecraft Launcher\runtime")
        {
            for comp in components.flatten() {
                let Ok(arches) = std::fs::read_dir(comp.path()) else {
                    continue;
                };
                for arch in arches.flatten() {
                    let Ok(leaves) = std::fs::read_dir(arch.path()) else {
                        continue;
                    };
                    for leaf in leaves.flatten() {
                        out.push(leaf.path().join("bin").join("java.exe"));
                    }
                }
            }
        }
    }
    dedup_paths(out)
}

fn dedup_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for p in paths {
        let key = p.to_string_lossy().to_string();
        if seen.insert(key) {
            out.push(p);
        }
    }
    out
}

fn java_exe_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "java.exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "java"
    }
}
