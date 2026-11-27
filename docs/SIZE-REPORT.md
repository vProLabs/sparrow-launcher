# SIZE-REPORT.md: Sparrow Launcher

## Status
Final Linux x86_64 measurement for the current tree (2026-11-23). Windows
x86_64 is covered by the CI workflow but has never been built or measured here:
this repository has no commits or remote, no Windows toolchain is installed,
and no Windows host is available in this environment.

## Hard Limit
**Maximum executable size: 10 MB (10,485,760 bytes)** per target.
`scripts/build-release.sh` enforces a stricter 10,000,000-byte exclusive
budget by default so a binary cannot sit exactly on the 10 MB edge.

## Targets

| Target | Artifact | Release size (bytes) | Release size (MiB) | Limit | Result |
|---|---|---:|---:|---:|---|
| Linux x86_64 | `target/release/sparrow-launcher` | 8,689,384 | 8.29 | 10 MB | PASS |
| Windows x86_64 | `sparrow-launcher.exe` | TBD | TBD | 10 MB | NOT RUN |

## Evidence

Linux measurement (2026-11-23, Arch Linux x86_64, rustc/cargo 1.100.0):

```
$ scripts/build-release.sh
==> cargo build --release
   Compiling sparrow-launcher v0.1.0 (/home/stfulua/Documents/JAVA/vProLabs/projects/Sparrow)
    Finished `release` profile [optimized] target(s) in 3.17s
==> built in 3.2s
==> size: 8689384 bytes (8.29 MiB), limit: 10000000 bytes
OK: release binary is under the size limit

$ file target/release/sparrow-launcher
ELF 64-bit LSB pie executable, x86-64, ..., stripped
BuildID[sha1]=4994c2151c199781fbbffe66ab21f2bc03d1e2cd

$ size target/release/sparrow-launcher
   text    data     bss      dec     hex
8428077  257360    1256  8686693  848c65

$ sha256sum target/release/sparrow-launcher
eef4525ee2743c399ba6eeb60ab4c7bc1e5351e862d45e0a89bc6cf56bc4ec41
```

The 3.2 s above is a one-file source change recompiled against the already-built
dependency graph; a cached no-op rebuild takes 0.2 s, and a warm release edit
with this profile was measured at **5.15 s** (`docs/BUILD.md`, section
"Measured timings"). The stripped PIE binary above is what users receive.

Profile at measurement time (`Cargo.toml`):

- `opt-level = 3`, `lto = false`, `codegen-units = 4`, `panic = "abort"`,
  `strip = true`
- windui `a7d97bf` (v0.34.0), `default-features = false`,
  `features = ["wayland", "d2d"]`
- Linux target `x86_64-unknown-linux-gnu`, clang linker with `-fuse-ld=lld`

## Why this profile

LTO is deliberately off. With any LTO setting, every local edit re-optimises
all dependency bitcode: measured 92 s (fat LTO, one codegen unit), 96 s (thin
LTO, one unit), 113 s (thin LTO, 16 units). With `lto = false` the same warm
release edit takes 2.5–5.2 s. `opt-level = 3` is retained for renderer speed;
the runtime difference from LTO was not measurable in UI work and does not
justify an ~20–40x slower edit loop for a launcher that is rebuilt often.

The alternative thin-LTO/16-unit configuration produced **9,274,464 bytes**, so
it also had less size headroom than the chosen profile despite the slower
builds.

## Notes

- An earlier size-first baseline (`opt-level="z"`, fat LTO) measured 4,827,904
  bytes but made the software renderer visibly slower; it is not the shipping
  profile.
- The release profile is deliberately not size-minimal: the requirement is
  "under 10 MB", not "smallest possible".
- Windows adds windui's Direct2D backend and platform code; it must be measured
  on Windows. The CI workflow defines a Windows job that fails if the binary is
  missing or at/above 10,485,760 bytes, but that job has not run (no commits,
  remote, or Windows toolchain here). No claim is made about the Windows size.
