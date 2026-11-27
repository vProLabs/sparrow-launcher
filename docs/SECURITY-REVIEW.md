# Security Review: download/install pipeline, Microsoft auth, local state (2026-11-22)

## Scope & Method

**Product:** Sparrow Launcher (Rust desktop launcher for Minecraft: Java Edition).

**In scope (read end to end):**

- `src/services/minecraft/downloads.rs`
- `src/services/minecraft/installation.rs`
- `src/services/minecraft/metadata.rs`
- `src/services/minecraft/launching.rs`
- `src/services/minecraft/versions.rs`
- `src/services/authentication/mod.rs`
- `src/app/auth_guard.rs`, `src/app/session.rs`, `src/app/state.rs`
- `src/platform/secure_storage.rs`, `src/platform/browser.rs`, `src/platform/filesystem.rs`
- `src/persistence/storage.rs`, `src/persistence/paths.rs`
- `src/ui/pages/accounts.rs`, `src/ui/pages/manage_games.rs`
- `src/main.rs`

Supporting code read where it is on the same data path: `src/domain/account.rs`,
`src/domain/id.rs`, `src/persistence/models.rs`, `src/services/skins/mod.rs`,
`src/services/java/mod.rs`, `src/ui/pages/manage_instances.rs`, `Cargo.toml`,
`Cargo.lock`, `docs/SECURITY.md`, `.github/workflows/ci.yml`.

**Out of scope / concurrent work:** `src/ui/shell.rs`, `src/ui/pages/home.rs`,
`src/ui/pages/settings.rs`, `src/ui/mod.rs`, `Cargo.toml`, `.cargo/**`,
`scripts/**`, `docs/BUILD.md` were being modified by other agents. Non-security
UI changes there were not reviewed. The repository has no commits (`git status`
shows all top-level entries untracked), so this was a whole-tree review, not a
diff review.

**Method (staged):**

1. Mapped entry points: UI actions (install, launch, sign-in, refresh, account
   removal), remote inputs (Mojang manifest/version JSON/asset index, Microsoft
   and Xbox endpoints, skin textures), local inputs (five JSON state files,
   config/JVM arguments, game directories), and OS integrations (keyring,
   browser, Java process).
2. Ran sink sweeps across the tree: process spawn, shell use, file writes and
   path joins, ZIP extraction, URL handling, deserialization, credential
   handling. Every `Command::new`, `File::create`, `fs::rename`, URL parse, and
   token read was traced back to its source.
3. Traced each hypothesis to a definitive yes/no, including middleware-like
   helpers (`safe_join`, `validate_url`, `validate_sha1`, `parse_version_json`,
   `download_file`, `resolve_launch_account`, `AppState::save`).
4. Ran the project's gates and a manual dependency advisory check (below).

**Commands run (exact):**

```text
cargo test --all-targets          # PASS, exit 0, 69 unit + 21 integration tests at review time
cargo clippy --all-targets -- -D warnings   # PASS, exit 0, no warnings
rg (secret patterns, shell/exec sinks, fs sinks, unsafe) over the repo
stat -c '%a %U %G %n' /proc/$pid/cmdline    # 444, world-readable (test process)
```

The tree was being edited concurrently while this review ran. One intermediate
re-run at 23:18 CET failed to compile in `src/ui/pages/manage_games.rs` /
`manage_instances.rs` while those files were mid-change (`InstallRow.version_type`,
`_tx` scope, `.0` on `String`). After the edits settled, the run at
23:19 CET passed: 69 unit + 21 integration tests and clippy with
`-D warnings`. Re-run the gates once more after the branch settles.

`cargo-audit`, `cargo-deny`, `semgrep`, and `gitleaks` are not installed in this
environment, and no network installs were permitted. Dependency coverage is
therefore a manual 2026-11-22 comparison of `Cargo.lock` versions against the
RustSec advisory database; it is not a substitute for a scheduled
`cargo audit`/`cargo-deny` gate. Windows-only code (DPAPI, `rundll32`) was
reviewed statically but not executed.

**Coverage limit:** this review covers the listed files and their reachable
paths. It does not cover the `windui` renderer internals, TLS/crypto internals
of `rustls`/`ring`, or Windows runtime behaviour. No live install against
Mojang was performed, so auth and install flows were verified statically and by
the existing tests, not end to end against production services. The working
tree was being edited concurrently during this review; the line references and
snippets below were re-verified against the tree at 23:18 CET, but UI files
(notably `src/ui/pages/accounts.rs`) may move again before the branch settles.

## Trust model

| Boundary | Trust anchor | Notes |
|---|---|---|
| Remote manifests, version JSON, assets, libraries | Public PKI (TLS) to `*.mojang.com`/`*.minecraft.net` | No signatures on metadata; SHA-1 values are taken from the same TLS channel |
| Microsoft/Xbox/Mojang auth | TLS + OAuth device-code flow | Public client, no secret; refresh token in OS keyring |
| Local state files | Filesystem permissions of the user's config dir | Same-user trust; corruption is quarantined |
| Game process | OS process boundary | Minecraft requires the access token as an argument |
| Local multi-user Linux | `/proc` permissions | Token is visible to other local users while the game runs |

## Executive Summary

