# Research: `.mrpack` (Modrinth modpack) import for Sparrow

Date: 2026-11-23. Scope: actionable installer design for a Rust launcher that already
installs vanilla/Fabric/Forge/NeoForge, has shared libraries/assets, and per-instance game dirs.

Primary sources fetched for this note (all URLs retrieved 2026-11-23):

- Prism Launcher `ModrinthInstanceCreationTask.cpp` (import flow, manifest parsing, path guard):
  `https://raw.githubusercontent.com/PrismLauncher/PrismLauncher/develop/launcher/modplatform/modrinth/ModrinthInstanceCreationTask.cpp`
- Prism `OverrideUtils.h` / `OverrideUtils.cpp` (override tracking):
  `https://raw.githubusercontent.com/PrismLauncher/PrismLauncher/develop/launcher/modplatform/helpers/OverrideUtils.h`
- Prism `ModrinthPackExportTask.cpp` (index generation, env defaults, file prefixes):
  `https://raw.githubusercontent.com/PrismLauncher/PrismLauncher/develop/launcher/modplatform/modrinth/ModrinthPackExportTask.cpp`
- XMCL `packages/instance/modpack.ts` (TS schema of `ModrinthModpackManifest`, loader mapping):
  `https://raw.githubusercontent.com/Voxelum/x-minecraft-launcher/HEAD/packages/instance/modpack.ts`
- XMCL `modrinthHandler.ts` (zip entry to instance path mapping):
  `https://raw.githubusercontent.com/Voxelum/x-minecraft-launcher/HEAD/xmcl-runtime/modpack/utils/modrinthHandler.ts`
- XMCL `ModpackService.ts#importModpack` (naming fallback, update in place, file install):
  `https://raw.githubusercontent.com/Voxelum/x-minecraft-launcher/HEAD/xmcl-runtime/modpack/ModpackService.ts`
- XMCL `downloadInstanceFiles.ts`, `verifyInstanceFile.ts`, `unzipInstanceFiles.ts`
  (checksum verify, delete on mismatch):
  `https://raw.githubusercontent.com/Voxelum/x-minecraft-launcher/HEAD/xmcl-runtime/instanceIO/utils/downloadInstanceFiles.ts`
- Modrinth App (official, Rust) `install_mrpack.rs` and `install_from.rs`
  (reference Rust implementation, path validation, env filtering, loader resolution):
  `https://raw.githubusercontent.com/modrinth/code/main/packages/app-lib/src/api/pack/install_mrpack.rs`
  `https://raw.githubusercontent.com/modrinth/code/main/packages/app-lib/src/api/pack/install_from.rs`
- ferium `structs.rs` (compact Rust serde schema for the index):
  `https://raw.githubusercontent.com/gorilla-devs/ferium/main/libium/src/modpack/modrinth/structs.rs`

Note on the former spec page: the old URL
`https://docs.modrinth.com/docs/modpacks/format_definition/` (linked from a Prism
comment) now returns 404, and the docs site has moved on. The schema below is
reconstructed from the four implementations above, which agree with each other.
Treat the code, not memory of the old doc page, as authoritative.

## 1. `.mrpack` file format

A `.mrpack` is a plain ZIP (deflate or stored entries; Sparrow's `zip 2` with
`deflate` already reads both). Required layout:

- `modrinth.index.json` at the **archive root**. The official app requires an
  exact `modrinth.index.json` entry and errors with "no pack manifest found in
  mrpack" otherwise (`install_mrpack.rs`, `get_external_files_from_mrpack` and
  `install_zipped_mrpack_files_with_reporter_inner`). XMCL additionally tolerates
  one nonstandard case: `*/modrinth.index.json` nested under a single top folder,
  remembering the prefix as `__nonStandard` and stripping it from override paths
  (`modrinthHandler.ts#readManifest`). Recommend: accept root first, fall back to
  a single top-level dir containing the index (covers repacked zips), reject
  anything else.
- `overrides/` : files copied verbatim into the instance game dir, preserving
  relative paths. Applied on **both** sides.
