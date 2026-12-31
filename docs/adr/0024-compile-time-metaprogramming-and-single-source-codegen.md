# ADR-0024: Compile-time metaprogramming and single-source contract codegen

**Status**: accepted
**Date**: 2026-12-31
**Owner**: repository maintainer
**Review date**: 2027-06-30
**Issue**: #500 (prerequisite), #564, #498, #267

**Implementation**: complete (`crates/cutver-macros`, `OPERATION_CATALOG`/`ERROR_CATALOG`, `crates/xtask` codegen emitting JSON Schemas and `@cutver/contract`, verified by `contract_codegen_parity`).

## Context

Cutver maintains multiple representations of the same contracts by hand: plugin capability enums
and dispatch tables across `cutver-pdk` and `cutver-core/src/plugin/dto.rs`, JSON Schema wrappers
in `crates/cutver-pdk/src/schema.rs`, machine-contract DTOs in the CLI crate (`#498`), error codes
and `What / Where / Fix` formatting (`CONTRACT.md` Pillar III.3), and domain newtype validation
(`#267`). Recent audits (`#564`) exposed 105 undocumented fields, response asymmetries, and a
protocol-stripping gap in `decode_answer` caused by this manual duplication.

At the same time, `syn`, `quote`, and `proc-macro2` are already present in `Cargo.lock` (used by
existing dev-dependencies and derives). A compile-time proc-macro crate adds zero runtime bytes to
the lean `default = []` build. However, `#500` documents a critical blind spot: the engine surface
gate (`crates/cutver-core/api-signatures.txt`) currently pins neither `impl Trait for Type` nor
items emitted by macros.

## Decision

Four rules.

1. **Close `#500` before introducing any proc-macro.**
   Extend `crates/cutver-core/api-signatures.txt` and `tests/api_signatures.rs` to record
   `impl Trait for Type` for public types and verify macro-expanded public items (for example via
   expanded AST verification or an explicit snapshot check). Adding `crates/cutver-macros` before
   `#500` lands is forbidden because it would create silent breaking-change blind spots.

2. **Introduce `crates/cutver-macros` strictly for declarative boundaries.**
   Add a compile-time `proc-macro = true` workspace crate (`cutver-macros`) that contributes zero
   runtime dependencies and zero bytes to `default = []`. Draw a hard boundary:
   - **Generated via macros**: wire contracts, capability registries, operation catalogs, error
     catalogs, event envelopes, validated domain newtypes, and transport binding metadata.
   - **Hand-written plain Rust**: domain algorithms (`semver_bump`, `cascade`, `changelog`,
     `atomic`, transaction rollback logic) remain explicit and readable without macro indirection.

3. **Standardize five metaprogramming pillars as single sources of truth.**

   | Pillar | Macro / tool | Generates and enforces at compile time |
   | :--- | :--- | :--- |
   | Plugin contracts | `#[cutver_capability]` (`cutver-pdk`) | Single declaration per capability emitting `Capability`, `PluginOperation`, `PluginCall`, discriminated `TypedPluginInvocation` (`oneOf` JSON Schema), typed `host.invoke::<Op>(&req)` with protocol-stripping `decode_answer` and `deny_unknown_fields`, and auto-registration in `PluginContractSchema` (resolves `#564`). |
   | Operation catalog | `#[cutver_op]` (`cutver-core`) | Single declaration of `id`, `noun`, `verb`, `mutating`, `requires_authorization`, `feature_gate`, `Input`, and `Output`. Emits `OPERATION_CATALOG`, compile-time `AuthorizedPlan` and fail-closed feature wrappers, `cutver-mcp` tool specs, and `cutver-host` IPC/HTTP bindings. |
   | Errors and events | `#[derive(CutverError)]`, `#[derive(CutverEvent)]` | Requires stable `CutverErrorCode`, `exit_code`, and `What / Where / Fix` fields at compile time (Pillar III.3) plus `ERROR_CATALOG`; requires `EventTier` (`Lifecycle` vs `Stream`) and `RunPhase` for `EventEnvelope` ([ADR-0023](0023-cutver-core-platform-ports-operations-and-event-sink.md)). |
   | Domain newtypes | `#[derive(CutverDomainType)]` | Emits `Display`, `AsRef`, `JsonSchema`, and validated `Deserialize` routed through `TryFrom` for `TagName`, `TagPrefix`, `CommitSha`, `ManifestPath`, `PluginName`, `Channel`, `PlanDigest`, and `RunId` (resolves `#267`). |
   | Multi-language codegen | `cargo xtask codegen` (dev-only, `schema` feature) | Generates and CI-verifies `cutver-plugin-contract.schema.json`, `cutver-config.schema.json`, `cutver-machine-contract.schema.json`, and the `@cutver/contract` TypeScript package (DTOs, discriminated `EngineEvent`, `CutverErrorCode`, and `CutverTransport` interface for Angular 22+), resolving `#498`. |

