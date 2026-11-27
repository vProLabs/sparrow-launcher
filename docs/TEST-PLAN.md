# TEST-PLAN.md: Sparrow Launcher

## Status
Implemented. `cargo test --all-targets` runs 72 unit tests and 21 integration
tests. GUI behaviour was exercised manually on Linux (X11/XWayland) with
screenshots and input injection for the pages listed below; there is no
automated GUI test harness.

## 1. Quality Commands (required)

```bash
cargo fmt --all -- --check
cargo check --all-targets
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
scripts/build-release.sh
```

The CI workflow (`.github/workflows/ci.yml`) is defined to run the same set on
Linux and Windows, plus the size check, but it has not executed: this repository
has no commits or remote. Failures are not ignored or disabled locally.

## 2. Unit Test Matrix

| Area | Cases | Status / test |
|---|---|---|
| Minecraft metadata parsing | manifest/version JSON, optional fields, malformed documents, `inheritsFrom` merge | COVERED: `parses_manifest_shape`, `synthetic_version_json_parses_rules_and_natives`, `synthetic_version_json_rejects_malformed_documents`; inheritance merge covered by loader/install code paths, no dedicated unit test yet |
| Loader catalog | Forge/NeoForge/Fabric version normalization, 3 labeled versions | COVERED: `services::minecraft::loaders::tests::neoforge_prefix_mapping`; network fetch paths not CI-covered |
| Compatibility rules | OS/arch/feature rules, native classifiers | COVERED: `last_matching_rule_wins`, `non_matching_rules_default_to_deny`, `modern_native_classifiers_filter_by_arch`, `arch_and_feature_rules_are_evaluated` |
| Instance serialization | round-trip, schema, stable ids | COVERED: `instance_serialization_roundtrip`, `id_is_unique` |
| Config migrations | schema version, corrupt file classification, newer schema refusal | COVERED: `config_defaults_use_current_schema`, `corrupt_json_is_classified_as_corrupt`; legacy Python import **not implemented** |
| Recent launch sorting | max 3, successful only, stable ordering | COVERED: `recent_launch_sorting_limit3`, `failed_launch_is_not_recent`, `top_played_excludes_never_launched_and_honors_limit` |
| Path validation | traversal, absolute components, containment | COVERED: `safe_join_rejects_traversal`, `safe_join_rejects_parent_and_absolute_components`, `rejects_destination_escaping_the_base` |
| Archive extraction | zip slip, symlinks, merge preservation | COVERED: `extract_zip_safe_rejects_path_traversal`, `rejects_parent_traversal_and_leaves_no_output`, `rejects_symlink_entries`, `merges_into_an_existing_destination_without_deleting_user_files`, `extracts_a_normal_archive_atomically` |
| Download integrity | SHA-1 format/content, HTTPS enforcement, URL validation | COVERED: `verify_sha1_matches`, `verify_sha1_validates_format_and_content`, `rejects_empty_and_malformed_expected_sha1`, `rejects_non_https_before_any_request`, `rejects_urls_with_whitespace_or_control_characters` |
| Java compatibility | version parsing, old/new formats, PATH resolution | COVERED: `java_major_parsing`, `parses_modern`, `parses_old`, `bare_name_resolves_through_path_not_cwd` |
| Argument construction | classpath, substitutions, user JVM args, rejections | COVERED: `launch_plan_builds_classpath_and_substitutes_every_argument`, `launch_plan_respects_user_jvm_args`, `launch_plan_rejects_*` |
| Account state | local vs MS, entitlement gate, offline UUID, refresh single-flight | COVERED: `local_account_not_authenticated`, `ms_account_requires_entitlement_and_ready`, `offline_uuid_matches_java_name_uuid_from_bytes`, auth-guard tests |
| Skin cache/decoding | legacy and HD decode, sizes, alpha, unreadable data | COVERED: skin tests (8) incl. `decodes_hd_skin_sizes_and_preserves_alpha`, `rejects_unsupported_skin_sizes`, `converts_legacy_64x32_to_modern_atlas` |
| 3D renderer | UV atlas, limbs, face orientation, HD scale, robustness, timing | COVERED: `renders_both_legs_arms_and_correct_face_orientation`, `render_timing_240x320` (≈0.8 ms) |
| Error reporting | typed errors, corruption classification, no defaults on unreadable IO | COVERED: `unreadable_file_is_an_error_not_defaults`, `missing_file_is_none_but_unreadable_dir_is_error`, `corrupt_file_is_quarantined_and_reported` |
| Secure storage | helper trust (regular/root-owned/non-writable, ancestor dirs), absent-item delete semantics | COVERED: `trusted_system_helper_is_resolved_when_installed`, `rejects_user_owned_and_relative_helpers`, `absent_clear_is_treated_as_success` |
| Locking | exclusive instance lock, release on drop, atomic writes | COVERED: `instance_lock_is_exclusive_and_released_on_drop`, `atomic_write_overwrites_and_leaves_no_temp_files` |
| Auth state machine | device-code polling states, client ID default/override | COVERED: `device_code_poll_state_machine`, `explicit_client_id_wins`, `blank_client_id_resolves_to_a_usable_default` |

## 3. Integration Test Matrix