- `client-overrides/` : same, but only applied on client installs. Sparrow is a
  client launcher, so apply both `overrides/` and `client-overrides/`.
- `server-overrides/` : exists in packs for server deployments. The official app
  hashes and lists it (`install_mrpack.rs` override hashing covers all three
  dirs) but only **extracts** `overrides/` and `client-overrides/` on the client
  path. Prism only handles the two client dirs. Recommend: ignore
  `server-overrides/` on install (optionally warn if present).
- Optional `icon.png`, `overrides/icon.png`, or `client-overrides/icon.png`
  used as instance icon by the official app. Nice to have, copy if trivial.

### `modrinth.index.json` schema

Top level (names from XMCL `ModrinthModpackManifest` and official `PackFormat`):

| Field | Type | Notes |
|---|---|---|
| `formatVersion` | int, must be `1` | Prism rejects anything else ("Unknown format version"). Official struct is `i32`, same expectation. |
| `game` | string, `"minecraft"` | Prism and the official app both reject other values. |
| `versionId` | string | Pack version id, used by XMCL for instance naming (`name-versionId`) and by the official app for update tracking. |
| `name` | string | Human readable pack name, default instance name. |
| `summary` | string, optional | Instance description. |
| `files` | array | Downloadable files, see below. |
| `dependencies` | map | Loader/MC versions, see below. |

File entry:

