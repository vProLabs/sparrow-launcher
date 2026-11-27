# t01 - Sparrow legacy audit baseline (Phase 0)

- **Confidence:** HIGH (read-only source audit by explore agent ses_dfbe562e1ffe0TNvSbLFMUj3Fq; claims tied to cited files in ~/scratch/sparrow-audit/sparrow-launcher @ 5f1e7ba).
- **Scope:** 30 files, ~2737 LOC Python/PyQt6 launcher. No README/manifest/requirements file; deps implied: PyQt6, requests, minecraft-launcher-lib, msal/PyJWT installed by launcher.sh but not imported in audited py files.

## What exists (FACT)
- **Auth:** Microsoft device-code primary; auth-code URL-paste fallback marked deprecated; XBL/XSTS/Minecraft chain via minecraft-launcher-lib; refresh with 6h cache + JWT-exp "hail mary" heuristic (no signature verify). Default client ID is Prism public id `c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb` (auth.py).
- **Storage:** plaintext `config.json` in repo root, atomic write; accounts[] with uuid/username/refresh_token/minecraft_access_token/token_acquired_at/client_id; legacy single-account migration; dead-account cleanup. Logs `client.log` rotated to `.1.gz`; skin cache `cache/skins/<uuid>.png` 24h TTL (mc-heads.net).
- **Game model:** single implicit instance, hardcoded MC `1.21.11`/Fabric loader `0.19.3` (versions.py). Shared `~/.minecraft`, game dir `../game`, mods `../game/mods`. No multi-instance/profile abstraction.
- **Install/launch:** vanilla install + Fabric install via minecraft-launcher-lib; Fabric version jar symlink/copy workaround; SparrowClient jar copied from `../client/build/libs` or existing game/mods, remote download helpers unused. Java detection probes java/java25 paths; dynamic G1 JVM args/AppCDS; subprocess launch with stderr to `game/minecraft-stderr.log`.
- **UI:** PyQt6 frameless-ish 500x300 main window, splash/startup refresh, account combo/avatar/add/remove, PLAY, tray hide-on-close, LaunchDialog tails client.log with cancel/progress. `on_settings` references missing `SettingsDialog` (dead path).
- **Scripts/tests:** setup.sh builds sibling ../client and deploys jar; validate_jar/mixin scripts mod-oriented; ad hoc tests (headless/smoke/theme/mixin skeleton).

## Migration-relevant risks
- Plaintext tokens in config.json - do not migrate secrets into plaintext; use secure storage or no-persist mode.
- External sibling layout coupling (`../client`, `../game`) must become explicit app data/instance layout.
- Single-version/instance bias conflicts with required multi-instance/game management; redesign model, preserve data where safe.
- Unused remote jar download helpers lack integrity checks; treat as blocked/replace, not trusted behavior.
- SettingsDialog missing; theme/xdotool tests Linux/X11-coupled - replace with proper Rust tests.

## Action
- Use this as baseline for `docs/LEGACY-MIGRATION.md`; verify any behavior before marking MIGRATE complete. Do not copy secrets/client-ID assumptions without ownership/permission check.
