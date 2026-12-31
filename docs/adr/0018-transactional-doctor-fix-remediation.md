# ADR-0018: Add transactional `doctor --fix` remediation under RAII rollback

**Status**: accepted
**Implementation**: complete (merged in #568).
**Date**: 2026-12-24
**Owner**: repository maintainer
**Depends on**: [Pillar I.2](../../CONTRACT.md) (Two-Phase Mutation & Atomic Rollback)

## Context

`cutver doctor --fix` appears as `[Planned]` in the
[Evolution Roadmap](../internals/design.md#evolution-roadmap), while `doctor` today is strictly
read-only (`crates/cutver-core/src/bump/exec/doctor.rs:23-51`, `src/cli/args/commands.rs:45-56`).

When `doctor` reports mechanical drift — secondary manifests lagging behind the primary version,
deprecated `cutver.toml` spellings defined in `crates/cutver-core/src/config/deprecations.rs`, or
internal dependency constraint drift once [ADR-0017](0017-reopen-adr-0002-workspace-dependency-cascade-and-independent-releases.md)
Phase 1 lands — maintainers currently fix files by hand. Manual edits risk collateral formatting
changes (violating Pillar II.1) or leaving a workspace half-updated if interrupted.

## Decision

Add an opt-in `--fix` mode to `cutver doctor` (supporting `--dry-run` simulation and `--json`
reporting) strictly bounded to **deterministic, mechanically unambiguous remediations** executed
inside Pillar I.2's two-phase RAII transaction.

### Eligible Remediations (Allowlist)

1. **Lockstep manifest version drift:** synchronize secondary `Lockstep` manifests to the primary
   source version using existing surgical `ManifestEditor` writes. Never modify `Independent`
   workspace members (ADR-0013, pending PR #522).
2. **Deprecated `cutver.toml` spellings:** rewrite keys listed in the single deprecations table
   (`crates/cutver-core/src/config/deprecations.rs`), preserving comments and key order where the
   TOML editor allows.
3. **Internal workspace dependency constraints (after ADR-0017 Phase 2):** apply computed surgical
   constraint updates for internal `path` + `version` mismatches when a single target version exists.

### Explicit Non-Goals (Fail Closed)

`doctor --fix` never:

- Rewrites Git history, creates/moves/deletes tags, stages files, commits, or pushes.
- Generates or edits release notes prose (`.github/releases/<tag>.md` or `CHANGELOG.md` narratives).
- Guesses a version when the primary manifest is missing, unparseable, or ambiguous.
- Attempts to repair malformed TOML/JSON syntax or invalid SemVer strings.

Conditions outside the allowlist are reported as unfixed drift/errors with actionable remediation
text (Pillar III.3), leaving the workspace clean.

### Transactional Safety & Surface Contract

- **Two-phase execution (Pillar I.2):** compute every surgical edit in memory and validate all
  target paths before writing a single byte. If any edit fails to parse or compute, abort with zero
  disk writes.
- **RAII rollback:** apply edits through `MutationTransaction` using `crate::atomic::write_atomic`
  (`crates/cutver-core/src/bump/exec/transaction.rs:5-10`). Any I/O failure restores all modified
  files to their exact pre-run bytes.
- **Dry-run first:** `doctor --fix --dry-run` prints planned diffs/actions without touching disk.
- **Exit codes & JSON:** return `0` when all detected drift is repaired (or none existed), `2` when
  non-fixable drift remains (including in `--dry-run`), and `1` on fatal errors. Add fix outcomes
  additively under `schemaVersion: 1` without renaming existing `DOCTOR_KEYS` (Pillar VII.2).
- **MCP parity:** expose `doctor --fix` in `cutver-mcp` as a mutating tool gated behind
  `elicitation/create` over the CLI `schemaVersion: 1` contract (`tests/engine_surface.rs`).

## Consequences

- Routine lockstep drift and deprecation migrations become one atomic, diff-preserving operation
  with full rollback and dry-run preview.
- `doctor` without `--fix` remains strictly read-only, preserving CI safety for health checks.
- Adding `--fix` reuses existing `ManifestEditor`, `deprecations.rs`, and `MutationTransaction`
  primitives rather than introducing parallel repair code (Pillar V.6).
- Because `doctor --fix` does not stage or commit changes, the user or CI pipeline stays in full
  control of reviewing `git diff` and deciding when to commit.

## Alternatives rejected

- **In-place edits without `MutationTransaction`** — violates Pillar I.2 and risks leaving partial
  updates across multi-manifest repositories on failure.
- **Auto-committing repairs inside `doctor`** — conflates health remediation with Git history
  mutation and surprises callers expecting a working-tree review step.
- **Auto-generating prose release notes or guessing primary versions** — introduces
  non-deterministic or fabricated content into release artifacts.

## Traceability

- Framework: [Pillar I.2](../../CONTRACT.md) and [Pillar VII.2](../../CONTRACT.md)
- Roadmap entry: [Evolution Roadmap](../internals/design.md#evolution-roadmap)
- Related workspace roadmap: [ADR-0017](0017-reopen-adr-0002-workspace-dependency-cascade-and-independent-releases.md)
- Existing doctor runner: `crates/cutver-core/src/bump/exec/doctor.rs`
- Existing deprecations table: `crates/cutver-core/src/config/deprecations.rs`