| ID | Finding | Severity | Confidence | Location |
|---|---|---|---|---|
| S-01 | Minecraft access token exposed in Java process argv (`/proc/<pid>/cmdline`, JVM crash logs) | Low | Confirmed (local, measured) | `src/services/minecraft/launching.rs:399`, `:508-515` |
| S-02 | Refresh token can survive account deletion when keyring delete fails; no retry/reaper | Low | Confirmed via code trace | `src/ui/pages/accounts.rs:370-392`, `src/platform/secure_storage.rs:81-95` |
| S-03 | Version-manifest fetch lacks `.https_only(true)`; only metadata fetch without redirect downgrade protection | Low | Confirmed code fact; exploit needs server-side redirect | `src/services/minecraft/versions.rs:36-42` |
| S-04 | Skin texture download has no integrity hash and no host restriction | Info | Theoretical (needs Mojang/TLS compromise) | `src/services/skins/mod.rs:46-54`, `src/services/authentication/mod.rs:491-497` |
| S-05 | Windows DPAPI blob written to predictable `.tmp` path without `create_new`/`sync_all` | Info | Confirmed via code trace | `src/platform/secure_storage.rs:245-249` |
| S-06 | `secret-tool` located through `PATH` for every keyring operation | Info | Confirmed via code trace | `src/platform/secure_storage.rs:18-27`, `:60`, `:82` |
| S-07 | Reinstall merge can follow pre-existing symlinks/junctions in the install directory | Info | Confirmed via code trace; local precondition | `src/services/minecraft/installation.rs:57-69`, `:137-152` |
| S-08 | Stale `.part-*` cleanup deletes by filename prefix and age, not ownership | Info | Confirmed via code trace | `src/services/minecraft/downloads.rs:156-187` |
| DEP-01 | `zip 2.6.1` is in the affected range of RUSTSEC-2026-0367 (SUID/SGID preservation) | Info | Vulnerable version, vulnerable API not used | `Cargo.lock:2813` |
| DEP-02 | `ring 0.17.14` is covered by the "unmaintained" advisory RUSTSEC-2025-0007 | Info | Maintenance risk, no known vulnerability | `Cargo.lock:1527` |

No remote, unauthenticated code-execution path was found. Every game download
requires HTTPS and a SHA-1 from validated metadata, ZIP extraction rejects
symlinks and path escapes, and no shell is used to spawn Java or a browser.
The findings above are local-boundary issues and hardening gaps.

### Findings register

| ID | Severity | Confidence | File:line | Preconditions | Exploit scenario | Impact | Minimal fix |
|---|---|---|---|---|---|---|---|
| S-01 | Low | Confirmed (measured) | `launching.rs:399`, `:508-515` | Second local user while game runs | Read `/proc/<java-pid>/cmdline` or `ps`, reuse `--accessToken` | Game-account session hijack for token lifetime | Protocol-mandated; document + suggest `hidepid=2` |
| S-02 | Low | Confirmed via trace | `accounts.rs:370-392`, `secure_storage.rs:81-95` | Keyring delete fails after account save | Removed account's refresh token stays in keyring with no reaper | Long-lived credential retention after revocation | Persist pending deletion and retry/reconcile at startup |
| S-03 | Low | Confirmed code fact | `versions.rs:36-42` | Mojang origin emits `http://` redirect | Substituted manifest → attacker metadata/library hashes → code execution at launch | RCE if the TLS trust anchor at Mojang is lost | Add `.https_only(true)`; verify manifest `sha1` |
| S-04 | Info | Theoretical | `skins/mod.rs:46-54` | Compromised profile API or TLS | Arbitrary HTTPS PNG cached as skin | Cosmetic spoofing; bounded resource use | Allowlist `textures.minecraft.net`; smaller cap |
| S-05 | Info | Confirmed via trace | `secure_storage.rs:245-249` | Same-user write access to secure dir | Race/replace predictable `.tmp` DPAPI blob | Local DoS or account confusion | `create_new`, random suffix, `sync_all` |
| S-06 | Info | Confirmed via trace | `secure_storage.rs:18-27`, `:60`, `:82` | Attacker-influenced `PATH` | Malicious `secret-tool` shim receives token on stdin | Refresh-token disclosure (same-user) | Resolve and verify an absolute helper path |
| S-07 | Info | Confirmed via trace | `installation.rs:57-69`, `:137-152` | Symlink planted in existing install dir | Merge writes through symlinked directory or Windows junction | Arbitrary write as launcher user | Reject symlink destinations; verify install-dir ownership |
| S-08 | Info | Confirmed via trace | `downloads.rs:156-187` | User file named `<stem>.part-*`, older than 1 h | Cleanup deletes the file | Local data loss in launcher-owned dir | Match full launcher part-file grammar |
| DEP-01 | Info | Not reachable | `Cargo.lock:2813` (`zip 2.6.1`) | Must call `ZipArchive::extract` | SUID/SGID preservation on extraction | None here; API unused | Upgrade `zip` to 9.x |
| DEP-02 | Info | Maintenance risk | `Cargo.lock:1527` (`ring 0.17.14`) | None specific | RUSTSEC-2025-0007: unmaintained | Future unpatched issues | Track rustls/ring roadmap |

## Findings

### [LOW] S-01: Minecraft access token is visible in the Java process command line

**Location:** `src/services/minecraft/launching.rs:399` (argument injection),
`src/services/minecraft/launching.rs:508-515` (spawn).

**Vulnerable code:**

```rust
ensure_pair(&mut game_args, "--accessToken", &account.access_token);
```

```rust
let mut cmd = Command::new(java);
cmd.args(&plan.args)
    .current_dir(&plan.game_dir)
    .stdin(Stdio::null())
    .stdout(Stdio::from(log_file))
    .stderr(Stdio::from(stderr_file));
cmd.spawn()
```

