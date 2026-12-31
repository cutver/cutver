# ADR-0023: Centralize platform engine ports, operations, real-time events, and CLI taxonomy

**Status**: accepted
**Date**: 2026-12-31
**Owner**: repository maintainer
**Review date**: 2027-06-30
**Issue**: #498 (plus #561, #563, #360, #267, #555)

**Implementation**: complete on `feat/platform-ports-engine-and-codegen` (all 9 ports, `CutverEngine`, `PolicyEngine`, `PlanDigest`, `WorkspaceLock`, `EventSink`, `--events jsonl`, `DIRECT_IO_EDGES = 0`, and full CLI/MCP parity).

## Context

`cutver-core` currently exposes three public boundary traits (`ManifestEditor`, `PluginDriver`, and
`Transport`) while callers still reach directly into `std::process::Command`, `std::env::var`, and
`std::fs` across modules. Response DTOs for machine output remain rendered inside the CLI crate
(`#498`), leaving sibling consumers (`cutver-mcp` and the planned `cutver-app`) without a single
authoritative engine facade.

As Cutver evolves into a modular release platform (see [CONTRACT.md](../../CONTRACT.md)), three
pressures converge:

- **Authority fragmentation**: each adapter (CLI, MCP, desktop/server host) risks reimplementing
  authorization checks, lock discipline, or error shapes unless `cutver-core` owns them.
- **No structured event stream**: long-running hooks, preflight checks, and publishes emit text or
  wait until completion, preventing live progress updates in terminals, CI logs, MCP, and GUIs
  without dragging an async runtime (`tokio`) into the lean `default = []` build.
- **CLI surface growth**: new platform capabilities (monorepo graphs, surgical manifest edits,
  end-to-end verification, policy checks) need a predictable home under the noun-verb rule of
  [ADR-0008](0008-group-the-command-surface-by-noun.md) without inflating first-level commands.

## Decision

Five rules.

1. **Expose a centralized `CutverEngine<Ports>` facade in `cutver-core`.**
   All platform operations execute through `CutverEngine<Ports>` so the CLI, `cutver-mcp`, and
   `cutver-app` share one canonical implementation. Core engine additions include:
   - `release apply` (executes a precomputed plan strictly bound to its digest),
   - `release rollback` (local-only, refuses if commit/tag already reached a remote, Pillar II.2),
   - `release commits` (structured Conventional Commits with scopes, breaking flags, and mailmap),
   - `workspace` (`inspect`, `graph`, `affected`, `plan_all`) for monorepos,
   - `manifest` (`list`, `check`, `set`, `diff`) with pure in-memory unified diffs,
   - `audit` / `verify` (single `AuditReport` covering tags, manifests, gates, notes, and plugins),
   - `doctor --fix` transactional remediation (see [ADR-0018](0018-transactional-doctor-fix-remediation.md)),
   - `PolicyEngine` over `[policy]` rules (allowed branches per channel, freeze windows, minimum
     gates, mandatory commit/tag signatures), cooperating with `check.v1`
     ([ADR-0015](0015-check-v1-capability-for-pluggable-doctor-and-preflight-guards.md)) and
     `publish.v1` ([ADR-0016](0016-publish-v1-capability-for-typed-registry-publishers.md)).

2. **Consolidate nine hexagonal ports under `crates/cutver-core/src/ports/`.**
   Alongside existing `ManifestEditor`, `PluginDriver`, and `Transport`, standardize:
   - `GitPort` (`GitReader`, `GitWriter`, `HybridGitAdapter`, [ADR-0022](0022-hybrid-gix-git-adapter.md)),
   - `WorkspaceFs` (abstracts atomic writes and enables in-memory diff overlays),
   - `ProcessExecutor` (timeouts, cancellation, explicit working directory, strict env allowlist),
   - `EventSink` paired with `CancellationToken` (`Arc<AtomicBool>`),
   - `SecretProvider` (scoped, zeroized credentials from keyring, OIDC, env, or Vault),
   - `Clock` (deterministic timestamps for changelogs, tests, and audit records),
   - `AttestationPort` ([ADR-0021](0021-tamper-resistant-gate-attestations-with-sigstore-and-dsse.md)),
   - `ForgePort` (unifies `forge.v1` plugins and optional native forge adapters),
   - `PublisherPort` (unifies `publish.v1` plugins, registry adapters, and shell commands).

   Extend `tests/engine_surface.rs` with an AST gate banning direct `std::process::Command`,
   `std::env::var`, and `std::fs::write` outside `crates/cutver-core/src/ports/`, making I/O
   authority auditable at one chokepoint.

3. **Promote `PlanDigest -> AuthorizedPlan`, `WorkspaceLock`, and `MutationTransaction` into core.**
   Generalize the [ADR-0010](0010-expose-cutver-through-a-sibling-mcp-binary.md) type-state into
   `cutver-core`: a canonical SHA-256 `PlanDigest` binds human or CI approval to exact `HEAD`, tree
   state, and diffs, failing closed if the repository drifts before execution. All mutating commands
   (`bump`, `promote`, `apply`, `doctor --fix`, `manifest set`, `config init`/`migrate`,
   `gate add`/`remove`) share one `WorkspaceLock` and RAII `MutationTransaction`.