| Field | Type | Notes |
|---|---|---|
| `path` | string | Destination **relative to the instance game dir**, forward slashes. Prism normalizes `\` to `/`. Examples: `mods/foo.jar`, `resourcepacks/x.zip`, `shaderpacks/y.zip`, `config/a.cfg`. |
| `hashes` | map | Keys are algorithm names. In practice packs ship `sha1` **and** `sha512`. Prism **requires** `sha512` (`Json::requireString(... "sha512")` fails the whole import otherwise). Official app prefers `sha512` for download verification, uses `sha1` for cache identity. ferium schema types this as a `Hash` struct with both. Recommend requiring at least one of the two, preferring sha512. |
| `env` | map, optional | `{"client": "...", "server": "..."}`, each `required`, `optional`, or `unsupported`. Absent `env` means required on both. |
| `downloads` | string[] | One or more URLs, tried in order (Prism falls back to the next URL if a download fails). Must be non-empty per Prism ("missing a download link ... invalid in the pack format"). |
| `fileSize` | int, optional | Expected size in bytes. Official app sums it for progress totals. |

Dependencies map keys (all agree; official enum also accepts `neo-forge` alias):

- `minecraft`: MC version, always present.
- `fabric-loader`, `quilt-loader`, `forge`, `neoforge`: loader versions, at most
  one normally present. Sparrow today installs Fabric, Forge, NeoForge
  (`src/services/minecraft/loaders.rs`); there is **no Quilt path**, so Quilt
  packs need a graceful fallback (see section 5).

Hash formats: hex strings, lowercase. sha512 is 128 hex chars, sha1 is 40.

Env semantics for a **client** install (Prism `parseManifest`, official
`install_mrpack.rs`):

- `env.client == "unsupported"`: skip the file entirely.
- `env.client == "optional"` (Prism) : ask the user, or install as
  `path + ".disabled"`. Official app notes a TODO to prompt and currently
  installs optional files. Recommend v1: install enabled, log them; or install
  disabled. Pick one and be consistent. Prism appends `.disabled` on update
  flows when the dialog is skipped.
- Everything else (missing env, `required`): download and verify.

## 2. Installation flow (what the launchers converge on)

Order of operations, distilled from Prism `createInstance()`, XMCL
`importModpack`, and official `install_zipped_mrpack_files_with_reporter_inner`:

1. **Open zip, read index.** Validate `formatVersion == 1`, `game == "minecraft"`.
   Fail fast with the index path in the error.
2. **Resolve runtime from `dependencies`.** Map `minecraft` plus whichever of
   `fabric-loader` / `forge` / `neoforge` / `quilt-loader` is present to
   Sparrow's loader installer. Unknown dependency keys: Prism hard-fails
   ("Unknown dependency type"); XMCL ignores unknown keys by construction.
   Recommend warn-and-continue for forward compat, fail only on unknown
   **loader** keys if a stricter stance is wanted. Missing `minecraft` key is
   fatal.
3. **Filter `files` by env** for the client side (above). Keep path, hashes,
   download list, size.
4. **Create the instance first** (game dir, version/loader install), then fetch
   files into it. All three implementations install the loader/runtime through
   their normal pipeline and only then download pack files. XMCL resolves or
   creates a local version id and runs its standard version install after
   `importModpack` returns. Prism sets `net.minecraft` plus exactly one loader
   component before downloading mods.
5. **Download each file** to `<game_dir>/<path>`, verifying hash (sha512
   preferred) and size, with per-file fallback across the `downloads` list.
   Concurrency 4 in the official app (`MODPACK_CONTENT_DOWNLOAD_CONCURRENCY`);
   XMCL uses a worker queue of 16 for unzip. Recommend 4 to 8 concurrent
   downloads for Sparrow (ureq is blocking; use a small thread pool).
6. **Extract overrides** (`overrides/`, then `client-overrides/` so client wins
   on collision) into the game dir. Official app has shadowing rules: a generic
   `overrides/<server path>` entry shadowed by `client-overrides/<same>` is
   skipped, and `options.txt` style files prefer the client variant. For v1,
   extracting `overrides/` then `client-overrides/` in order gives the same
   winner without special cases.
7. **Report progress** as file counts plus byte totals from `fileSize`
   (official app shows both; Prism shows `current/total` files). Keep the
   mrpack's `modrinth.index.json` (and XMCL/Prism keep override manifests) for
   future updates.

Destination mapping detail (XMCL `resolveUnpackPath`): strip the `overrides/`
or `client-overrides/` prefix; entries equal to the bare dir or unrelated
top-level files are **not** unpacked. So `mmc-pack.json`, `instance.cfg`, or
stray files at root are ignored for mrpack (unlike MultiMC packs which XMCL
handles separately).

Instance naming: XMCL uses `manifest.name` (falling back to a sanitized zip
stem when empty) and `name-versionId` for market installs; Prism keeps the
managed pack name plus version string. Recommend `<name>` or
`<name>-<versionId>` with collision dedup against existing instances.

Loader install: mrpack only carries **version strings**, so Sparrow's existing
`fetch_loader_versions` / version install pipeline is reused as is. Nothing
pack-specific is needed beyond mapping the four keys.

## 3. XMCL-specific behavior worth matching

From `ModpackService#importModpack`, `modpackInstaller.ts`, and the e2e specs
(`04-import-modpack`, `05-download-modpack`, `HomeDropModpackDialog`):

- **Import entry points**: file drop / file picker / URL download, all funneled
  into one `importModpack(modpackFile, icon, upstream?, instancePath?)`.
  Sparrow should do the same: one function, three callers.
- **Update vs create**: if an instance already tracks the same upstream
  (modrinth project/version), XMCL asks "update existing or create new" instead
  of silently duplicating. Prism does content-hash dedup on update (skips
  re-download of identical hashes, deletes removed files and stale overrides).
  For Sparrow v1, the dialog plus fresh install is enough; hash dedup is a
  later optimization.
- **Name sanitizing**: `filenamify(name, { replacement: '_' })` for the export
  side; on import, version-like suffixes are stripped from the zip stem fallback
  (`-1.20.1`, `-v2.3` patterns). Worth copying the fallback, it makes
  dropped-file names readable.
- **Loader install is not skipped**: after import, XMCL runs its normal
  `getInstallInstruction` / version install with the resolved runtime. So "the
  pack says forge 52.1.0" always goes through the standard installer, never a
  side channel. Mirror this in Sparrow.
- **Shader/resourcepack flags**: XMCL sets `shaderpacks`/`resourcepacks`
  instance flags by scanning file prefixes. Cheap to copy and useful for UI.
