# PROJECT.md: Sparrow Launcher

> Single source of truth for requirements and delivery status.
> Last updated: 2026-11-23.

## 1. Project Description

Sparrow Launcher is a lightweight, native Minecraft Java Edition launcher
written in Rust. `windui` is the only GUI framework. Targets: Windows x86_64
and Linux x86_64. It migrates the visual identity and feature set of the legacy
private Python Sparrow launcher (`itsiataato/sparrow-launcher`, audited at
`5f1e7ba0`, read-only) onto a new architecture with a pure black-and-white
look, native skin rendering, and tested security/persistence.

## 2. Core Requirements (Non-negotiable)

| # | Requirement | Status | Acceptance criteria | Evidence |
|---:|---|---|---|---|
| 1 | Rust implementation | DONE | `cargo build --release` produces a Rust binary; no Python runtime. | `target/release/sparrow-launcher` |
| 2 | Native windui GUI | DONE | UI uses windui only; no other GUI framework in `Cargo.toml`. | `Cargo.toml` (windui `a7d97bf`, only UI dep) |
| 3 | Windows + Linux support | PARTIAL | CI workflow defines both jobs; Linux build/runtime verified; Windows never compiled or run here (no toolchain or Windows host). | `.github/workflows/ci.yml` (not executed: repo has no commits/remote); Windows runtime **not run** |
| 4 | Microsoft auth for eligible accounts | DONE | Device code → XBL → XSTS → Minecraft → entitlement → profile; no password collection. | Live probe issued a device code (`tips/t08`); full sign-in **not run** (no test account) |
| 5 | Local/offline profiles, clearly limited | DONE | Labelled `LOCAL` in the header badge and `Cracked` in the account list; no entitlement claims; Steve/default skin. | `accounts.rs`, requirements 100% |
| 6 | Minecraft release management | DONE | Manifest fetched/parsed; releases selectable; tolerant metadata. | `metadata.rs`, `versions.rs`, integration tests |
| 7 | Installation and version management | DONE | Libs/assets/client/natives downloaded, verified, atomic. | `installation.rs`; real 1.21.1 install E2E (result in final report) |
| 8 | Multiple independent instances | DONE | Stable ids; per-instance game dir; create/duplicate/remove. | `manage_instances.rs`, `state.rs` |
| 9 | Persistent account/instance data | DONE | Schema-versioned, atomic, transactional five-file save, corrupt quarantine. | `persistence/`, `state.rs` rollback test |
| 10 | Recent launch history | DONE | Home shows top 3 played + 3 recent successful; persists. | `home.rs`, `state.rs` tests |
| 11 | Lightweight responsive UI | DONE | Non-blocking IO; no unrelated repaints; measured. | `tips/t09` (0 full frames per toast), `tips/t11`, skin 0.79–0.81 ms/render |
| 12 | Secure network communications | DONE | HTTPS-only clients; TLS verification; SHA-1/size checks. | `downloads.rs`, `versions.rs`, `authentication/mod.rs`, tests |
| 13 | Proper error handling | DONE | Typed `AppError`; user-visible failures; no panic-as-flow. | `error.rs`; toast paths in UI |
| 14 | Comprehensive automated testing | DONE | Unit + integration suites pass; fmt/clippy clean. | 72 unit + 21 integration, 0 failed; clippy `-D warnings` clean |
| 15 | Release executable < 10 MB | PARTIAL | Measured Windows/Linux release bytes below limit. | Linux PASS (`docs/SIZE-REPORT.md`); Windows **NOT RUN** |
| 16 | No unnecessary dependencies | DONE | 8 direct deps, justified and minimized. | `docs/DEPENDENCY-AUDIT.md`, `Cargo.toml` |
| 17 | No unnecessary background processes | DONE | Workers only for user actions/startup restore; no idle polling. | `main.rs`, `auth_guard.rs` |
| 18 | No bundled Java runtime | DONE | Java detected/configured externally. | `services/java/`; no Java in `assets/` or build |
| 19 | No Electron/webviews/browser GUI | DONE | Native windui only; 3D skin is a software rasterizer. | `skin3d.rs`, `Cargo.toml` |
| 20 | No fake functionality/placeholders | DONE | Every visible action wired or absent. | UI review; no stub handlers in `src/ui/` |