**Vulnerability class:** credential exposure through process arguments
(CWE-214 / CWE-522). This is inherent to the vanilla Minecraft launch protocol:
the client accepts the session token only as `--accessToken`.

**Preconditions:** a second local user (or any process running as another user)
on the same Linux host, while the game process is alive. `hidepid=2` on `/proc`
or a single-user machine removes the exposure.

**Attack scenario:**

1. Victim signs in and launches a Microsoft account; Sparrow exchanges the
   refresh token and starts Java with `--accessToken <token>`.
2. Attacker with a local shell runs
   `ps -eo pid,user,args | grep -- --accessToken` or reads
   `/proc/<java-pid>/cmdline` directly.
3. Attacker uses the token against Minecraft services/servers for the token's
   remaining lifetime (Minecraft access tokens are short-lived compared with
   the refresh token, but still usable for the play session).

**Evidence of confirmation:** on this machine the kernel exposes the command
line world-readable:

```text
$ stat -c '%a %U %G %n' /proc/$pid/cmdline
444 stfulua stfulua /proc/<pid>/cmdline
$ tr '\0' ' ' < /proc/$pid/cmdline
<full argv, including all arguments>
```

`LaunchPlan` itself is redacted (`launching.rs:70-80`) and `LaunchAccount`
redacts `access_token` (`launching.rs:35-44`), so Sparrow's own logs do not
contain it. The JVM can still persist it: the working directory is the instance
game directory (`launching.rs:510`), so a JVM crash (`hs_err_pid*.log`) records
the full command line, including `--accessToken`, in plaintext in that
directory.

**Impact:** local account/game-session takeover for the token lifetime; no
refresh token, no password, and no persistence beyond the token lifetime.
A local attacker who can read the victim's process environment already has
substantial access, which is why this is Low.

**Minimal fix:** no launcher-side fix preserves vanilla compatibility. Document
the exposure and recommend `hidepid=2`/`proc` hardening for multi-user Linux
hosts; optionally set a restrictive `umask` and warn if the instance directory
is group/world-readable. Do not switch to environment variables: the vanilla
client does not read the token from the environment.

**Fix status:** Documented residual risk; no code change proposed (would break
the launch protocol).

---

### [LOW] S-02: Removed account can leave a live refresh token in the keyring

**Location:** `src/ui/pages/accounts.rs:321-403` (removal path; delete block
at `:370-392`), `src/platform/secure_storage.rs:81-95` (`secret-tool clear`),
`src/main.rs:139-184` (only cleanup path found).

**Vulnerable code:**

```rust
// accounts.rs: save succeeds, then delete is best-effort on a worker thread
std::thread::spawn(move || {
    let _refresh_guard = refresh_guard;
    let delete_result = crate::platform::secure_storage::SecureStorage::delete(
        "sparrow-launcher",
        &format!("ms-refresh-{account_id}"),
    );
    let message = match delete_result {
        Ok(()) => format!("Account {username} removed."),
        Err(e) => format!(
            "Account {username} removed, but its saved session could not be deleted: {e}"
        ),
    };
    let _ = tx.send(crate::app::events::AppEvent::Toast { message });
});
```

```rust
// secure_storage.rs (Linux)
let out = Command::new("secret-tool")
    .args(["clear", "service", service, "account", account])
    .output()
```

**Vulnerability class:** stale credential / incomplete revocation
(CWE-459, CWE-522).

**Preconditions:** removal of a Microsoft account succeeds in
`accounts.json`, but the keyring delete fails, locked or unavailable Secret
Service, D-Bus error, `secret-tool` removed mid-session. The UI does tell the
user that deletion failed.

**Attack scenario:**

1. User removes a Microsoft account. `s.save()` succeeds, so the account
   disappears from `accounts.json`, but `secret-tool clear` fails.
2. The `ms-refresh-<account_id>` item remains in the login keyring. No startup
   code enumerates and removes tokens whose account no longer exists; the only
   stale-token cleanup is in `main.rs:139-184`, which runs when the *same UUID*
   signs in again and only deletes ids derived from that event.
3. A later compromise of the user's unlocked keyring (malware running as the
   user, unlocked session, or a keyring exported by the user for backup) yields
   a long-lived Microsoft refresh token for an account the user believes was
   removed.

**Impact:** long-lived credential retention after an explicit revocation
action; attacker gains the account's Minecraft session (and whatever
`XboxLive.signin offline_access` permits) until the user revokes the app in
their Microsoft account. Not remotely reachable; requires keyring access.

**Minimal fix:** persist a pending-deletion marker (account id) in the config
file before spawning the delete; retry unresolved deletions at startup and
after unlocking. Alternatively, if the delete fails, keep the account entry in
a "signed out / revocation pending" state with a retry button instead of
silently dropping it from disk. A one-line change cannot eliminate the
failure mode because the keyring and the JSON file are separate stores.

**Fix status:** Routed to `backend` (state/keyring coordination, not a
one-liner).

---

### [LOW] S-03: Manifest fetch is the only network client without HTTPS-only enforcement

**Location:** `src/services/minecraft/versions.rs:36-42`.

**Vulnerable code:**

```rust
pub fn fetch_manifest() -> AppResult<VersionManifest> {
    let mut resp = ureq::get(VERSION_MANIFEST_URL)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .call()
```

Compare the other clients, which all set it:

