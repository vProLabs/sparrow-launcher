# ARCHITECTURE.md: Sparrow Launcher

## Status
Implemented. Module boundaries and decisions below describe the current tree;
implementation notes that superseded the original plan are recorded at the end of
this file.

## 1. Goals
- Lightweight native Rust launcher using windui only.
- Clear separation: UI, app orchestration, domain, services, persistence, platform.
- Secure auth/download/launch pipeline with verifiable integrity.
- Testable core logic independent of windui widgets.
- Support Windows x86_64 and Linux x86_64; Linux X11 and Wayland sessions.

## 2. High-Level Module Boundaries

```text
src/
  main.rs                 # app bootstrap, wiring only
  app/                    # app state, navigation, actions/events, background task orchestration
  ui/                     # windui views/components/dialogs/wizard/theme
  domain/                 # pure models, validation, errors, state machines
  services/
    authentication/       # MS OAuth, XBL/XSTS/Minecraft, entitlement/profile, token refresh
    minecraft/            # manifest/metadata, downloads, install, natives, launch
    java/                 # discovery, version parsing, compatibility
    skins/                # skin fetch/cache/profile mapping
    backups/              # declared placeholder; no backup feature yet
  persistence/            # paths, JSON schema models, atomic storage, migrations, legacy import
  platform/               # browser, secure storage, filesystem/process helpers, OS-specific code
```

## 3. Dependency Direction Rules
- `ui` -> `app`/`domain` types and view models; no direct HTTP/auth/download/process internals.
- `app` -> `domain`, `services`, `persistence`, `platform` via interfaces.
- `services` -> `domain`, `persistence` (as needed), `platform` abstractions; no windui imports.
- `persistence` -> `domain` serialization models; no UI/service orchestration.
- `platform` -> OS APIs/std; no UI/domain business rules.
- `domain` has no dependency on windui/platform/network.

## 4. Core Domain Model (as built)

| Model | Key fields | Notes |
|---|---|---|
| `Account` | `id`, `kind` (Microsoft/Local), `username`, `uuid?`, `xuid?`, `entitled`, `skin_ref`, `last_used`, `auth_state` | Tokens never stored in domain model plaintext files. |
| `GameInstallation` | `id`, `version_id`, `version_type`, `install_dir`, `state`, `verified_at`, `source_manifest_hash` | Immutable/shared where safe. |
| `Instance` | `id`, `name`, `game_install_id`, `game_dir`, `java_path?`, `jvm_args?`, `loader?`, `last_launched_at?`, `created_at`, `state` | Stable ID; mutable user data isolated per instance. |
| `LaunchRecord` | `instance_id`, `started_at`, `ended_at?`, `success`, `exit_code?`, `error_summary?` | Drives Home recent launches (max 3 successful). |
| `DownloadTask` | `id`, `kind`, `url`, `dest`, `expected_size?`, `expected_hash?`, `state`, `progress` | Bounded concurrency; resumable/cancellable where supported. |

## 5. Persistence & Schema
- **Format:** JSON files with `schema_version`, atomic write (temp + fsync/rename), backup on migration.
- **Layout:**
  - Linux: `$XDG_DATA_HOME/sparrow-launcher/` or `~/.local/share/sparrow-launcher/`
  - Windows: `%APPDATA%/SparrowLauncher/`
  - Subdirs: `config/`, `logs/`, `cache/`, `downloads/`, `games/`, `instances/`, `skins/`, `backups/`
- **Secrets:** refresh/access tokens in OS secure storage only. Config stores non-secret metadata and secret references.
- **Migrations:** versioned; detect legacy Sparrow config; preview/import with user confirmation; preserve originals.

## 6. Background Work & UI Messaging
- Use windui `App::channel` for background->UI updates (downloads, install progress, auth status, launch logs).
- Bounded worker pool for downloads/hash/extraction; no unbounded spawn per file.
- UI thread: rendering/input only. All IO/network/hash/extract/scan on workers.
- Cancellation via cooperative `CancelToken`/atomic flag; safe cleanup of `.part` files and child process handles.

## 7. Authentication Architecture
- Microsoft sign-in uses Microsoft's own first party Minecraft client ID on
  the legacy Live endpoints, so sign-in works with no setup and the Microsoft
  page says "Sign in to Minecraft" with no third party name. Two methods share
  that ID: device-code primary (`microsoft.com/link`) and browser
  authorize-then-paste fallback.
- Token service abstracts secure storage and refresh. No plaintext token persistence.
- Auth states explicit: SignedOut, SigningIn, NeedsEntitlement, Ready, RefreshFailed, LocalProfile.
- Client ID: built-in Microsoft first party ID (`00000000402b5328`); it is not
  a secret. Settings or `SPARROW_MS_CLIENT_ID` override it when a
  Sparrow-owned registration exists.

