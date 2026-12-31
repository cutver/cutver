# ADR-0015: Add `check.v1` capability for pluggable doctor and preflight diagnostics

**Status**: accepted (implemented in `cutver-pdk`, `cutver-core`, and `cutver-cli`)
**Date**: 2026-12-24
**Owner**: repository maintainer
**Depends on**: [Pillar VII.1](../../CONTRACT.md) (ADR-ratified capability contracts)

## Context

`cutver doctor` currently runs built-in manifest drift checks, optional changelog and release-notes
checks, and plugin load checks (`crates/cutver-core/src/bump/exec/doctor.rs:23-51`,
`src/cli/doctor.rs:25-100`). Projects that want additional checks today have only two options:

1. Add shell commands under `[preflight]` (`crates/cutver-core/src/preflight.rs`), which return an
   exit code and raw stderr rather than typed findings, remediation text, or `doctor --json` entries.
2. Propose adding project- or ecosystem-specific policy rules directly inside `cutver-core`, which
   expands the core maintenance surface and conflicts with the minimal-core goal.

At the same time, structural invariants that depend on deterministic workspace graphs or atomic
release state do not belong in plugins — they belong in `cutver-core`. This ADR draws that boundary
and defines a read-only `check.v1` capability for organization, team, and niche ecosystem checks.

## Core vs. Plugin Boundary

| Guard kind | Owner | Reason |
| :--- | :--- | :--- |
| Internal workspace dependency consistency | `cutver-core` | Evaluates generic dependency edges supplied by built-in adapters or `manifest.v1` plugins |
| Workspace dependency DAG / cycle detection | `cutver-core` | Pure graph invariant over ecosystem-agnostic package edges ahead of any cascade |
| Deterministic lockfile agreement | `cutver-core` | Compares declared package versions against lockfile projections supplied by adapters or plugins |
| License, SBOM, commit-ticket, docs-link, or team-policy rules | `check.v1` plugin | Project-specific policy with independent evolution and zero core dependency cost |

`scripts/lock-agreement.sh` remains the pre-cargo CI bootstrap gate for `cutver` itself because
`cargo --locked` fails before `cutver` can compile when its own `Cargo.lock` is stale.

## Decision

Introduce a new read-only capability, `Capability::CheckV1` (`"check.v1"`), in `cutver-pdk` and
`cutver-core` so external plugins can contribute structured diagnostics to `doctor`, `plan`, and
Phase 1 of `bump`.

### Proposed Wire Contract (`check.v1`)

One operation, `inspect`, runs strictly read-only with an explicit `root_dir` (Pillar IV.7):

```text
Request  (inspect): { root_dir, version, tag_name, channel, phase, dry_run, files }
Response (inspect): { check_id, status, findings[], gate_verdict? }
```

Each finding carries:

- `status`: `"ok" | "drift" | "error" | "skipped"` (typed enum, no free-form severity strings).
- `code`: stable plugin-scoped identifier (for example `"license/missing-spdx"`).
- `message`: what failed and why.
- `subject_path`: repository-relative forward-slash path when applicable (Pillar II.3).
- `remediation`: actionable next step (Pillar III.3).

### Execution, Exit Codes & Machine Output

- **Phases.** `check.v1` plugins declare which phases they run in (`doctor`, `plan`, `pre_bump`).
  During `bump`, they run in Phase 1 (in-memory compute, before any `MutationTransaction` opens),
  failing closed before a single file is modified (Pillar I.2 and VI.3).
- **Zero write authority.** `check.v1` grants no filesystem write permission and runs inside the
  existing sandboxed WASM or bounded-timeout process driver (Pillar VI.2).
- **Exit codes.** Plugin `drift` maps to exit code `2` in `doctor` and blocks `bump` unless the
  check is explicitly declared advisory; plugin fatal failure or timeout maps to exit code `1`.
- **Additive JSON contract.** `doctor --json` surfaces results in a dedicated additive field (such
  as `plugin_checks`) under `schemaVersion: 1`, leaving the existing `DOCTOR_KEYS` and deprecation
  `warnings` channel untouched (Pillar IV.2 and VII.2).
- **Optional gate verdict.** When configured alongside `[gates]`
  (`crates/cutver-core/src/config/gates/store.rs:27-51`), a `check.v1` plugin may emit a structured
  verdict for auditability; the host owns writing any attestation record.

## Consequences

- Teams gain typed, machine-readable policy checks in `doctor`, `plan`, and `bump` without adding
  dependencies or organization rules to `cutver-core`.
- Core workspace invariants stay fast, offline, and enforced identically across all repositories.
- Implementing `check.v1` requires a `cutver-pdk` minor bump, wire-contract fixtures
  (`tests/plugin_wire_contract.rs`), a `cutver-core` API snapshot update, and additive JSON schema
  tests (`tests/schema_compat.rs`).
- Because plugins execute sequentially or within read-only bounds, misconfigured slow checks can
  extend `doctor` runtime; timeouts remain mandatory and fail closed.

## Alternatives rejected

- **Shell `[preflight]` commands only** — sufficient for build/test commands, but cannot emit typed
  `doctor --json` findings, `subject_path`, or separate `drift` vs. fatal exit codes.
- **Implementing policy checks via `lifecycle.v1` `on_pre_bump`** — runs only during `bump`, so
  `doctor` and `plan` remain blind to issues until release time, and carries no structured finding
  schema.
- **Bundling team policy rules inside `cutver-core`** — violates minimal dependency footprint
  (Pillar IV.3) and forces core releases for organization-specific rule tweaks.

## Traceability

- Framework: [Pillar VII.1](../../CONTRACT.md)
- Existing doctor runner: `crates/cutver-core/src/bump/exec/doctor.rs` and `src/cli/doctor.rs`
- Existing preflight runner: `crates/cutver-core/src/preflight.rs`
- Existing attestation store: `crates/cutver-core/src/config/gates/store.rs`