- version JSON: `versions.rs:91-97`, `.https_only(true)`
- downloads: `downloads.rs:84-92`, `.https_only(true)`
- Microsoft auth: `authentication/mod.rs:31-39`, `.https_only(true)`

**Vulnerability class:** missing transport-downgrade protection
(CWE-319/CWE-757). `ureq` follows redirects by default (10) and, without
`.https_only(true)`, will follow an `https://` → `http://` redirect.

**Preconditions:** the HTTPS origin (`piston-meta.mojang.com`) itself returns a
redirect to `http://`, or a compromise/misconfiguration at that origin. A
network attacker cannot inject the redirect without breaking TLS for the
initial HTTPS response, so this is not exploitable by a plain MITM.

**Attack scenario (chain):**

1. Manifest response redirects to plain HTTP (server-side condition).
2. Attacker on the path replaces the manifest. Version entries point to an
   attacker `https://` URL.
3. `fetch_version_json_text` fetches that URL; `parse_version_json` accepts it
   because it only enforces HTTPS and well-formed SHA-1 values
   (`metadata.rs:499-511`, `:486-497`, `:402-407`). Library/asset hashes come
   from the same response.
4. The installer downloads attacker libraries with matching SHA-1 values; they
   are placed on the classpath and executed by the JVM on launch.

**Impact:** arbitrary code execution as the user if the trust anchor at Mojang
is lost. Without the redirect condition, impact is limited to a clear-text
metadata request (still integrity-protected by the attacker's ability to
rewrite it (which is the whole point).

**Evidence of confirmation:** code trace above. The manifest's per-version
`sha1` field is parsed (`versions.rs:33`) but never verified anywhere
(`installation.rs:224-226` consumes only the URL from the manifest), so a
substituted version JSON is not detectable by hash. There is no signature on
the metadata; trust is TLS-only.

**Minimal fix:** add `.https_only(true)` to the manifest config chain,
mirroring `fetch_version_json_text`. Optionally verify the manifest `sha1`
against the fetched version JSON (defense in depth; it does not help against a
TLS-level attacker because both come from the same origin).

**Fix status:** Routed to `backend` (one-line change, but `src/**` is read-only
for this review).

---

### [INFO] S-04: Skin download is unhashed and not restricted to Mojang hosts

**Location:** `src/services/skins/mod.rs:46-54`,
`src/services/authentication/mod.rs:491-497`.

**Vulnerable code:**

```rust
pub fn cache_skin_from_url(skins_dir: &Path, account_id: &str, url: &str)
    -> AppResult<(PathBuf, DownloadResult)>
{
    let dest = skin_cache_path(skins_dir, account_id)?;
    let result = download_absolute(url, &dest, None)?;
    Ok((dest, result))
}
```

```rust
let skin_url = active_skin.map(|s| {
    if s.url.starts_with("http://") {
        format!("https://{}", &s.url["http://".len()..])
    } else {
        s.url.clone()
    }
});
```

**Vulnerability class:** missing integrity verification for downloaded content
(CWE-353), mitigated by transport security.

**Preconditions:** control of the Mojang profile response (compromised account
API or TLS break). In the normal flow the URL comes from the authenticated
Mojang profile over HTTPS.

**Attack scenario:** a malicious profile response supplies
`https://attacker.example/skin.png`; Sparrow downloads it into the skin cache.
The file is decoded as PNG with dimension/size caps (`skins/mod.rs:59-100`), so
the practical effect is a spoofed/corrupt skin, not code execution. A large or
malformed file can consume up to the shared 512 MiB download cap
(`downloads.rs:8`) before the PNG checks reject it.

**Impact:** cosmetic integrity; possible disk/CPU consumption bounded by the
download cap and PNG limits.

**Minimal fix:** require the skin URL host to be `textures.minecraft.net`
(and/or a Mojang-controlled allowlist) before downloading; add a per-skin size
cap smaller than the shared download cap. Hash verification is not possible
because Mojang does not publish a skin hash.

**Fix status:** Routed to `frontend`/`backend` as hardening; not urgent.

---

### [INFO] S-05: Windows DPAPI blob uses a predictable temp filename

**Location:** `src/platform/secure_storage.rs:239-250`.

**Vulnerable code:**

```rust
let path = blob_path(account)?;
let blob = protect(secret.as_bytes())?;
let tmp = path.with_extension("tmp");
std::fs::write(&tmp, &blob)?;
std::fs::rename(&tmp, &path)?;
```

**Vulnerability class:** insecure temporary file / race (CWE-377), local.

**Preconditions:** another process running as the same Windows user (or with
write access to `%APPDATA%\...\secure\*.bin`). At that point the attacker
already has the user's file access, so this is defense in depth rather than a
privilege boundary.

**Attack scenario:** a co-resident process pre-creates or replaces
`<account>.tmp` (or swaps it between `write` and `rename`), causing the
launcher to install an attacker-supplied DPAPI blob. On next launch the
launcher decrypts it under the victim's DPAPI context (which the attacker
cannot do), so the practical result is a denial of service or replacing the
stored session with an attacker's own token that the attacker *can* decrypt,
i.e., the launcher signs into an attacker-controlled Microsoft account. The
attacker still needs code execution as the victim to exploit this, so impact
is limited.

**Impact:** local DoS or account confusion; no cross-user privilege escalation.

**Minimal fix:** create the temp file with `OpenOptions::new().write(true)
.create_new(true)` using a random suffix, write, `sync_all()`, then rename;
delete the temp file on failure. Mirror the atomic-write helper in
`persistence/storage.rs:36-87`.