- **Unresolved files are non-fatal**: XMCL records files it could not resolve
  into `unresolved-files.json` and lets the user retry later instead of failing
  the whole import. Recommend the same posture: per-file errors collected,
  import succeeds with warnings unless the index itself is bad.

## 4. Edge cases and security

Path traversal (most important):

- Prism enforces it explicitly: every destination must stay under the instance
  root (`rootModpackUrl.isParentOf(filePath)`), else the whole import fails
  with a security error (`ModrinthCreationTask.cpp`, `createInstance`).
- The official app parses every index path and every override entry name into
  `SafeRelativeUtf8UnixPathBuf` and additionally runs
  `content_store::validate_relative`; unsupported override paths are skipped
  with a warning (`is_supported_override_path`, override extraction loop).
- XMCL normalizes `\` to `/` (`transformFile`) before joining.

Minimal Sparrow rule: reject (or skip with error) any `path` or zip entry that
is absolute, contains `..`, contains `\`, or escapes the game dir after
join+normalize. Never write outside `<game_dir>`. Also cap extracted sizes
against `fileSize` where present (zip bomb hygiene; the official app tracks
expected sizes per file).

Hashes and domains:

- Verify **every** downloaded file against sha512 (fallback sha1), then delete
  on mismatch. XMCL deletes the file and rethrows (`downloadInstanceFiles`
  unlinks on verify failure); the official app verifies inside
  `fetch_content_file`. Never leave a mismatched file in place.
- Prism warns when a download URL host is outside its allowlist
  (`BuildConfig.MODRINTH_MRPACK_HOSTS`, prompt `UntrustedModsDialog`), because
  any HTTPS URL is legal per the format. Recommend: allowlist
  `cdn.modrinth.com` (current CDN host) plus `edge.forgecdn.net` style
  fallbacks silently, warn-and-confirm otherwise. Do not silently block:
  third-party mirrors are legal packs in the wild.
- `downloads: []` is fatal for that file in Prism. Keep that.

Optional files: `env.client == "optional"` without a UI prompt should default
to installed-but-logged (official app behavior) or installed-disabled (Prism
update behavior). Document the choice; CurseForge parity later can add the
dialog Prism shows (`OptionalModDialog`).

Unsupported loaders: `quilt-loader` has no Sparrow installer. Options: (a)
install vanilla + files and warn the user the loader is missing (lets
resourcepack-only or manual-loader packs work), or (b) refuse with a clear
message. Recommend (a) with a prominent warning, since files still land in the
right places.

Misc:

- Duplicate index paths (same file twice, or `x` vs `x.disabled`): the official
  app hard-fails the import ("refer to the same file"). At least dedup and warn.
- Case sensitivity: `MODRINTH_ID_RE` style checks in XMCL show upstream ids are
  8-char base62; validate before trusting (their parser had to harden this
  after third-party exporters injected paths).
- Export-side privacy (for later): XMCL refuses to export `servers.dat`,
  `eula.txt`, allowlists, `logs/`, `world/`, credential-like files
  (`MODRINTH_PRIVATE_PATHS`). Worth mirroring if Sparrow ever gains pack
  export.
- Quilt/Forge version formats differ (`forge` is like `52.1.0`, `neoforge` may
  carry an MC prefix like `21.1.x`); pass the string through to the existing
  per-loader installers, which already handle this (`loaders.rs`
  `neoforge_prefix`).

## 5. Minimal correct installer for Sparrow

Given Sparrow already has game install, shared libraries/assets, instance game
dirs, and Fabric/Forge/NeoForge loader support, the mrpack feature is a new
`services/modpack/mrpack.rs` (plus a small UI import dialog) with no changes
to the install core:

```
1. unzip -> read modrinth.index.json (root, else single top-level dir fallback)
2. serde parse -> validate formatVersion==1, game=="minecraft"
3. env filter (client side) -> Vec<PackFile>
4. resolve runtime: minecraft + one of fabric-loader/forge/neoforge
   (quilt-loader -> warn, continue vanilla)
