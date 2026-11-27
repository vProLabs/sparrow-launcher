# Fabric profile libraries and shared-assets preflight

## What broke
Play on a Fabric instance showed "Minecraft 26.3 is incomplete (client,
metadata, assets, or natives are missing). Reinstall it from Instances."
The install had client.jar, version.json, natives, and shared assets.

## Two causes

### 1. Preflight checked the wrong assets location
`src/ui/pages/manage_instances.rs` checked `install_dir/assets`. After the
shared cache landed, assets are downloaded to `paths.shared_assets_dir` and
never copied into the install dir. The launcher already used the shared path;
only the Play preflight still looked in the install dir.

Fix: check `assets_dir.is_dir()` (the shared assets dir passed into launch),
not `install_dir.join("assets")`.

### 2. Fabric profile libraries were silently skipped
Fabric profile JSON (`/v2/versions/loader/{mc}/{loader}/profile/json`) uses
Maven-style library entries:

```json
{
  "name":"net.fabricmc:fabric-loader:0.20.1",
  "url":"https://maven.fabricmc.net/",
  "sha1":"..."
}
```

Some entries (fabric-loader, intermediary on 1.21.1) have `url` but no
`sha1`; the hash is published as `<artifact>.jar.sha1`. Our installer only
read `downloads.artifact`, so it queued zero Fabric libraries and still
reported success. The install looked present but could not launch.

Fix: `Library::download()` resolves either `downloads.artifact` or Maven
`url`+name. When sha1 is absent, `downloads::fetch_remote_sha1()` fetches the
Maven sidecar and verification remains mandatory. Fabric/Forge-like library
loops now error if an allowed library has no download source.

## User impact
Existing Fabric installs created before this fix are missing loader libs.
They need Reinstall from Instances after updating the binary.

Confidence: MEASURED. Verified against live Fabric profile for 26.3/0.20.1
and 1.21.1/0.20.1, local install state, and passing tests/clippy.