**Fix status:** Routed to `backend` (Windows-only code, not runtime-tested
here).

---

### [INFO] S-06: Keyring helper is resolved through `PATH`

**Location:** `src/platform/secure_storage.rs:18-27` (availability probe),
`:27`, `:60`, `:82` (invocations).

**Vulnerable code:**

```rust
Command::new("which")
    .arg("secret-tool")
    ...
Command::new("secret-tool")
    .args(["store", ...])
```

**Vulnerability class:** untrusted search path (CWE-426).

**Preconditions:** the launcher is started with a `PATH` that contains an
attacker-writable directory before the real `/usr/bin` (for example, launched
from a directory added to `PATH`, or with a modified desktop-session
environment). A same-user attacker who can modify the session environment can
already run code as the user.

**Attack scenario:** a malicious `secret-tool` shim earlier in `PATH` receives
the refresh token on stdin during `store`, exfiltrates it, and returns success.
`which` is itself resolved through `PATH` for the availability check.

**Impact:** refresh-token disclosure under a local environment-influence
precondition; same-user impact.

**Minimal fix:** resolve the absolute path once (prefer known locations such as
`/usr/bin/secret-tool`, or verify the owner/mode of the resolved path) and use
it for every invocation; avoid trusting a relative lookup for a credential
helper.

**Fix status:** Routed to `backend` as hardening.

---

### [INFO] S-07: Reinstall merge can follow pre-existing symlinks/junctions

**Location:** `src/services/minecraft/installation.rs:57-69` (merge decision),
`:137-152` (`merge_tree`).

**Vulnerable code:**

```rust
if !dest_dir.exists() {
    fs::rename(&staging, dest_dir)
} else {
    merge_tree(&staging, dest_dir)
}
```

```rust
fn merge_tree(from: &Path, to: &Path) -> AppResult<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&dst)?;
            merge_tree(&src, &dst)?;
        } else {
            fs::rename(&src, &dst).or_else(|_| -> io::Result<()> {
                fs::copy(&src, &dst)?;
                Ok(())
            })?;
        }
    }
    Ok(())
}
```

**Vulnerability class:** link following during file write (CWE-59).

**Preconditions:** another user (or process) can create symlinks/junctions
inside an existing game-install directory before the launcher re-extracts into
it. Install directories are generated under the user's `games_dir`
(`manage_games.rs:381-411`), which is normally inside the user's home and not
writable by other users. The precondition therefore requires a user-chosen
shared install location, or same-user code execution.

**Attack scenario:** attacker plants `libraries` as a symlink to
`/home/victim/.config/autostart` inside the install directory. On reinstall,
`create_dir_all` accepts the existing symlink-to-directory and the recursive
merge writes attacker-supplied files through it. On Windows the `fs::copy`
fallback can also write through a file symlink/junction when `rename` fails.

**Impact:** arbitrary file write as the launcher user, limited by the
attacker's ability to write into the install directory in the first place.

**Minimal fix:** before merging, reject entries whose destination is a symlink
(`symlink_metadata`), and on Unix verify the install directory is owned by the
current user and not group/world-writable before installing. Prefer replacing
the whole directory after a verified extraction rather than merging.

**Fix status:** Routed to `backend`; design decision needed (merge preserves
user files, which is why it exists).

---

### [INFO] S-08: Stale part cleanup can delete a same-named user file

**Location:** `src/services/minecraft/downloads.rs:156-187`.

**Vulnerable code:**

```rust
let prefix = format!("{stem}.part-");
...
if stale {
    let _ = fs::remove_file(entry.path());
}
```

**Vulnerability class:** unsafe file deletion / local data loss (CWE-73),
low impact.

**Preconditions:** a file in a launcher-managed install/download directory is
named `<download-stem>.part-*` and is at least one hour old. The name pattern
is generated only by Sparrow, so a collision requires a user-created file or a
different application using the same convention in that directory.

**Attack scenario:** user stores `client.part-notes` in an install directory;
a later install of `client.jar` removes it after an hour. No cross-directory or
cross-user deletion: only the destination's parent directory is scanned, and
the prefix is derived from the destination stem.

**Impact:** loss of a coincidentally named file inside a launcher-owned
directory. The function is only called from `download_file`
(`downloads.rs:77`), after the destination has been canonicalized under the
download root.

**Minimal fix:** include the launcher's PID/nonce format and verify the file is
a regular file owned by the current user before deleting; or restrict deletion
to files matching the full `part-<pid>-<nonce>` grammar.

**Fix status:** Routed to `backend` as low-priority hardening.

## Confirmed vs theoretical

**Confirmed and locally exploitable (with preconditions):**

- **S-01** is reproducible on this machine: `/proc/<pid>/cmdline` is mode 0444,
  so any local user can read the token from a running Java process. The exploit
  needs a second local account/session.
- **S-02** is a deterministic code path: delete failure is handled only by a
  toast; no retry or startup reconciliation exists for orphaned ids.

**Confirmed via code trace (exploit requires a further condition):**

- **S-03** redirect-following without `.https_only` is a code fact; triggering
  it requires the Mojang origin to emit an HTTP redirect.
- **S-05**, **S-06**, **S-07**, **S-08** require same-user or install-directory
  write access; they are local hardening issues, not remote vulnerabilities.

**Theoretical / needs runtime verification:**

- **S-04** requires compromise of the Mojang profile API or TLS; only cosmetic
  and resource impact is reachable.
- Windows DPAPI and junction behaviour were not executed in this Linux
  environment.

