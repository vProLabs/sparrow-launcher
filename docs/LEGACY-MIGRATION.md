# Legacy Migration Matrix (Sparrow Python -> Sparrow Launcher Rust)

## Audit Scope
- **Source (read-only):** `~/scratch/sparrow-audit/sparrow-launcher` (private repo `itsiataato/sparrow-launcher`, HEAD `5f1e7ba0e55f40ff789d9b024a6eaed4b3a291ac`, grafted history in shallow clone).
- **Audit method:** full file inventory (`find -not -path '*/.git/*' -type f`), ~2737 LOC, read-only exploration by subagent `ses_dfbe562e1ffe0TNvSbLFMUj3Fq` (2026-11-22). Facts below cite legacy files; behavior must be revalidated before implementation sign-off.
- **Constraint:** legacy repo was not modified. No credentials/tokens copied.

## Legacy Inventory

| Area | Legacy evidence | Classification | Target in Rust | Notes / Risk |
|---|---|---|---|---|
| Microsoft device-code login | `launcher/auth.py:244-363`, `ui/main_window.py:176-183` | MIGRATE | `services/authentication` | Preserve device-code UX; use system browser; no password collection. |
| Microsoft auth-code URL-paste fallback | `launcher/auth.py:365-457` | REPLACE | OAuth auth-code+PKCE/system browser or device code per policy | Legacy marked deprecated/fragile; do not copy manual URL paste as primary flow. |
| MS/XBL/XSTS/Minecraft auth chain | `launcher/auth.py:82-98` uses `minecraft_launcher_lib.microsoft_account` | MIGRATE | `services/authentication` | Verify current official endpoints/requirements; handle entitlement/profile/errors explicitly. |
| Token refresh + 6h cache + JWT-exp hail mary | `launcher/auth.py:41,58-77,126-241` | MIGRATE/IMPROVE | `services/authentication` + secure storage | Keep resilience intent; remove unsafe heuristic trust where possible; never log tokens. |
| Multi-account storage, active account, remove | `config.py:20-24,71-112`, `auth.py:485-495`, `ui/main_window.py:140-201` | MIGRATE | `domain/account` + `persistence` + UI | Stable account IDs; secure refresh token storage. |
| Dead-account cleanup | `config.py:87-112`, `ui/startup.py:25-39` | MIGRATE | startup/account service | Keep user-visible explanation; no silent destructive data loss. |
| Legacy config migration (single account -> accounts) | `config.py:31-48,62-64` | MIGRATE | `persistence/migrations` | Detect old format, preview, backup original, migrate supported fields only. |
| Plaintext config/token storage | `config.json`, `auth.py:106-121`, `config.py:50-69` | REPLACE | OS secure storage + non-secret metadata | High risk. Never persist refresh tokens plaintext; no silent fallback. |
| Skin/avatar fetch and disk cache | `launcher/skin_cache.py:9-65`, `ui/main_window.py:168-174` | MIGRATE/IMPROVE | `services/skins` | Cache with TTL/integrity; default Steve fallback; no random third-party fallback identity. |
| Vanilla version install/check | `launcher/launcher.py:198-218` | MIGRATE | `services/minecraft/installation` | Use official metadata; checksum/size validation; atomic downloads. |
| Fabric install/version jar workaround | `launcher/fabric.py:19-57`, `launcher/mods.py:14-31` | MIGRATE (planned post-MVP unless required) | mod-loader integration feature | Keep isolated from vanilla engine; verify loader metadata/integrity. |
| SparrowClient jar local build/existing copy; remote helpers unused | `launcher/fabric.py:59-156`, `setup.sh` | DEPRECATE/REPLACE | not core launcher | Legacy is Sparrow-client-specific/dev workflow; do not couple launcher to sibling repo. Remote helpers lacked integrity verification. |
| Custom mod copy from sibling `../client/mods` | `launcher/mods.py:34-64` | DEPRECATE/REPLACE | instance/mod management (planned) | Replace with explicit instance-managed mods; no hidden sibling paths. |
| Java detection/override | `launcher/launcher.py:22-57`, `config.py:24` | MIGRATE/IMPROVE | `services/java` | Per-instance Java path, compatibility report, clear install guidance. |
| JVM args/G1/AppCDS tuning | `launcher/launcher.py:78-196` | IMPROVE | launch settings/JVM manager | Keep sensible defaults; validate user JVM args; cross-platform memory detection. |
| Game process launch + stderr log | `launcher/launcher.py:220-289` | MIGRATE | `services/minecraft/launching` | Structured arg handling, no shell; capture logs redacting secrets; correct cwd/game dir. |
| Launch preflight auth fallback to other account | `ui/main_window.py:202-258` | IMPROVE | account/launch coordinator | Preserve useful UX but make behavior explicit and auditable. |
| UI: splash/startup/account/play/tray/launch dialog | `ui/main_window.py`, `ui/startup.py`, `ui/splash.py`, `ui/dialogs.py`, `ui/theme.py` | REPLACE/IMPROVE | windui UI | Preserve capabilities, not PyQt layout; new design must satisfy prompt requirements. |
| Launch cancellation/stopping | `ui/threads.py:46-96`, `ui/main_window.py:305-309` | MIGRATE/IMPROVE | background task/download/launch manager | Cooperative cancellation, safe process kill, clear status. |
| Crash dialog/global excepthook | `launcher/crash_handler.py:17-36` | MIGRATE/IMPROVE | diagnostics | User-facing actionable error; detailed redacted diagnostics. |
| Log rotation + in-UI log tail | `logger.py:13-68`, `ui/dialogs.py:47-97` | MIGRATE/IMPROVE | logging/diagnostics UI | Structured logs, rotation/size limits, redact secrets. |
| Error report builder with crash/log tails + copy | `ui/main_window.py:311-357` | MIGRATE | diagnostics/export | Redact tokens/secrets/PII before copy/export. |
| Silent CLI launch (`python -m launcher.launcher`) | `launcher/launcher.py:292-312` | REPLACE | explicit CLI/debug mode if needed | Not required for MVP; redesign if included. |
| Tray hide-on-close behavior | `ui/main_window.py:119-139,365-370` | IMPROVE | platform/UI settings | Verify Linux/Wayland tray behavior; default should be predictable. |
| Settings dialog | `ui/main_window.py:359-363` refs missing `SettingsDialog` | REPLACE | settings page/dialog | Legacy path is dead/broken; implement real settings. |
| JAR/mixin validation scripts | `validate_jar.py`, `validate_mixin_targets.py` | DEPRECATE (launcher scope) | mod repo/CI, not launcher | SparrowClient-mod specific; out of launcher core scope. |
| Ad hoc test scripts | `launcher/tests/*.py` | REPLACE | cargo tests + integration/UI tests | Replace with deterministic automated tests and fixtures. |