## 3. Platform Requirements

- **Windows x86_64:** native window, resizing, browser launch (`rundll32`),
  DPAPI token storage, process launch. All code paths compile; **runtime not
  verified** on Windows hardware.
- **Linux x86_64:** X11 and Wayland sessions. windui is built with its native
  Wayland backend (`features=["wayland"]`); X11 sessions work through the
  windui default backend. Wayland-native limitations of windui still apply and
  are documented in `docs/ARCHITECTURE.md`.
- **Windows renderer:** the `d2d` feature is enabled so Windows uses windui's
  Direct2D path (its intended backend) instead of the GDI fallback. The gate is
  `all(windows, feature="d2d")`, so Linux builds are unaffected.
- **System deps:** clang/lld for building; X11/Wayland client libs,
  fontconfig, and `secret-tool` (libsecret) at runtime. Missing `secret-tool`
  is reported instead of writing a plaintext token.

## 4. GUI Requirements (windui)

- Single framework: windui pinned to `a7d97bf` (v0.34.0).
- Pure black/white theme with a small set of grey roles for hierarchy
  (`Role::Bg`, `Text`, `TextMuted`, `TextSubtle`, `TextDisabled`, `Divider`).
- Legacy `SPARROW` header and sparrow icon preserved from the Python launcher.
- Fixed top navigation: `HOME / INSTANCES / ACCOUNTS / SETTINGS`; header chip
  shows the active account and an `Accounts` button.