## Dependency Audit

`cargo-audit` is not installed and no network install was allowed. The table
below is a manual comparison of `Cargo.lock` against the RustSec advisory
database on 2026-11-22 (raw advisory files), with a reachability assessment for
this codebase. It is not a substitute for a CI audit gate.

| Crate | Version | Advisory | Patched | Reachability in Sparrow |
|---|---|---|---|---|
| `zip` | 2.6.1 | RUSTSEC-2026-0367 (SUID/SGID preserved during extraction) | `>= 9.0.0` | **Not reachable.** The vulnerable APIs are `ZipArchive::extract()` and the stream extraction API. Sparrow uses `ZipArchive::new` + `by_index` and writes entries itself (`installation.rs:77-135`); it never calls `extract` and never calls `set_permissions`/`unix_mode` on extracted files, so SUID/SGID bits are never applied. Upgrade to 9.x when feasible. |
| `zip` | 2.6.1 | RUSTSEC-2025-0168 (path canonicalization) | `>= 2.3.0` | **Not affected** (version is above the patched range; the affected function is also not used). |
| `rustls` | 0.23.46 | RUSTSEC-2026-0285, -0346, -0347, -0348, -0349 | `>= 0.23.46` (0285: `>= 0.23.45`) | **Not affected** (fixed version in lock). Brotli feature is not enabled in `Cargo.lock`/`Cargo.toml`. |
| `rustls-webpki` | 0.103.17 | RUSTSEC-2026-0382 / -0104 / -0099 / -0098 / -0049 | `>= 0.103.16` / `.13` / `.12` / `.12` / `.10` | **Not affected.** |
| `webpki-roots` | 1.0.12 | RUSTSEC-2026-0381 (distrusted emSign roots) | `>= 1.0.10` | **Not affected.** |
| `ring` | 0.17.14 | RUSTSEC-2025-0009 (AES panic) | `>= 0.17.12` | **Not affected.** |
| `ring` | 0.17.14 | RUSTSEC-2025-0007 (unmaintained; security maintenance only) | none | **Maintenance risk**, no specific vulnerability. Track the rustls/ring roadmap. |
| `ureq` / `ureq-proto` | 3.5.2 / 0.7.1 | none published | n/a | No RustSec advisory directory exists for either crate. |
| `png` | 0.18.1 | none published | n/a | No RustSec advisory directory. PNG decoding is size/dimension bounded (`skins/mod.rs:59-100`). |
| `sha1` / `getrandom` | 0.10.7 / 0.3.4 | none published | n/a | No RustSec advisory directories. |
| `windui` | git `a7d97bf` | not on crates.io | n/a | **Supply-chain gap:** a git dependency cannot be covered by RustSec. `Cargo.lock` pins the exact revision, but upstream history can be rewritten. |

No dependency in the lockfile was found with a remotely reachable,
unpatched vulnerability in the code paths used here.

## Secrets Scan

Patterns searched over the repository (excluding `target/`, `Cargo.lock`):
private-key headers, `api_key`/`apikey`, `client_secret`, `password`,
`BEGIN RSA/OPENSSH/PRIVATE`, bearer tokens, and `.env`/`*.pem`/`*.key` files.

- No hard-coded API keys, private keys, passwords, client secrets, or `.env`
  files were found.
- The only credential-like constant is
  `DEFAULT_MS_CLIENT_ID = "c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb"`
  (`authentication/mod.rs:29`). It is a public OAuth client ID, not a secret:
  the device-code flow has no client secret, and the code documents that it is
  Prism Launcher's registration and can be overridden
  (`authentication/mod.rs:21-28`, `:71-84`). It is flagged as a residual risk
  below, not as a leaked secret.
- `accounts.json` stores only id, kind, username, UUID, XUID, entitlement flag,
  skin reference, and timestamps (`persistence/models.rs:31-45`); no access or
  refresh token is written to JSON. Tokens live in the OS keyring
  (`authentication/mod.rs:265-281`).
- No secrets are printed by `Debug`: `LaunchPlan` (`launching.rs:70-80`) and
  `LaunchAccount` (`launching.rs:35-44`) redact the token.

## Areas Reviewed With No Confirmed Issues

- **ZIP extraction** (`installation.rs:24-135`): rejects symlink entries
  (`is_symlink`, line 83), rejects non-file/non-directory types (line 96),
  requires `enclosed_name` (line 88), routes through `safe_join`, caps entry
  count (20,000), per-entry bytes (512 MiB), and total bytes (1 GiB), and
  enforces the cap on actually decompressed bytes with `Read::take` (lines
  111-132), defeating forged header sizes. Extraction happens in a sibling
  staging directory and is renamed into place.
- **Download path** (`downloads.rs:32-153`): requires `https://`, rejects
  whitespace/control characters, requires a 40-hex SHA-1 when one is supplied,
  canonicalizes the base and destination parent, verifies the destination stays
  under the root, caps total bytes at 512 MiB, and verifies SHA-1 before the
  final rename. Redirects are HTTPS-only and capped at 5.
- **Existing-file skip** (`installation.rs:582-597`): a file is reused only if
  `verify_sha1` returns true; a mismatch re-downloads; a read error aborts
  instead of silently overwriting.
- **Metadata validation** (`metadata.rs:402-546`): `parse_version_json` calls
  `validate()`; artifact URLs must be HTTPS without whitespace/control
  characters; SHA-1 values must be 40 hex characters; Maven coordinates and
  relative paths reject `.`/`..`, absolute paths, and separators.
