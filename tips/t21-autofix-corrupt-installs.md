# Auto-fix corrupted installs instead of dead-end toast

## What we believed
Play preflight showing "Minecraft X is incomplete. Reinstall it from
Instances." was enough. The user could go reinstall.

## What actually happened
After the Game Installs tab was removed, Instances rows showed Play disabled
for Corrupt installs with no Repair path. The toast told the user to
reinstall from a place that no longer existed in the UI. A hand-deleted
`client.jar` or `natives` folder bricked Play with no recovery click.

## What we changed
* `installation.rs: missing_install_files()` is the single completeness
  probe (install folder, client.jar, version.json, natives, shared assets).
  Play preflight and future callers share it instead of duplicating checks.
* `manage_instances.rs launch_instance`: missing game_dir is recreated;
  dangling install marks the instance Broken; `Installing` waits; any other
  non-Installed state or missing files marks Corrupt, saves, and starts the
  idempotent repair pass automatically with "Auto-repair started".
* Instances rows gained a Repair button when the install is not ready. It
  runs the same repair path as Play auto-fix.
* `main.rs LaunchAborted`: corruption keywords (missing, incomplete,
  client.jar, natives, asset, library, version.json) mark an Installed row
  Corrupt and stash a "press Repair" hint in `install_errors`, so worker
  failures surface as repairable state instead of a transient toast.

Repair never deletes: the installer reuses verified files and merges on top.

Confidence: MEASURED (fmt, clippy -D warnings, 84 lib + 21 integration
tests, em-dash census 0).
