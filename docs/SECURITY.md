# SECURITY.md: Sparrow Launcher

## Status
Implemented and reviewed. Controls below are realised in the current tree unless
noted; the independent findings, evidence and residual risks are in
`docs/SECURITY-REVIEW.md` (2026-11-22).

Known deviations, both explicit product decisions:

- The default Microsoft client ID is Microsoft's first party Minecraft ID
  (`00000000402b5328`) on the legacy Live endpoints, required by the user so
  sign-in works without setup and shows no third party name. It is not a
  Sparrow-owned registration and Microsoft can change or revoke it at any
  time. A config/environment override exists.
- Minecraft access tokens necessarily appear in the Java command line; the
  Minecraft protocol requires it. This is a local multi-user risk, documented as
  S-01 in the review.

## 1. Threat Model (baseline)

| Asset | Threats | Required controls |
|---|---|---|
| Microsoft/Minecraft tokens | Theft via logs, plaintext config, memory dumps, insecure IPC | OS secure storage, no plaintext persistence, redact logs, zeroize where practical, least-scope token handling |
| Account identity/entitlement | Spoofed local profile, fake entitlement, confused UI | Clear account type labels; server-verified entitlement; no bypass/fabrication |
| Downloads/install files | MITM, tampered metadata/jars/natives, zip slip | HTTPS+TLS verification, hash/size validation, atomic writes, safe extraction |
| Local filesystem/user data | Path traversal, accidental deletion, config corruption | Path canonicalization/validation, explicit destructive confirmations, atomic writes/backups, instance isolation |
| Process launch | Command injection, malicious Java path/args, token leakage in args/logs | Structured ProcessCommand args, no shell, validate executable paths, redact sensitive env/args/logs |
| Supply chain/dependencies | Vulnerable/large/unmaintained crates | Minimal deps, feature minimization, license review, advisory scanning in CI |
| Legacy migration | Importing plaintext secrets, corrupt/malicious config | Preview+confirm, preserve originals, no plaintext secret import into insecure storage, schema validation |

## 2. Authentication Security
- **Implemented:** device-code flow (`microsoft.com/link`) with the system
  browser; no embedded password fields for Microsoft credentials.
  Authorization-code+PKCE is not implemented: it requires a redirect URI owned
  by the app registration, which the borrowed out-of-box client ID does not
  have. Do not describe it as available.
- Public desktop client; no confidential client secret. The default client ID is
  a borrowed public registration (see Status) and is configurable.
- **Required:** verify current MS identity + Xbox Live + XSTS + Minecraft Services + entitlement flow at implementation time against authoritative docs.
- **Forbidden:** fake Xbox/Minecraft auth, bypassing licensing/entitlement, disabling cert validation, reusing unauthorized private credentials.

## 3. Token & Secret Handling
- Refresh/access tokens stored only in OS secure storage (Windows Credential Manager/DPAPI-backed APIs; Linux Secret Service). No silent plaintext fallback.
- If secure storage unavailable: allow non-persistent sign-in only, clearly explain limitation.
- Never log tokens, auth codes, refresh tokens, device codes beyond user-display requirement, or secrets. Redact diagnostics/export.
- Tests must use mock tokens/fixtures; no real credentials in repo.

## 4. Network Security
- HTTPS only for remote services; TLS certificate verification enabled.
- Bounded timeouts/retries/backoff; handle HTTP errors/rate limits.
- Download integrity: verify expected size/hash from trusted metadata when provided; reject mismatches; use `.part` + atomic rename.
- No arbitrary executable downloads/execution.

## 5. Filesystem & Archive Safety
- All archive extraction treated as untrusted. Reject absolute paths, `..`, symlink escapes, unexpected drive prefixes, oversized entries/total where practical.
- All destructive operations require path validation and explicit user confirmation; show affected data.
- Instance isolation: mutable user data per instance; shared immutable cache only after verification.
- Atomic config writes; schema validation; backup before migration.

## 6. Process & Runtime Safety
- Launch via structured args (`Command`), never shell-concatenated strings.
- Validate Java executable path and compatibility before launch.
- Redact sensitive values from logs/crash reports.
- No bundled Java runtime.

## 7. Dependency & Build Security
- Dependency audit required before adding deps and before release. Minimal features.
- CI should run `cargo audit`/equivalent when tool available; record result.
- Release builds: stripped, minimal features, no debug secrets. LTO is off for
  build speed (see `docs/BUILD.md`); `opt-level=3` is retained.

## 8. Logging / Diagnostics
- User-facing errors actionable but non-sensitive.
- Diagnostic export redacts tokens, emails? (careful), auth headers, cookies, secrets, local private paths where appropriate.
- Crash reports include enough context for debugging without leaking credentials.

## 9. Verification Checklist (Phase 7 gate)
- [x] No plaintext token storage paths (`src/platform/secure_storage.rs`; no
      fallback, keyring failures surface to the user).
- [x] TLS verification not disabled; every download client sets
      `https_only(true)` (`downloads.rs`, `versions.rs`, `authentication/mod.rs`).
- [x] Download hash/size verification implemented and tested.
- [x] Zip slip/path traversal/symlink tests pass (`installation.rs` tests).
- [x] Device-code flow; no password collection; entitlement checked.
- [x] Tokens absent from JSON, Debug impls redacted; access token in argv is the
      protocol-mandated exception (S-01).
- [x] Dependency audit updated; `docs/SECURITY-REVIEW.md` records RustSec state.
- [ ] No unapproved client ID in repo: deliberate exception, borrowed public
      Prism client ID is the shipped default (user requirement). Overridable.
- [ ] Windows DPAPI/browser validation on real Windows hardware: not run on
      this Linux host; the CI workflow contains a Windows build, but it has not
      executed here.