4. **Verify generated artifacts fail-closed in CI without runtime bloat.**
   The `schema` feature and `xtask codegen` stay strictly outside `default = []` and release
   binaries. CI runs `codegen --check` (or equivalent diff verification) alongside the expanded
   `tests/api_signatures.rs` and `tests/plugin_wire_contract.rs` gates so any unregenerated schema
   or TypeScript drift fails the pull request immediately. `tests/lean_dependency_graph.rs`
   continues pinning the lean runtime graph.

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| Keep manual DTOs, schemas, and registries | Zero macro compile time | **rejected**: already caused `#564` drift (105 undocumented fields) and blocks single-source TypeScript generation |
| External IDL (Protobuf / OpenAPI / WIT) as source | Language-neutral authoring | **rejected**: duplicates Rust domain types, complicates `serde` invariants, and cannot enforce `AuthorizedPlan` type-states in Rust |
| Apply macros broadly inside domain algorithms | Fewer lines in domain modules | **rejected**: obscures review and debugging of safety-critical mutation and SemVer logic |
| **This record**: narrow proc-macros at boundaries + `xtask codegen` after `#500` | Moderate macro maintenance in one crate | **proposed** |

## Consequences

- **Easier**: adding a plugin operation, engine command, error code, or event updates schema,
  dispatch, authorization checks, MCP tool metadata, and `@cutver/contract` TypeScript types from
  one Rust declaration.
- **Easier**: Pillar III.3 (`What / Where / Fix`) and validated deserialization (`TryFrom`) become
  compiler-enforced instead of review-only judgements.
- **Easier**: `default = []` gains zero runtime bytes because `cutver-macros` executes only at
  compile time and `xtask codegen` is dev-only.
- **Harder**: `#500` must land first, and `cutver-macros` needs focused compile-fail tests so
  malformed attribute diagnostics stay clear for contributors.
- **Harder**: incremental compile times in `cutver-core` and `cutver-pdk` must be measured once the
  proc-macro crate lands (Pillar VI.4).

## Traceability

- Prerequisite: `#500` (pin `impl Trait for Type` and macro-expanded items in `api-signatures.txt`).
- Related issues: `#564` (plugin schema hardening and `decode_answer` protocol stripping), `#498`
  (engine-owned machine-contract DTOs), `#267` (single authority newtypes), `#555` (virtual
  workspace hosting `crates/cutver-macros`).
- Existing anchors: `crates/cutver-pdk/src/schema.rs`, `crates/cutver-core/src/plugin/dto.rs`,
  `crates/cutver-core/Cargo.toml` (`syn`, `quote`, `proc-macro2` already in `Cargo.lock`),
  `tests/plugin_wire_contract.rs`, `tests/lean_dependency_graph.rs`.
- Related ADRs: [ADR-0023](0023-cutver-core-platform-ports-operations-and-event-sink.md),
  [ADR-0025](0025-cutver-app-dual-architecture-and-embedded-host.md).
- Contract boundaries: [CONTRACT.md](../../CONTRACT.md) Pillars III.1, III.3, IV.3, VI.1, VI.4,
  and VII.1.
