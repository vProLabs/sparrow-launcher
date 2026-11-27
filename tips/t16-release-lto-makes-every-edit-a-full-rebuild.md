# t16: LTO in the release profile turns every small edit into a whole-program rebuild

**Believed:** thin LTO is "almost free" for incremental work, and raising
`codegen-units` makes it fast.

**Measured** on Sparrow (4-core Arch, cargo/rustc 1.100.0, isolated
`CARGO_TARGET_DIR`, same tree snapshot, `touch src/main.rs` between builds):

| Release profile | Clean build | Warm edit (`main.rs`) | Binary |
|---|---|---|---|
| `opt-level="z"`, `lto=true`, `cgu=1` (old) | 4m50s | 92.2 s (user 87.5 s) | 5,305,888 B |
| `opt-level=3`, `lto="thin"`, `cgu=1` | 365.7 s | 95.7 s | 8,229,208 B |
| `opt-level=3`, `lto="thin"`, `cgu=16` | not timed clean | 112.8 s (user 392 s) | 9,274,464 B |
| `opt-level=3`, `lto=false`, `cgu=4` | 378.7 s | **2.52 s** (`lib.rs`: 24.8 s) | 8,442,088 B |

**Why:** with LTO enabled the link step re-optimises bitcode from every
dependency on every local change. `codegen-units` only partitions codegen; it
cannot skip the LTO pass. With 189 dependency crates that pass costs 90–113 s
each time.

**Do differently:** if the goal is a fast edit loop, set `lto = false` in
`[profile.release]` and keep `opt-level = 3` for runtime. Verify with
`touch src/main.rs && time cargo build --release`: seconds, not minutes.

**Landmine 1:** `codegen-units` in `[profile.release]` applies to dependencies
too. `codegen-units = 1` serialises every dependency's codegen and made clean
builds slower than the old fat-LTO profile. Do not use `cgu=1` when build speed
is the goal.

**Landmine 2:** `[profile.release.package."*"] opt-level = 1` also hits
proc-macro crates. A clean build went from 6m18s (no override) to 8m00s; `syn`
alone took 127 s + 122 s. In a probe, `[profile.release.build-override]
opt-level = 0` did **not** override the wildcard package setting, `syn` still
received `-C opt-level=1`. Do not add a wildcard dep opt-level override for
build speed.

**Confidence:** MEASURED for every number. The claim that the runtime
difference is negligible is HIGH by reasoning (same opt-level), not benchmarked.
Host load was 0.6–5.7 for the decisive rows; absolute wall times are noisy, the
2.5 s vs 90+ s gap is far outside that noise.