- **Path containment** (`platform/filesystem.rs:1-19`): `safe_join` accepts
  only `Normal`/`CurDir` components and rejects `ParentDir`, root, and prefix
  components; unit tests cover nested and escaping inputs.
- **Account/refresh ordering** (`accounts.rs:310-360`): the account is saved
  before the token is deleted, and the in-memory removal is rolled back if the
  save fails. The refresh guard prevents an in-flight refresh from writing a
  rotated token after deletion.
- **Startup restore** (`main.rs:22-40`, `app/session.rs:70-95`): restores only
  accounts listed in `accounts.json`, serializes refresh operations, and does
  not resurrect removed accounts.
- **Auth transport** (`authentication/mod.rs:31-39`, `:222-296`): fixed HTTPS
  endpoints, `.https_only(true)`, `http_status_as_error(false)` with explicit
  2xx checks, and form bodies percent-encoded by `urlenc`. Entitlement requires
  a 2xx profile and entitlements response (`:443-500`); device-code polling
  classifies `authorization_pending`/`slow_down` correctly.
- **Process execution** (`launching.rs:508-515`, `platform/browser.rs:1-60`):
  Java is spawned directly with an argv vector, no shell; the browser helper
  rejects non-HTTPS, overlong, whitespace, quote, and angle-bracket URLs and
  spawns `xdg-open`/`open`/`rundll32.exe` directly. No command injection sink
  was found.
- **State persistence** (`persistence/storage.rs:32-94`, `app/state.rs:72-148`,
  `:301-376`): writes go through a same-directory temp file, `sync_all`, and
  atomic rename (with parent-directory sync on non-Windows); a failed
  multi-file save restores the previous bytes of every file. Corrupt JSON is
  quarantined, a newer schema is refused without touching the file, and IO
  errors abort instead of overwriting user data.
- **Single-instance lock** (`storage.rs:114-170`): `create_new` prevents two
  launchers from interleaving writes; a stale lock is reclaimed only when the
  recorded PID is not alive on Linux. (PID reuse can cause a spurious refusal
  to start, which is a availability annoyance, not a security issue.)
- **Install directory generation** (`manage_games.rs:381-411`): the install
  path is `<games_dir>/<generated-id>`, where ids use
  `getrandom` (`domain/id.rs:3-12`); no user-supplied name is concatenated into
  the path.
- **Version selection** (`manage_games.rs:252-339`): the version URL comes from
  the Mojang manifest (`available_versions`), not from free-form input.
- **Skin cache path** (`skins/mod.rs:28-43`): account ids are reduced to
  `[A-Za-z0-9._-]`, so a crafted id cannot escape `skins_dir`.
- **Unsafe code is confined to the Windows DPAPI FFI**
  (`platform/secure_storage.rs:106-233`): `#[repr(C)]` `DATA_BLOB` layout
  matches the Win32 definition, input pointers come from live slices, the
  output is copied into a `Vec` before `LocalFree`, and no raw pointer escapes.
  This module is `#[cfg(target_os = "windows")]` and was not compiled or
  executed in this Linux environment. No other `unsafe` blocks exist in
  `src/**`. No deserialization of untrusted binary formats other than ZIP and
  PNG, both bounded.
- **Tests and lint:** `cargo test --all-targets` (90 tests) and
  `cargo clippy --all-targets -- -D warnings` both pass, which exercises the
  ZIP guards, SHA-1 checks, path containment, state recovery, and lock
  behaviour.

## Residual Risks

1. **Access token in argv (S-01).** Protocol-mandated; visible to other local
   users on default Linux `/proc`, and persisted by JVM crash logs in the
   instance directory. Mitigate with `hidepid=2` on multi-user hosts; consider
   an instance-directory permission check and a warning in the UI.
2. **Unsigned metadata, TLS-only trust.** The manifest, version JSON, asset
   index, and library coordinates are not signed. An attacker who can
   impersonate or compromise `piston-meta.mojang.com` can supply arbitrary
   libraries with matching hashes and obtain code execution at launch. This is
   the same trust model as the official launcher; no practical fix without a
   Mojang-published signature.
3. **Default Prism Launcher client ID.** `c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb`
   is a public client, not a secret, but it is not Sparrow-owned. Microsoft can
   rate-limit or revoke it, and heavy use affects the application that owns it;
   using another application's registration may also conflict with Microsoft's
   terms. Users can override it via config or `SPARROW_MS_CLIENT_ID`
   (`authentication/mod.rs:71-84`). A Sparrow-owned registration is the durable
   fix.
4. **Keyring dependency.** On Linux, persistence requires `secret-tool` and an
   unlocked Secret Service. When unavailable, the launcher refuses to persist
   tokens (`authentication/mod.rs:265-271`) rather than falling back to
   plaintext (correct, but the UX depends on a correctly configured session
   keyring). `/usr/bin/secret-tool` lookup is PATH-based (S-06).
5. **Windows paths are not runtime-verified.** DPAPI, `rundll32`, and junction
   behaviour were reviewed statically only. The DPAPI temp-file race (S-05) and
   the `fs::copy` fallback in `merge_tree` (S-07) should be tested on Windows
   before release.
6. **Shared install locations.** If the user points `games_dir` at a
   group/world-writable location, other local users can plant symlinks (S-07)
   or tamper with installed jars. Consider rejecting non-user-owned install
   directories on Unix.
