# Sparrow Launcher

Lightweight native Minecraft: Java Edition launcher written in Rust with
[windui](https://github.com/huanfeng/wind-ui-rust). No Electron, no webview, no
bundled Java runtime.

Status: functional launcher for Linux x86_64. Windows x86_64 support is
implemented but has not been compiled or run here (the CI workflow defines a
Windows job, but this repository has no commits or remote). See `PROJECT.md` for
the requirement-by-requirement status and `docs/SIZE-REPORT.md` for the measured
release size.

## What works

- **Accounts**
  - Microsoft sign-in through the device-code flow
    (`microsoft.com/link`): MS → Xbox Live → XSTS → Minecraft Services →
    entitlement → profile. No password is ever collected or stored.
  - Refresh tokens live in the OS keyring (`secret-tool` on Linux, DPAPI on
    Windows). There is no plaintext fallback; if the keyring is unavailable the
    UI says so instead of silently writing a token to disk.
  - Local profiles are labelled `LOCAL` in the header chip and `Cracked` in the
    account list, and never presented as authenticated.
  - Remove, switch, refresh, and cancel-sign-in are implemented; a failed
    keyring delete is retried on the next start.
- **Versions and installs**: version manifest and per-version metadata from
  Mojang, libraries, assets, natives, client jar; HTTPS-only downloads with
  SHA-1 verification where metadata provides it, atomic `.part` writes, safe
  ZIP extraction (traversal/symlink/bomb rejection), progress and retry.
  Libraries/assets/versions are stored in a shared cache
  (`root/shared/{libraries,assets,versions}`) so installs reuse files and only
  missing files are downloaded.
- **Loaders**: Create Instance wizard supports Vanilla, Forge, NeoForge, and
  Fabric. For a selected mod loader it lists up to 3 newest versions, newest
  first, labeled from real upstream data (Fabric stable flag, Forge promoted
  latest/recommended, NeoForge beta suffix). No label is invented. Fabric
  installs via Fabric profile JSON; Forge and NeoForge install via the official
  installer jar (`--installClient`).
- **Instances**: create via wizard (name, Minecraft version, optional loader),
  duplicate, remove, per-instance game directory and launch settings; isolated
  user data.
- **Game Installs**: dedicated top-level tab for viewing/installing/repairing
  registered game installs, including loader and install progress.
- **Launching**: Java detection (`PATH`-aware on Windows, version probe,
  compatibility check), correct classpath/natives/assets/arguments, account
  token injection, process lifecycle and exit handling. Inherits-from loader
  metadata is resolved against the shared version cache.
- **Home**: top three most-played instances and the three most recent
  successful launches, plus a native 3D player-skin panel rendered in software
  (no WebGL, no webview) including hat/jacket/sleeves/pants overlay layers.
- **Persistence**: schema-versioned JSON, atomic writes, transactional
  multi-file save with rollback, corrupt-file quarantine and dangling-reference
  repair.

## Microsoft client ID

Out of the box the launcher uses the public Prism Launcher client ID
`c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb`, the same value the legacy Python
Sparrow used. This is a compatibility default, **not a Sparrow-owned
registration**. It can be rate-limited or revoked by Microsoft at any time, and
heavy use affects Prism Launcher too. You can override it in Settings or with
the `SPARROW_MS_CLIENT_ID` environment variable. See
`tips/t08-prism-client-id-device-code-live.md` for the live probe evidence.

## Targets

- Linux x86_64 (X11 and Wayland sessions; windui X11 by default, native Wayland
  build enabled)
- Windows x86_64 (MSVC)

## Development

```bash
scripts/fast-check.sh                          # check + clippy -D warnings
cargo test --all-targets                       # unit + integration
scripts/build-release.sh                       # release + size budget
cargo fmt --all -- --check
```

Warm build timings, linker setup, and troubleshooting: `docs/BUILD.md`.

## Docs

- `PROJECT.md`: product requirements and current status
- `docs/BUILD.md`: build setup, timings, troubleshooting
- `docs/ARCHITECTURE.md`: module boundaries and decisions
- `docs/SECURITY.md`: threat model and controls
- `docs/SECURITY-REVIEW.md`: independent review findings and fixes
- `docs/TEST-PLAN.md`: test matrix
- `docs/SIZE-REPORT.md`: release size measurements
- `docs/CODE-SIGNING.md`: Windows SmartScreen and code-signing status
- `docs/LEGACY-MIGRATION.md`: legacy Sparrow audit/migration matrix
- `docs/DEPENDENCY-AUDIT.md`: dependency policy and audit

## License

MIT OR Apache-2.0 (see `Cargo.toml`). windui is a separate upstream project;
check its license before redistribution.
