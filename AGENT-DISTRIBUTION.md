# AGENT-DISTRIBUTION.md: Sparrow Launcher

## 1. Agent Structure
- **Main Orchestrator (vAgent):** owns planning, scope, contracts, integration, shared-file edits, builds, final verification, and user reporting. Does not bulk-implement all subsystems.
- **Implementation agents (specialists):** own assigned workstreams/files only; produce code/tests/docs within scope.
- **Independent reviewers:** separate agents per workstream; review actual diff/code/tests; no code edits unless explicitly reassigned as fixer and then re-reviewed by another reviewer.
- **Final audit reviewers:** independent wave over entire repo before Phase 7 delivery.

## 2. Responsibilities
| Role | Responsibilities | Must not do |
|---|---|---|
| Orchestrator | Phase gates, task DAG, shared contracts, dependency decisions, Cargo.toml/main.rs/shared model integration, CI/build/size verification, final report | Silent scope expansion; accept unverified claims; overwrite user work |
| Implementation agent | Implement owned files, tests, docs updates, evidence report | Edit unowned shared files without orchestrator; weaken tests/security; fake verification |
| Reviewer | Adversarial code review, findings with file:line/impact/fix, verdict | Implement fixes in same reviewer pass; rubber-stamp |
| Fix agent (usually original impl or reassigned) | Fix confirmed findings minimally | Ignore findings; broaden scope |

## 3. Workstream Ownership (planned)
| Workstream | Scope | Primary file ownership |
|---|---|---|
| A - GUI/App Experience | App shell, nav, Home, Manage Games, Manage Instances, Settings, dialogs, wizard UI, animations, keyboard/focus, visual consistency | `src/ui/`, `src/app/` (UI-facing parts as contracted) |
| B - Domain/Persistence | Domain models, serialization, config, storage paths, migrations, validation, legacy migration | `src/domain/`, `src/persistence/` |
| C - Auth/Profiles | Microsoft auth, Xbox/Minecraft chain, entitlement, account mgmt, token refresh, secure storage, profile/skin cache | `src/services/authentication/`, `src/services/skins/`, `src/platform/secure_storage.rs` |
| D - Minecraft Install/Launch | Version manifests/metadata, libs/assets/downloads, checksums, natives extraction, Java detection, install, launch, diagnostics | `src/services/minecraft/`, `src/services/java/` |
| E - Platform/Testing/Packaging | Windows/Linux integration, browser/fs/process, CI, packaging, perf/size measurements, cross-platform tests | `src/platform/` (except secure_storage.rs during C ownership), `.github/workflows/`, `tests/`, `docs/` |

## 4. Parallel Execution Strategy
- Phase 0-2: orchestrator-led audits/contracts; scouts/read-only explorers in parallel.
- Phase 3: up to 5 implementation agents active concurrently, each on disjoint ownership. Reviewers start as deliverables complete, up to 5 concurrent reviewers (total active <=10).
- Integrate in dependency order: shared domain/contracts first, then services/UI, then platform/CI/packaging.
- No dependent workstream starts on unstable contracts. If contract changes, orchestrator pauses affected agents and reissues brief.

## 5. File Ownership Rules
- One writer per file at a time. Shared/high-conflict files owned by orchestrator: `Cargo.toml`, `Cargo.lock`, `src/main.rs`, `src/lib.rs` (if used), shared `src/domain/errors.rs` or common error/types modules, central app state wiring, CI workflow top-level integration.
- Workstream agents propose shared changes via patch/report; orchestrator applies/integrates.
- Use git worktrees only if needed and after verifying tool support; otherwise strict ownership in main workspace.

## 6. Integration Contracts
- Contracts defined before Phase 3 implementation: domain types, IDs, error enum/result conventions, service traits/interfaces, persistence schema versions, event/channel messages, path layout, download/install/launch state models.
- All agents use same model names/field semantics. No duplicate incompatible models.
- Interface changes require orchestrator approval + contract doc update + impacted agent notification.

## 7. Reviewer Assignments
- Each implementation workstream gets an independent reviewer (different agent/session/model where possible).
- Reviewer receives: task brief, acceptance criteria, diff/file list, relevant docs/contracts, test commands/results.
- Reviewer cannot be implementation agent for same slice. After fixes, same or another independent reviewer re-verifies.

## 8. Review Requirements
- Inspect actual code and tests; run/read relevant checks where possible.
- Findings format: `[severity blocker|major|minor|nit] [confidence high|medium|low] path:line - issue; impact; concrete fix`.
- Check: correctness, auth/security, path traversal/zip slip, token handling, persistence corruption, race/deadlock, unbounded jobs, leaks, process handling, UI clipping/responsiveness, missing null/error handling, dependency bloat, size regressions, platform behavior, docs accuracy.
- Verdict: `APPROVE`, `NOTES`, or `CHANGES`. `CHANGES` blocks completion.

## 9. Conflict Resolution
- Orchestrator resolves interface/file conflicts. Technical disagreements decided by evidence: spec compliance, security, correctness, measured size/perf, maintainability.
- If agents disagree, both provide options/tradeoffs; orchestrator records decision in docs/ARCHITECTURE.md or task ledger.

## 10. Testing Responsibilities
| Area | Primary owner | Reviewer/Verifier |
|---|---|---|
| Unit tests for owned module | Implementation agent | Workstream reviewer |
| Integration tests | Workstream E + owning service agent | Independent reviewer/orchestrator |
| GUI/screenshot tests | Workstream A/E | Reviewer + orchestrator |
| Security tests/checks | Workstream C/D/E | Security-focused reviewer |
| Size/perf measurements | Workstream E/orchestrator | Orchestrator final verification |

## 11. Build Responsibility
- Orchestrator owns final build commands, release artifacts, size measurement, and packaging verification.
- Workstream agents run focused checks for their scope and report exact commands/results.

## 12. Final Verification Procedure
- All workstream reviews approved.
- Run: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release` (and target-specific commands).
- Measure Windows/Linux release executable sizes.
- Run GUI smoke/manual checks where possible; document untested platforms as BLOCKED/not run.
- Final independent audit wave over entire repo; fix+re-review confirmed defects.
- Update docs to reality; produce final report.

## 13. Agent-Count Limits
- **Hard max concurrent agents:** 10.
- **Hard max total agents across entire development session:** 100.
- Default scheduling: <=5 implementation + <=5 reviewers concurrently. Reuse agents/sessions where possible; do not spawn agents for trivial work.

## 14. Failure and Reassignment Procedures
- Agent failure/no progress after 2 retries with changed approach: orchestrator narrows task, reassigns, or implements directly.
- Blocked by missing external dependency/credential/platform toolchain: mark BLOCKED with exact unblocker; continue non-blocked work.
- Conflicting/low-quality output: reject, request specific fixes; if repeated, replace agent and preserve verified artifacts only.
- Any security/data-loss finding: stop affected release path until fixed or explicitly risk-accepted by user (not default).
