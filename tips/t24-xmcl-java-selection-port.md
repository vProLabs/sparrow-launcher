# t24: XMCL Java selection port (forward compat from 16, Forge 17 pin)

What we believed: exact-or-newer matching in `find_compatible_java` was close
enough to XMCL.

What we checked: fetched XMCL master sources
(`xmcl-runtime-api/src/util/java.ts`, `xmcl-runtime/java/javaPaths.ts`,
`xmcl-keystone-ui/src/composables/instanceJava*.ts`). The real rules:

- Requirements at or above 16 are forward compatible (`match: major >= req`).
  Below 16 they stay exact. Rationale in their comment: Mojang accepts any
  newer JDK from the 16 cleanup on, while Java 8 internals were removed in 9.
- Forge on 1.18, 1.19, and 1.20.x (x <= 4) with requirement 17 is pinned to
  exactly 17 (Forge bytecode tooling breaks on newer).
- Auto selection uses only fully matched JDKs and prefers smallest major,
  deprioritizing OpenJ9. An explicit user path is honored only when matched;
  merely tolerable picks launch with a warning; incompatible ones are
  blocked. An unusable explicit path falls back to auto.
- Detection covers SDKMAN, Flatpak host roots (`/var/run/host/usr/lib/jvm`
  and friends), Adoptium under every Program Files root, Oracle, Zulu, and
  the Mojang launcher bundled runtime.

What we did: ported that core to `src/services/java/selection.rs`
(preference + buckets + Forge pin) and extended `candidates.rs` with the
missing roots. `runtime.rs` keeps `find_compatible_java` (strict, same
signature for Settings and the Forge installer) and adds
`resolve_java_for_launch` used by `process.rs`. Per-instance auto falls out:
empty or bare `java` resolves fresh every launch from version metadata.

What to do differently: when mirroring XMCL, port the threshold and the pin,
not just match-or-newer. The legacy `okay` bucket (8 tolerates 9-11) matters
for grading manual picks on old versions.

Confidence: HIGH (read from XMCL master, port unit tested; 6 selection tests
green, full suite 130 + 21 + 16 green, clippy clean).