- Home, Instances and Accounts content always renders (the old "only tabs, no
  content" defect is fixed by the keyed `Element::switcher` layout).
- Keyboard focus, semantic buttons and labels; page-level updates are keyed so
  progress ticks and toasts do not rebuild whole pages.

## 5. Home Page Specification

- `TOP PLAYED`: up to three instances ordered by play count; `RECENTLY PLAYED`:
  up to three successful launches, newest first, with a Play action.
- Nothing else on Home: no sign-in form, no registration, no extra panels.
- Right column: 3D player skin, rendered natively from the cached 64×64 (or
  HD 128/256/512 square) skin atlas. The reference behaviour is XMCL's
  `skinview3d`, but the implementation is a Rust software renderer because a
  WebGL/webview integration would violate the Rust+windui requirement.
- Home scrolls when the window is too short for all six rows; at the default
  980×640 the third recent launch is reached by scrolling.
- Signed-out or local account: `SKIN` panel shows the labelled account and a
  default skin; never implies Microsoft authentication.

## 6. Game Installs (reached from Instances)

- The old top-level Games tab is removed. `Game Installs` opens the installs
  page from Instances (parent tab stays highlighted).
- Fetches the Mojang version manifest, lists releases, installs a selected
  version with real progress and per-file errors; existing files are reused.
- No download starts without an explicit install action.

## 7. Manage Instances Specification

- Page title and prominent `Create Instance`; empty state offers
  `Create Instance` and `Game Installs`.
- Rows show name, version, last launch, installed/launching status and
  `Play / Duplicate / Remove`.
- Play is gated on a completed install and a compatible Java; errors are
  actionable toasts. Remove only removes launcher metadata, never world data.
- One instance cannot be launched twice concurrently.

## 8. Authentication Specification

- Device-code flow (`microsoft.com/link`) with the user's system browser.
- Chain: MS OAuth → Xbox Live → XSTS → Minecraft Services → entitlement →
  profile → skin. XUID and entitlement are stored for display/launch.
- **Client ID:** ships with Prism Launcher's public desktop client ID
  `c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb` so sign-in works with no setup, as
  required. It is borrowed, not Sparrow-owned; it may be rate-limited or
  revoked and heavy use affects Prism. Override: Settings or
  `SPARROW_MS_CLIENT_ID`.
- **Security:** no password fields, no client secret, no token logging, no
  disabled TLS validation, no entitlement bypass. Refresh tokens only in the
  OS keyring; a failed keyring delete leaves a persisted marker and is retried
  on the next start (skipped if the account was since re-added).
- Local profiles are labelled `LOCAL` in the header chip and `Cracked` in the
  account list, and never claim authentication. The Accounts page itself is
  fixed; its saved-account list scrolls internally when it exceeds the card.

## 9. Installation Architecture

- Manifest/version metadata from Mojang; libraries, natives, assets, client jar
  resolved per metadata rules (modern native classifiers supported).
- HTTPS-only requests with explicit connect/response/read timeouts and size
  caps; redirects bounded; `.part` files are unique, age-gated and reclaimed
  only when provably ours.
- SHA-1 verified when metadata provides it; mismatches rejected.
- ZIP extraction staged, rejects traversal/symlinks/bombs, merges without
  deleting user files.
- Assets/libraries are stored inside each install directory. Cross-install
  hardlink/cache sharing is not implemented (see Limitations).

## 10. Java Runtime Handling

- Detects Java candidates, runs a bounded `java -version` probe off the UI
  thread, accepts `major >= required`, prefers the lowest compatible.
- Bare `java`/`java.exe` resolves via `PATH`, never the current directory.
- Custom path configurable; missing/incompatible versions produce explicit
  messages. No bundled runtime and no automatic installation.

## 11. Game Launching

- Structured `Command` args, no shell; paths with spaces supported.
- Java, classpath, natives dir, asset index, game dir, OS rules, account
  placeholders (access token, UUID, username) and JVM args from metadata.
- Per-account refresh is single-flight and bounded; rotated tokens are
  persisted; a store failure surfaces a warning instead of a silent failure.
- Launch success is reported only after the process spawns; `LaunchStarted` is
  persisted immediately and finalized on exit; duplicate exits are no-ops.
- Tokens are not written to launcher logs. The access token necessarily appears
  in the Java argv (S-01 in `docs/SECURITY-REVIEW.md`).

## 12. Skins and Profiles

- Microsoft skins cached under the app data dir, downloaded only from
  `https://textures.minecraft.net/`, size-capped and decoded with limits.
- Native rasterizer: box-filtered sampling, exact atlas spans, 240×320 default
  render (≈0.8 ms), cached by path+mtime+size and reused as an `Image` so
  windui does not re-upload every build.
- Legacy 64×32 skins are converted to the modern atlas; square 64/128/256/512
  atlases accepted; other sizes rejected.
- No skin: safe default. Local profiles never borrow another account's skin.

## 13. User Data and Storage

- Platform app data dirs (`persistence/paths.rs`); separate config, logs,
  skins, game installs, instance dirs and secure credentials.
- Atomic JSON writes; schema probe refuses newer schemas; corrupt files are
  quarantined; dangling references repaired on load.
- Multi-file save is transactional: previous bytes are snapshotted, written
  referent-first, rolled back on any failure; config last.
- Instance removal does not delete world data. **Legacy Python migration is not
  implemented** (see Limitations).

## 14. Performance and Threading

- UI thread never performs network, keyring, install, hashing, extraction or
  Java probing; those run on workers and report through `App::channel`.
- Page switchers key on derived page data (`HomeKey`, `InstancesKey`,
  `AccountsKey`, `SettingsKey`), never on the global event counter; mutable text
  is bound with `label_signal`.
- Measured (tips/t09): 10 Play clicks on a missing install went from 27 full
  frames / 1772 ms to 0 full frames / 91 partial frames at 0.10–0.14 ms, and
  186 → 3 CPU ticks. Page-switch mean 87.23 → 72.01 ms (indicative, one run
  per side).
- Final release binary (tips/t15): startup 2 full frames (95.19 + 12.09 ms);
  idle toast 10 s → 0 full frames, 2 CPU ticks, partial frames 0.09–2.50 ms;
  Java detection → 1 full frame 47.02 ms; RSS ≈18.4 MB.
- Idle: no polling loops, no periodic scans.

## 15. Additional Features

| # | Feature | Status | Notes |
|---:|---|---|---|
| 1 | Instance duplication | DONE | Copies instance config; game data stays in the shared install. |
| 2 | Instance import/export | NOT IMPLEMENTED | n/a |
| 3 | Java compatibility manager | PARTIAL | Global Java path + per-launch compatibility check. |
| 4 | JVM configuration | NOT IMPLEMENTED | JVM args come from version metadata. |
| 5 | Download manager view | PARTIAL | Progress/status on installs; no central queue view. |
| 6 | Installation repair | PARTIAL | Reinstall reuses valid files; no verify-and-repair action. |
| 7 | Crash diagnostics | NOT IMPLEMENTED | n/a |
| 8 | Instance backups | NOT IMPLEMENTED | `services/backups` is a declared placeholder module. |
| 9 | Mod-loader integration | NOT IMPLEMENTED | Vanilla only. |
| 10 | Global search | NOT IMPLEMENTED | n/a |

## 16. Testing Requirements

- `cargo test --all-targets`: unit tests for metadata, paths, SHA-1, storage,
  auth guards, downloads, ZIP safety, skins, Java compatibility, launch args,
  state/history/rollback; integration tests for persistence, instance
  lifecycle, auth config and installation.
- Live probes (not part of the automated suite): `examples/auth_probe.rs`
  (device code issuance) and `examples/e2e_install_launch.rs` (real 1.21.1
  install and a 120 s launch to the game menu, `E2E_LAUNCH_OK`, into
  `~/scratch/sparrow-e2e`).
- No real Microsoft credentials in tests; no live account in CI.

## 17. Packaging Requirements

- Release binaries: Linux x86_64 (measured), Windows x86_64 (CI workflow defined,
  never built here).
- No bundled Java, Minecraft assets or runtime installers.
- Release profile: `opt-level=3`, `lto=false`, `codegen-units=4`, `panic=abort`,
  strip. LTO is off deliberately: any LTO variant re-optimises all dependency
  bitcode on every edit (92–113 s measured) for no visible runtime gain; with
  `lto=false` a warm release edit is ~5 s. Size budget enforced by
  `scripts/build-release.sh`.
- The CI workflow is defined to run fmt/check/test/clippy/release/size on Linux
  and Windows. It has not executed: this repository has no commits or remote.

## 18. Development Status

- Phase 0–2 (audit, specification, scaffold): COMPLETE.
- Phase 3 (implementation): COMPLETE for the required feature set.
- Phase 4 (integration): COMPLETE: full app wiring, install→launch path.
- Phase 5 (functional verification): COMPLETE on Linux: tests, clippy, real
  install/launch E2E, UI latency measurements.
- Phase 6 (independent review): COMPLETE: `docs/SECURITY-REVIEW.md` plus two
  focused independent re-review rounds; final delta verdict APPROVE
  (2026-11-23).
- Phase 7 (final builds/delivery): COMPLETE for Linux: release built and
  size-gated at 8,689,384 bytes; Windows build/runtime remains unverified.

## 19. Known Limitations / Current Blockers

- **Windows not compiled or run:** DPAPI, `rundll32` browser launch, Windows
  natives and process handling are written for Windows but have not been
  compiled (no Windows target installed) or executed (no Windows machine). The
  CI workflow contains a Windows job, but it has not run.
- **Real Microsoft sign-in not run end to end:** no test account was available.
  Device-code issuance was verified live; token exchange/refresh is covered by
  unit tests with mock responses.
- **Borrowed client ID:** the shipped Prism client ID can be revoked or
  rate-limited and is not under Sparrow's control.
- **Legacy asset indexes** that use `virtual`/`map_to_resources` (pre-1.7) are
  not materialized. Modern versions are unaffected.
- **HD skins** (128/256/512) are accepted and unit-tested but not visually
  verified in the running GUI.
- **No per-install asset sharing:** each install stores its own libraries and
  assets; a global verified cache is not implemented.
- **Legacy Python config migration** is not implemented.
- **Access token in argv** is protocol-mandated and visible to local users
  (S-01).