4. **Stream real-time events via synchronous `EventSink` (zero `tokio` in `cutver-core`).**
   Define a minimal, allocation-light port with no async runtime dependency:

   ```rust
   pub trait EventSink: Send + Sync {
       fn emit(&self, event: EngineEvent);
   }
   ```

   Every event wraps into a canonical `EventEnvelope` carrying `run_id`, monotonic `seq: u64`,
   `ts` (from `Clock`), `repo` key, `phase` (`LoadConfig`, `InspectGit`, `ComputePlan`, `Preflight`,
   `AwaitAuth`, `Apply`, `Hooks`, `Git`, `Publish`, `Rollback`, `Finished`), and tagged `kind`.
   Backpressure uses two tiers: `Lifecycle` events (`RunStarted`, `PhaseChanged`, `PlanComputed`,
   `Warning`, `RollbackTriggered`, `RunFinished`) are never dropped and update an in-memory
   `RunState` snapshot for reconnects, while `ProcessOutput` lines use a bounded ring buffer with
   per-line caps so verbose hooks never stall control events or UIs.

   Transport projections share the same envelope: CLI human progress (plus opt-in `--events jsonl`
   on stderr keeping `--json` stdout untouched), Tauri IPC events, Axum SSE with `Last-Event-ID`,
   and MCP progress notifications. Async hosts execute `CutverEngine` inside `spawn_blocking` and
   inject a lock-free broadcast sink.

5. **Extend the [ADR-0008](0008-group-the-command-surface-by-noun.md) CLI taxonomy with two new nouns.**
   Keep the first level strictly noun-scoped. Add verbs to existing nouns and introduce only
   `workspace` and `manifest` at the root (avoiding a `version` noun that collides with
   `--version`, and keeping `serve` outside the lean CLI binary):

   | Noun | Status | Planned verbs / flags |
   | :--- | :--- | :--- |
   | `gate` | existing | `verify`, `inspect`, `trust` (alongside `add`, `remove`, `list`, `attest`) |
   | `config` | existing | `show`, `validate`, `schema`, `migrate`, `completions` (alongside `init`) |
   | `release` | existing | `apply`, `status`, `commits`, `verify`, `rollback` (alongside `bump`, `plan`, `promote`, `publish`, `notes-sync`) |
   | `changelog` | existing | `render` (alongside `latest`, `show`, `open`) |
   | `plugin` | existing | `verify`, `check` (alongside `list`, `add`, `restore`, `update`, `info`, `search`, `schema`, `remove`) |
   | `repo` | existing | `info` (alongside `open`) |
   | `doctor` | existing | `--fix` transactional remediation (alongside `--check-changelog`, `--check-notes`, `--json`) |
   | `workspace` | new | `list`, `graph`, `affected` |
   | `manifest` | new | `list`, `check`, `set` |

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| Add `tokio` async traits to `cutver-core` | Native async streams inside the engine | **rejected**: bloats `default = []`, forces async on CLI and simple embedders |
| Per-adapter orchestration (CLI/MCP/App) | Faster short-term slices | **rejected**: duplicates guards, locks, and error semantics across consumers |
| Add top-level `forge`, `publish`, `serve`, `version` | Short command names | **rejected**: violates ADR-0008 noun discipline and bloats the lean binary |
| **This record**: centralized ports, sync `EventSink`, two new nouns | Upfront port seam and AST gate | **proposed** |

## Consequences

- **Easier**: CLI, `cutver-mcp`, and `cutver-app` execute identical guards, locks, digests, and
  event shapes with zero `tokio` cost in `default = []`.
- **Easier**: deterministic tests swap `Clock`, `WorkspaceFs`, `ProcessExecutor`, and `EventSink`
  without spawning processes or mutating global state.
- **Harder**: requires migrating direct I/O sites into `ports/` under the new AST gate and moving
  response DTOs from the CLI crate into `cutver-core::contract` (`#498`).

## Traceability

- Related issues: `#498` (engine machine-contract DTOs), `#561` (ADR-0021 attestations), `#563`
  (ADR-0022 hybrid `gix`), `#360` (`config init` defaults and schema), `#267` (single authority
  newtypes), `#555` (virtual workspace layout).
- Related ADRs: [ADR-0008](0008-group-the-command-surface-by-noun.md),
  [ADR-0010](0010-expose-cutver-through-a-sibling-mcp-binary.md),
  [ADR-0015](0015-check-v1-capability-for-pluggable-doctor-and-preflight-guards.md),
  [ADR-0016](0016-publish-v1-capability-for-typed-registry-publishers.md),
  [ADR-0018](0018-transactional-doctor-fix-remediation.md),
  [ADR-0021](0021-tamper-resistant-gate-attestations-with-sigstore-and-dsse.md),
  [ADR-0022](0022-hybrid-gix-git-adapter.md),
  [ADR-0024](0024-compile-time-metaprogramming-and-single-source-codegen.md),
  [ADR-0025](0025-cutver-app-dual-architecture-and-embedded-host.md).
- Contract boundaries: [CONTRACT.md](../../CONTRACT.md) Pillars I.1, I.3, I.4, II.2, III.3, VI.4,
  and VII.1.