5. create instance (name/versionId, game_dir)      [existing]
6. install vanilla + loader                        [existing pipeline]
7. download files concurrently (4-8), sha512 verify, fallback URLs
8. extract overrides/ then client-overrides/ (ignore server-overrides/)
9. record pack meta (name, versionId, dependencies) for future updates
```

Rust schema (adapted from ferium `structs.rs`, which already matches this
shape; field renames are camelCase):

```rust
struct MrpackIndex {
    format_version: u32,        // must be 1
    game: String,               // must be "minecraft"
    version_id: String,
    name: String,
    summary: Option<String>,
    files: Vec<MrpackFile>,
    dependencies: HashMap<String, String>, // minecraft, forge, neoforge (+alias neo-forge), fabric-loader, quilt-loader
}
struct MrpackFile {
    path: String,               // validate: relative, no .., forward slashes
    hashes: HashMap<String, String>, // sha512 preferred, sha1 fallback
    env: Option<HashMap<String, String>>, // client/server -> required/optional/unsupported
    downloads: Vec<String>,     // non-empty, tried in order
    file_size: Option<u64>,
}
```

Dependencies for `Cargo.toml`: Sparrow has `serde`, `serde_json`, `sha1 0.10`,
`ureq 3`, `zip 2`. The one gap is **SHA-512**: no `sha2` in the tree
(only `sha1 0.10` in `Cargo.lock`). Add `sha2` (0.10 line, verify exact patch
at implementation time) and stream-verify downloads the same way `sha1` is
used today. `url` crate (for parsing `downloads`) is used by ferium via
`url::Url`; check whether it is already in the lock file, else add it.
`ferinth` (Modrinth API client used by ferium) is worth evaluating only if
Sparrow later wants version lookup; it is **not** needed for file-based import.

Concretely:

- Parse with `serde_json` into the structs above; unknown `dependencies` keys:
  warn, unknown loader keys: warn (Prism fails; XMCL ignores; warn-and-continue
  is the safer forward-compatible choice).
- Path guard helper used for both index paths and zip entries:
  reject absolute, `..`, backslash, empty, and anything escaping game dir after
  normalization. Reuse for the existing instance file writes if no such helper
  exists yet.
- Downloader: `ureq 3` GET each URL in order until one verifies; compare
  hex sha512 (or sha1) incrementally; delete partials on failure. Cap
  concurrency with a small thread pool (4 to 8).
- Overrides: iterate zip entries with prefix `overrides/` or
  `client-overrides/`, strip prefix, run the same path guard, write in that
  order. Skip `server-overrides/`, directories, and the index itself.
- Progress: total files + total bytes (`fileSize` sum, 0-safe) reported to the
  existing notification/overlay path.
- Meta: persist `{ name, version_id, minecraft, loader, loader_version }`
  alongside the instance so updates and "already installed" detection are
  possible later. Prism stores the index under `<instance>/mrpack/` plus
  `overrides.txt`/`client-overrides.txt` manifests; copying that layout makes a
  future updater trivial.

Out of scope for v1 (deliberate): optional-file prompt dialog, hash-dedup
updates, export to `.mrpack`, Quilt loader install, CurseForge packs.

## 6. Similar products and OSS references

- **Prism Launcher** (GPL-3.0, very active): the closest feature match, full
  import/update/export of mrpack with untrusted-host and optional-mod dialogs.
  Reuse its *behavior*, not its Qt code. Import task cited above.
- **XMCL / `x-minecraft-launcher`** (MIT, active): import pipeline plus market
  (Modrinth/CurseForge) installs, update-in-place, unresolved-file tolerance.
  Best reference for UX expectations (single `importModpack` funnel, naming,
  loader reinstall through the standard path).
- **Modrinth App / `app-lib`** (official, Rust): the normative implementation
  for edge cases (safe paths, env filtering, override shadowing, progress
  phases). Its `PackFormat` struct maps almost 1:1 onto Sparrow structs.
- **ferium / libium** (GPL, Rust CLI): schema structs plus `ferinth` API usage;
  shows the ecosystem crates (`ferinth`, `furse`) if Sparrow ever adds pack
  search/update. No direct mrpack-zip installer to copy.
- **MultiMC**: no native mrpack support (Prism is the fork that added it);
  only relevant as the `mmc-pack.json`/`instance.cfg` format XMCL also parses.
  Not needed for mrpack v1.

## 7. Libraries (Rust, for Sparrow)

| Crate | Version status | Use / verdict |
|---|---|---|
| `zip` | 2.x, already in tree (`deflate` feature) | Keep. Reads mrpack zips. If large packs use zstd/bzip2 entries, add those features then. |
| `serde` / `serde_json` | 1.x, in tree | Parse the index. |
| `sha1` | 0.10, in tree | Fallback verification, cache identity. |
| `sha2` | **missing, must add** (0.10 line; confirm exact patch on crates.io at implementation time) | Required: mrpack verification is sha512-first and Prism mandates it. |
| `ureq` | 3.x, in tree (`rustls`) | File downloads with fallback URLs. Blocking API fits a thread pool. |
| `url` | check lock file, else add 2.x | Validate `downloads` entries (ferium uses `url::Url`; do not hand-roll URL parsing). |
| `tempfile` | check, else add | Stage downloads next to destination then rename (official app extracts via temp files; avoids half-written mods). |
| `ferinth` | third-party Modrinth API client (used by ferium); version not verified here, check crates.io | Optional, later (pack search/version lookup). Not needed for v1 file import. |

Comparison notes: `reqwest` (async) vs `ureq` (blocking): Sparrow already
standardized on `ureq`, keep it. `sha2` vs manual: no alternative, the format
demands SHA-512. `zip` vs `async-zip`: keep sync `zip` with worker threads,
matching the rest of the codebase.

## 8. Performance considerations

- Progress granularity: bytes (from `fileSize`) plus file counts. Modpacks are
  commonly hundreds of files; per-file-only progress stalls on big mods.
- Concurrency 4 to 8 downloads; hash while streaming, not in a second pass.
- Skip re-download on retry/update when destination exists with matching hash
  (Prism does this; cheap win for Sparrow updates later).
- Extract overrides after downloads so a failed download never leaves a
  half-overridden config dir; or extract to temp and rename per top-level dir.

## 9. Deployment

No infra impact: this is pure launcher-side code plus one new dependency
(`sha2`, small, no native deps). No budget concern beyond the existing 6 MB
target; `sha2` is software-only and compresses well. No secrets involved.

## Recommendations (for the planner)

1. Implement `services/modpack/mrpack.rs` exactly as section 5: parse, validate,
   env-filter, reuse existing instance+loader install, concurrent verified
   download, override extraction, meta record. Add `sha2` (+ `url`, `tempfile`
   if absent).
2. UI: one import funnel (file picker plus drag-drop later), instance-name
   prefill from `name`, indeterminate-to-determinate progress (files + bytes),
   warnings surface for untrusted hosts, Quilt packs, skipped server-only
   files. Model the update-vs-create question as a later task, not v1.
3. Security invariants as non-negotiable acceptance criteria: path containment
   test (absolute, `..`, backslash, `server-overrides` ignored), hash mismatch
   deletes file, empty `downloads` fails the file with a clear message.
4. Quilt: warn-and-continue (vanilla + files), do not block the release on a
   new loader installer.
5. Later phases: optional-file dialog, hash-dedup updates using stored
   `mrpack/modrinth.index.json`, export, CurseForge.

## Open questions

- Exact current CDN host allowlist (`cdn.modrinth.com` assumed; verify one live
  pack's `downloads` at implementation time, since hosts have changed before).
- Whether Sparrow wants the official app's strict duplicate-path failure or
  XMCL-style dedup; recommend strict-fail only after seeing real-world
  collision frequency.
- `fileSize` typed `u32` in the official struct vs possibly-large files;
  use `u64` on parse.
- `ferinth`/`url`/`tempfile` exact versions: check `Cargo.lock` / crates.io at
  implementation time (no network search was available during this research;
  all version claims above about Sparrow's own tree were read from local
  `Cargo.toml`/`Cargo.lock`/`loaders.rs`).
