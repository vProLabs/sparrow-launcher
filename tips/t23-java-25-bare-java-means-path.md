# t23: Minecraft 26.x needs Java 25, and bare `java` means PATH

What we believed: storing `java_path: "java"` in the instance and config was a
safe "use the default" that auto detection would fix up at launch.

What we ran: two vanilla launches of Test (26.3) both exited with code 1.
The game log at
`~/.local/share/sparrow-launcher/instances/<id>/logs/sparrow-game-*.log` said:

`UnsupportedClassVersionError: ... class file version 69.0 ... only recognizes up to 65.0`

Class file 69 is Java 25, 65 is Java 21. The version metadata at
`games/<install>/version.json` carries `javaVersion.majorVersion: 25`, and
`java-25-openjdk` is installed, but `spawn_launch` preferred the stored
`java_path: "java"` override over version-aware detection, and PATH resolves
to Java 21.

What actually happens: `java_override = inst.java_path.or(config)` with the
literal `"java"` bypassed `find_compatible_java` entirely. The fix treats
empty and bare `java`/`java.exe` as auto and resolves per launch from
`version.java_major()` (new `resolve_java_for_launch` in
`src/services/java/runtime.rs`, selection core in
`src/services/java/selection.rs`). Proven on this machine with a throwaway
integration probe: `resolve_java_for_launch(25, "26.3", false, Some("java"))`
returns the java-25 binary, Matched, no warning. Probe deleted after the run.

What to do differently: never store or trust a bare executable name as a
configured path. An explicit path must be validated (`inspect_java`) and
graded against the requirement; an unusable explicit path falls back to auto
with a toast, matching XMCL `getAutoOrManuallJava`. Applies to 26.1 and up
(all majorVersion 25 so far).

Confidence: MEASURED (log output, version.json, probe test, all on this host).