| Scenario | Status |
|---|---|
| Create/save/load instances, restart restore | COVERED: `state_roundtrips_all_five_files` |
| Corrupt state quarantine + dangling reference repair | COVERED: `corrupt_file_is_quarantined_and_reported`, `dangling_references_are_repaired_on_load` |
| Newer schema refused, unreadable file is an error | COVERED: `newer_schema_is_refused_not_overwritten`, `unreadable_file_is_an_error_not_defaults` |
| Multi-file save rollback | COVERED: `failed_save_rolls_back_files_written_before_the_failure` (injected failpoint) |
| Launch history lifecycle | COVERED: `launch_start_row_is_hidden_until_the_launch_finishes`, `finish_without_a_start_row_still_records_the_launch` |
| Refresh single-flight | COVERED: `refreshes_of_one_account_are_serialized`, `local_accounts_do_not_take_the_refresh_slot` |
| Sign-in save-failure rollback | INSPECTED, NOT AUTOMATED: on `AuthSuccess` save failure the handler restores account/config snapshots (disk is rolled back by `save`), queues deletion of the orphaned new token, persists the marker with a config-only atomic write if the rollback save also fails, and reports a toast. Token cleanup takes the per-account refresh permit before deleting; an in-flight refresh defers deletion and leaves the marker for the startup retry. Requires the UI event loop; no automated race harness. |
| Shared cache reuse / missing-file-only install | PARTIAL: install path uses shared libraries/assets/versions and SHA1 skip; no dedicated integration test added in this session |
| Loader install (Fabric/Forge/NeoForge) | NOT RUN: implementation added (Fabric profile, Forge/NeoForge installer jar `--installClient`); no live loader install/launch verified in this session |
| Real Minecraft install + launch | LIVE PROBE: `examples/e2e_install_launch.rs` installed the real 1.21.1 tree (3,913 assets, 8 native jars) and launched it into `~/scratch/sparrow-e2e`. With `SPARROW_E2E_SECS=120` the log reached `Setting user`, `Backend library: LWJGL 3.3.3`, `OpenAL initialized`, texture atlas creation, and the process stayed alive the full 120 s (`E2E_LAUNCH_OK`, tips/t14). Not part of CI. |
| Device-code issuance | LIVE PROBE: `examples/auth_probe.rs` issued a real device code (`tips/t08`). Not part of CI. |
| Cancelled download cleanup, launch startup failure, instance duplication | PARTIAL: cleanup/duplication are covered by unit-level logic; no dedicated integration test. |
| Legacy Python data migration | NOT IMPLEMENTED |

## 4. GUI / UX Test Matrix

| Case | Status |
|---|---|
| Initial Home, nav, page switching (5 tabs) | MANUAL: nav includes HOME/INSTANCES/GAME INSTALLS/ACCOUNTS/SETTINGS; not re-verified in this session |
| Game Installs top-level tab | MANUAL: page present and routed; runtime not re-verified in this session |
| Create Instance wizard (name, MC version, loader, 3 labeled versions) | MANUAL: UI implemented; runtime not re-verified in this session |
| Empty Home / no installs | MANUAL |
| Account header, local vs MS labels | MANUAL |
| Skin panel (64×64 and default) with overlay layers | MANUAL; overlay rendering unit-tested (`overlay_layers_render_over_base_and_respect_transparency`), HD skins unit-tested |
| Settings Java detection | MANUAL: before/after screenshots (`tips/t12`) |
| Toast does not rebuild the page | MEASURED: `tips/t09` (0 full frames) |
| Keyboard focus, reduced motion | NOT AUTOMATED: windui provides focus handling; no dedicated test |
| Small window/high DPI/resize | MANUAL/PARTIAL: minimum 640×480 enforced (`min_size`); a 400×300 resize request clamped to 640×480 and the layout stayed usable (`~/scratch/sparrow-accounts-MUnw5K/minsize-400-request.png`). High DPI was not exercised. |
| Scroll on long instance lists | MANUAL: Instances/Settings long content scrolls; Home at 980×640 scrolls so the third recent launch is fully reachable; Accounts page stays fixed while its saved-account list scrolls internally (8 accounts verified, `~/scratch/sparrow-accounts-MUnw5K/*.png`) |

## 5. Security Tests
- Token redaction: Debug impls and logs; no tokens in JSON.
- No plaintext refresh token path (keyring only, explicit error otherwise).
- TLS: `https_only(true)` on every client; rustls verification default.
- Zip slip/traversal/symlink fixtures rejected.
- Device-code flow; no password collection.
- No live Microsoft account in automated tests; mock responses and fixtures only.
- Independent review: `docs/SECURITY-REVIEW.md` (findings S-01…S-08) with
  remediation table.

## 6. Performance / Size Checks
- UI: measured frame/CPU behaviour in `tips/t09`; skin render 0.79–0.81 ms at
  240×320 (`tips/t07`).
- Idle: no polling loops; no background work when nothing is happening.
- Release size: `docs/SIZE-REPORT.md`, enforced by `scripts/build-release.sh`.

## 7. Evidence Recording
Commands, exit codes, test counts and environment are recorded in the final
delivery report and in `docs/SIZE-REPORT.md`.