## 8. Minecraft Install/Launch Architecture
- Metadata pipeline: manifest -> version metadata -> libraries/assets/client/natives -> install plan.
- Download manager validates size/hash, uses `.part`, atomic rename, bounded retries/backoff.
- Archive extraction uses safe path join rejecting traversal/symlink escape.
- Launcher builds structured command args from validated metadata; no shell command string.
- Java compatibility resolved per instance/version before launch.

## 9. Linux Display/Platform Decision
- **windui backend:** X11 default; native Wayland optional in windui but has gaps (drag-out, global hotkeys, tray/resident integration, some window state/position). 
- **Project decision (Phase 2):** compile windui with minimal required features; support Linux X11 and Wayland sessions. Verify native Wayland behavior; if gaps affect required UX, run via XWayland on Wayland sessions while documenting limitation. Do not claim unsupported native capability.
- **File dialogs:** use `EventCtx::request_pick_*`/`defer_blocking`; handle `last_pick_failed()`.

## 10. Security Architecture
- TLS verification on; HTTPS only for remote APIs/downloads.
- No token logging; redact diagnostics.
- Path validation for all file operations, imports, archive extraction, instance deletion.
- Process spawning with explicit args; no shell interpolation.
- Dependency audit and minimal feature set; `cargo audit`/advisory checks in CI when available.

## 11. Testing Architecture
- Domain/services: unit tests with mock traits and local fixtures.
- HTTP: mock server/fixture responses; no live Microsoft auth in CI.
- Filesystem: temp dirs, corruption/partial-write tests.
- GUI: windui screenshot/test facilities for key screens/states.
- Integration: create/load/migrate/launch-failure/download-cancel flows.

## 12. Key Decisions / ADR Summary
| ID | Decision | Status | Rationale |
|---|---|---|---|
| ADR-001 | windui only GUI, pinned git rev | Accepted | Prompt requirement; API stability. |
| ADR-002 | No plaintext token storage | Accepted | Security requirement; legacy plaintext tokens observed. |
| ADR-003 | Domain/services/UI separation | Accepted | Testability, parallel work, maintainability. |
| ADR-004 | Bounded background workers + App::channel | Accepted | Responsive UI, no unbounded concurrency. |
| ADR-005 | Safe archive extraction and path validation | Accepted | Zip slip/path traversal prevention. |
| ADR-006 | Linux Wayland session support via X11/XWayland fallback if native gaps block | Proposed | windui native Wayland has known gaps; must verify against prompt. |
| ADR-007 | Minimal dependency/features, early size measurement | Accepted | <10MB hard requirement. |

## 13. Implementation Notes (2026-11-22)

- **Skin panel:** XMCL uses `skinview3d` (JS/Three.js/WebGL). A literal port is
  impossible under the Rust+windui constraint, so `ui/widgets/skin3d.rs` is a
  native software rasterizer that consumes the same 64x64/HD skin atlas and
  projects it with the same body-part proportions. The finished `Image` is
  cached and reused through `image_content` (see tips/t11).
- **Page rebuilds:** `main` bumps one global `refresh` counter per app event.
  Pages therefore key their `Element::switcher` on a derived value
  (`HomeKey`, `InstancesKey`, `AccountsKey`, `SettingsKey`) and bind mutable
  text with `label_signal`, so progress/toast events do not rebuild pages or
  steal focus (tips/t09, t12).
- **Microsoft client ID:** the shipped default is Microsoft's first party
  Minecraft ID (`00000000402b5328`) on the Live endpoints, overridable in
  Settings/`SPARROW_MS_CLIENT_ID`. This is a product decision required for
  out-of-the-box sign-in with no third party name on screen, not an owned
  registration; Microsoft can change or revoke it at any time.
- **Auth concurrency:** interactive device-code sign-in is process-wide
  single-flight; refresh is single-flight per account (`app/auth_guard.rs`).
  Launch and remove-account take the same per-account permit, so a rotated
  token cannot be resurrected or clobbered.
- **Persistence:** multi-file save is transactional; config is written last; a
  corrupt file is quarantined, a failed write rolls every file back.
- **Install layout:** each install directory contains its own libraries,
  assets, natives, client jar and logs. Cross-install sharing is not
  implemented (documented limitation).
- **Release profile:** `opt-level=3`, `lto=false`, 4 codegen units, abort,
  strip. LTO was measured to turn every edit into a 92–113 s whole-program
  rebuild with no visible runtime benefit; `lto=false` rebuilds a warm release
  edit in ~5 s. The size budget is enforced by `scripts/build-release.sh`.
- **ADR-006 outcome:** windui is compiled with `features=["wayland","d2d"]`;
  X11 sessions use windui's X11 path and Windows uses its Direct2D renderer.
  Native Wayland remains subject to windui's own limitations; runtime
  validation was limited to the development host.