## Legacy Data/Path Compatibility Targets

| Legacy item | Evidence | Migration action |
|---|---|---|
| `config.json` in repo root | `config.py:15-16` | Detect/import supported non-secret fields; do not write secrets plaintext. |
| Legacy single-account fields | `config.py:31-48` | Migrate to account model if refresh token handling is secure and user-approved. |
| Accounts with refresh/minecraft tokens | `auth.py:106-121` | Do not import plaintext tokens automatically into insecure storage; prefer re-auth or secure-store import. |
| `cache/skins/<uuid>.png` | `skin_cache.py:9-31` | Optional import/regenerate; safe to discard. |
| `~/.minecraft` shared assets | `launcher.py:16` | Support configurable shared game/assets dirs; reuse verified files. |
| `../game` implicit instance | `launcher.py:17` | Migrate to explicit instance directories with stable IDs and isolation. |
| `../game/mods`, crash/log paths | `launcher.py:244-289`, `main_window.py:333-356` | Map into instance-aware diagnostics; preserve user data. |

## Security Findings to Carry Forward
- **Plaintext tokens (High):** refresh/access tokens stored in config.json. Rust design must use OS secure storage; no plaintext fallback.
- **JWT heuristic (Medium):** legacy decoded JWT without signature verification for "hail mary" reuse. Avoid trusting unverified tokens.
- **Download integrity gaps (Medium):** remote JAR helpers lacked checksum/signature; Rust downloads must verify hashes/sizes from trusted metadata.
- **Local file trust (Medium):** copied jars from sibling paths without integrity checks; dev-only behavior must not become general distribution path.
- **Log sensitivity (Medium):** metadata logged; ensure redaction in Rust logs/diagnostics.

## Blockers / Unknowns
- **Private legacy behavior parity:** only source audit completed; no runtime parity test against legacy binary/environment performed.
- **Client ID ownership:** Prism public client ID appears in legacy auth.py; do not reuse blindly without permission/authorization check. `BLOCKED` pending project-authorized client ID/configuration decision.
- **Mod-loader/SparrowClient-specific workflows:** tied to external sibling repos; out of core launcher MVP unless explicitly required.