7. **No dependency-scanning gate.** The CI workflow is configured to run
   fmt/check/test/clippy/release but has no `cargo audit` or `cargo deny` step
   (`.github/workflows/ci.yml`), and it has never executed (no commits or
   remote). The manual audit above is a point-in-time result; add a scheduled
   advisory check so new RUSTSEC entries gate merges.
8. **`windui` git dependency.** Pinned by revision in `Cargo.lock`, but not
   covered by crates.io/RustSec and dependent on upstream repository
   immutability. Review or vendor the renderer if the project needs a stricter
   supply chain.

## Recommended Priority Order

1. **S-02**: add retry/reconciliation for failed refresh-token deletion; the
   current behaviour leaves a long-lived credential behind after an explicit
   revocation action.
2. **S-01**: document the local `/proc` exposure and add the multi-user
   warning/permission check; no protocol-level fix exists.
3. **S-03**: add `.https_only(true)` to `fetch_manifest` (one line) and verify
   the manifest version `sha1` as defense in depth.
4. **S-07/S-05/S-06**: harden local file and keyring helper handling before a
   Windows release; these are local-precondition issues but cheap to fix.
5. **S-08/S-04**: low-priority cleanup: restrict part-file deletion and skin
   downloads to expected names/hosts.
6. **DEP-01/DEP-02**: schedule a `zip` 9.x upgrade and track the `ring`
   maintenance advisory; neither is currently reachable.
7. **Process**: add `cargo audit`/`cargo deny` to CI and document the
   Prism client-ID provenance and revocation risk in the user-facing docs.

## Remediation (2026-11-22, after this review)

| ID | Status | Fix | Verification |
|---|---|---|---|
| S-01 | Accepted, documented | Access token in Java argv is protocol-mandated; documented as a local multi-user risk in `PROJECT.md`, `README.md`, `docs/SECURITY.md`. No code change. | n/a |
| S-02 | FIXED | `AppConfigFile.pending_token_deletions` persists the intent before the removal save; retried at startup; cleared on success; skipped and cleared if the account was re-added. Startup retry runs off the UI thread. The same marker path now covers re-sign-in deduplication: replacing an existing row for the same UUID records markers for the replaced ids before saving, and a failed save rolls back memory plus all five files and queues deletion of the newly stored token that never got a row. Cleanup takes the per-account refresh permit before deleting, so an in-flight refresh cannot re-store a rotated token after the delete; when the permit is held the marker is left for the startup retry. If the rollback save also fails, a config-only atomic write persists the cleanup marker. | `cargo test --all-targets`; startup/removal/sign-in code paths inspected |
| S-03 | FIXED | `fetch_manifest` now sets `.https_only(true)`. Manifest per-version `sha1` is not used to hash the version JSON; the JSON names the hashes of artifacts that are themselves verified. | compile + tests |
| S-04 | FIXED | Skin downloads restricted to `https://textures.minecraft.net/`, and oversized responses are rejected and removed. | skin unit tests |
| S-05 | FIXED | DPAPI blob uses `write_bytes_atomic` (unique temp name, fsync, atomic rename) instead of a predictable `.tmp`. | compile (Windows path not run) |
| S-06 | FIXED | Linux credential helper is canonicalized and accepted only when the resolved file is regular, root-owned, and not group/other-writable, and every ancestor directory up to `/` is root-owned and not group/other-writable; the canonical path is spawned, never a `PATH` name. Fixed `/usr/bin`, `/usr/local/bin`, `/bin` locations are tried first, then absolute `PATH` entries through the same check. A missing or untrusted helper produces an explicit error. Consequence: layouts with group-writable store directories (for example `/nix/store` mode 1775) are rejected, so those systems fall back to in-memory sessions unless `secret-tool` lives under a fully root-owned path. | `trusted_system_helper_is_resolved_when_installed`, `rejects_user_owned_and_relative_helpers`, `absent_clear_is_treated_as_success`; helper resolved live on the review host |
| S-07 | FIXED | `merge_tree` refuses to descend through an existing symlink at the destination. | installation tests |
| S-08 | FIXED | `.part-*` sweeper only deletes regular files matching `<stem>.part-<pid>-<nonce>`, still age-gated. | compile + tests |
| DEP-01 (zip) | Tracked | Not reachable: `ZipArchive::extract`/`set_permissions` unused. | source inspection |
| DEP-02 (ring) | Accepted | Transitive through rustls/ureq; no maintained replacement in this path. | resolved tree |

Residual risk after remediation: S-01 remains by protocol design; Windows-only
hardening (S-05/S-07) is compile-verified but not runtime-verified; `cargo
audit`/`cargo deny` is still absent from CI. The Windows-runtime gaps are listed
as blockers in `PROJECT.md`; adding an advisory CI gate is recommended before
public release.

Current tree (2026-11-23, after the follow-up fix pass): `cargo fmt --all --
--check` and `cargo clippy --all-targets -- -D warnings` clean; 72 unit + 21
integration tests pass; Linux release 8,689,384 bytes
(`docs/SIZE-REPORT.md`). The counts on the review-time transcript above (69)
predate the three secure-storage tests added by the fix pass.

Independent focused re-review of the six-finding fix set and the final delta
(token-cleanup refresh permit, config-only marker fallback, window minimum):
**APPROVE**, no blocking or non-blocking findings. The reviewer independently
re-ran the gates and confirmed the artifact size/hash/BuildID. Residual items
not verifiable here remain as listed above: Windows runtime, live Microsoft
sign-in/rotation, crash injection at the double-failure instant, and
Wayland-native minimum-size/high-DPI behavior.
