# BUILD.md: building Sparrow Launcher

Status: current as of 2026-11-23. Numbers measured on Arch Linux x86_64 with
cargo/rustc 1.100.0. All commands run from the repository root.

## Prerequisites

- Rust toolchain 1.85+ (`rustup` recommended; developed against 1.100.0).
- Linux: `clang`, `lld`, plus the system libraries windui needs (X11 or
  Wayland client libraries, fontconfig). Do not install packages automatically;
  use your distribution's package manager.
- Windows: MSVC build tools and the `x86_64-pc-windows-msvc` target.

## Profiles (defined in `Cargo.toml`)

Release:

```toml
opt-level = 3
lto = false
codegen-units = 4
panic = "abort"
strip = true
```

LTO is off on purpose. With any LTO setting, **every local edit re-runs
whole-program optimisation over all dependency bitcode**: measured 92 s with
fat LTO, 96 s with thin LTO at one codegen unit, and 113 s with thin LTO at 16
codegen units. With `lto = false` the same edit rebuilds in 2.5–5.2 s. The
runtime difference is not worth an ~18–40x slower edit loop, and `opt-level = 3`
already keeps the renderer fast. The stripped binary stays well under the
10 MB budget.

Dev:

```toml
[profile.dev]
opt-level = 0
incremental = true
debug = "line-tables-only"
split-debuginfo = "unpacked"

[profile.dev.package."*"]
opt-level = 1
```

Line tables are enough for backtraces; unpacked split DWARF keeps debug info
out of the executable and roughly halves debug artifacts on disk. Dependencies
at opt-level 1 are a **runtime** choice (the windui UI is unusably slow at
opt-level 0 in debug runs, not a build-speed choice). Lower it to 0 locally if
cold dev-build time matters more; do not commit that change.

`.cargo/config.toml` contains only the Linux linker selection (`clang` +
`-fuse-ld=lld`); no profile settings are hidden there.

## Fast feedback loop

```bash
scripts/fast-check.sh          # cargo check --all-targets + clippy -D warnings
cargo test --all-targets       # unit + integration tests
cargo build                    # debug binary for manual UI runs
```

`scripts/bench-build.sh` times warm `check` / debug builds and reports whether
windui was recompiled. `scripts/bench-build.sh --release` additionally times a
warm release rebuild (it touches `src/main.rs`'s mtime only; content is
unchanged).

## Release build

```bash
scripts/build-release.sh               # release build + size budget check
SPARROW_SIZE_LIMIT=10485760 scripts/build-release.sh   # 10 MiB instead of 10 MB
```

The script prints build time and the exact binary size and fails if the binary
reaches the limit.

## Measured timings

Host: 4-core Linux, shared machine. Load average varies and wall times are
noisy; the load range is given per row. "Warm" means only the local crate is
recompiled: windui and all other dependencies are cached.

Release (isolated target directories, same tree):

| Release profile | Clean build | Warm `main.rs` edit | Binary |
|---|---|---|---|
| `opt-level="z"`, `lto=true`, `cgu=1` (old) | 4m50s | 92.2 s (load 0.6–2.1) | 5,305,888 B |
| `opt-level=3`, `lto="thin"`, `cgu=1` | 6m05s (load 1.7–4.6) | 95.7 s (load 1.8–5.2) | 8,229,208 B |
| `opt-level=3`, `lto="thin"`, `cgu=16` | not timed | 112.8 s (load 3.1–4.7) | 9,274,464 B |
| **`opt-level=3`, `lto=false`, `cgu=4` (chosen)** | **4m55s** (load 2.5–5.4) | **5.15 s** (snapshot: 2.52 s; `lib.rs`: 24.8 s) | **8,682,088 B** |

Clean-build times are within noise of each other; they are dominated by
compiling 189 dependency crates. The decisive metric for daily work is the warm
edit, where the chosen profile is ~20–40x faster than any LTO variant.

The rows for the thin-LTO and one-codegen-unit variants were measured in
isolated snapshot copies with windui `features = ["wayland"]`; the current tree
enables `["wayland", "d2d"]`, which changes windui's fingerprint and slightly
changes binary size. The chosen-profile clean build and 8,682,088 B size were
measured on this tree before the final two small fixes (window minimum size and
the refresh-guard on token cleanup); the final binary is 8,689,384 B
(`docs/SIZE-REPORT.md`). Those edits do not change the profile comparison.

Dev (same tree, isolated target):

| Dev profile | Clean debug build | Warm rebuild | Debug artifacts |
|---|---|---|---|
| `incremental`, full `debug = 2` (old) | 8m30s (load ~10) | 1.97 s | 1.3 GB |
| `incremental`, `debug = "line-tables-only"`, `split-debuginfo = "unpacked"` | 9m42s (load ~7.8) | 0.73 s | 668 MB |

Clean dev builds are dominated by dependencies and host load; the tuned profile's
measured wins are the ~2.7x faster warm rebuild and ~49% smaller debug artifacts.
Changing the dev profile invalidates existing dev artifacts once: the first
`cargo check`/`cargo build` after this change recompiled the dependency tree.
After that, measured steady state in this repository is **0.33 s** for warm
`cargo check --all-targets` and **0.19 s** for warm `cargo build`, with windui
cached.

## Final verification (2026-11-23)

Clean build measured on the chosen profile just before the final two small
fixes:

```
$ scripts/build-release.sh
    Finished `release` profile [optimized] target(s) in 4m 55s
==> built in 295.7s
==> size: 8682088 bytes (8.28 MiB), limit: 10000000 bytes
OK: release binary is under the size limit
```

Warm release edit measured on the same profile:

```
$ scripts/bench-build.sh --release
==> warm cargo build --release: 5149 ms (5.15 s)
==> windui: cached (other crates recompiled: 1)
```

Final source tree, warm rebuild after the last source edit:

```
$ scripts/build-release.sh
   Compiling sparrow-launcher v0.1.0 (...)
    Finished `release` profile [optimized] target(s) in 3.17s
==> built in 3.2s
==> size: 8689384 bytes (8.29 MiB), limit: 10000000 bytes
OK: release binary is under the size limit
```

`windui` is a pinned git dependency (`a7d97bf`, v0.34.0). Cargo rebuilds it only
when the pin, its features, or the toolchain/profile changes. It is one of the
most expensive crates in the tree (~160 s at release opt-level 3). Never
`cargo clean` to "fix" a build.

## CI

`.github/workflows/ci.yml` is configured to run on Linux and Windows:
`cargo fmt --check`, `cargo check --all-targets`, `cargo test --all-targets`,
`cargo clippy --all-targets -- -D warnings`, release build, and the size check.
It has not executed: this repository has no commits or remote. The Linux steps
were run manually here; the Windows job has never run.

## Troubleshooting

- **"Blocking waiting for file lock on build directory"**: another cargo
  process (a running launcher, an example, CI) holds the lock. Wait for it; do
  not delete `target/.cargo-lock` while a build runs.
- **Linker not found**: install `lld` and `clang`, or remove the
  `[target.x86_64-unknown-linux-gnu]` section from `.cargo/config.toml` to fall
  back to the default linker.
- **`secret-tool` missing**: Microsoft sessions cannot be persisted; the UI
  reports this instead of writing plaintext. Install `libsecret`.
