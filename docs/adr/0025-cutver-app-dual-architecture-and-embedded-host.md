# ADR-0025: Dual-architecture cutver-app over native embedded cutver-core

**Status**: proposed
**Date**: 2026-12-31
**Owner**: repository maintainer
**Review date**: 2027-06-30
**Issue**: #498 (prerequisite for single-source DTOs)

**Implementation**: planned as Wave 4 in dedicated sibling repository `cutver/cutver-app`.

## Context

`cutver-core` ([ADR-0007](0007-publish-the-engine-as-cutver-core.md)) was extracted as a
`clap`-free Rust library so sibling consumers can embed the release engine directly. `cutver-mcp`
([ADR-0010](0010-expose-cutver-through-a-sibling-mcp-binary.md)) deliberately wraps the installed
CLI binary because machine-contract DTOs still live in the CLI crate (`#498`).

Operators managing multi-repo fleets, monorepos, cryptographic gates, and plugin capability grants
need a visual Release Engineering Cockpit that complements the CLI, CI actions, and MCP server. At
the same time, `cutver/cutver` must keep its `default = []` dependency graph and `Cargo.lock`
strictly lean and free of Node.js, Angular, or desktop WebView toolchains.

## Decision

Four rules.

1. **Host `cutver-app` in a dedicated sibling repository (`cutver/cutver-app`).**
   Keep all frontend, desktop packaging, and server-runtime dependencies completely outside
   `cutver/cutver`. `cutver-app` consumes `cutver-core` as a versioned dependency and consumes the
   generated `@cutver/contract` TypeScript package from
   [ADR-0024](0024-compile-time-metaprogramming-and-single-source-codegen.md).

2. **Use a 4-layer dual architecture sharing one transport-agnostic Rust host.**
   Support both local-first desktop and remote/team web deployments without duplicating UI logic:

   | Layer | Location | Responsibility |
   | :--- | :--- | :--- |
   | 1. Engine | `cutver-core` (embedded) | Linked 100% natively in-process with opt-in features (`plugins`, `git-gix`, `attest-verify`, `attest-sigstore`, `forge-*`). No external `cutver` CLI binary required on `PATH`. |
   | 2. Host | `crates/cutver-host` | Transport-agnostic coordinator owning per-repo exclusive locks (Pillar I.3), `PlanDigest -> AuthorizedPlan` enforcement, `EventSink` over `spawn_blocking` to broadcast + `RunState` snapshot with `seq`, zeroized `SecretProvider` (OS Keyring on desktop, OIDC/Vault on server), and `WorkspaceFs` in-memory diff previews. |
   | 3. Shells | `apps/desktop` (Phase 1) and `apps/server` (Phase 2) | Thin transport adapters: Tauri v2 IPC + event emitter for local desktop, and Axum REST + SSE (`Last-Event-ID`) + authentication for self-hosted/team web mode. |
   | 4. UI | `apps/web` (Angular 22+) | Standalone frontend using Angular Signals, Router, Forms, and strict templates. Talks exclusively through `InjectionToken<CutverTransport>` (`TauriCutverTransport` or `HttpSseCutverTransport`) typed by `@cutver/contract`. |

   The frontend never touches the filesystem, Git, or secrets directly, and cannot forge an
   `AuthorizedPlan`: authorization tokens are minted only by `cutver-host` after explicit human
   confirmation bound to the exact plan digest. `ProcessOutput` lines are frame-batched before
   updating Angular Signals so high-volume logs never stall rendering.

3. **Constrain product scope to a Release Engineering Cockpit.**
   `cutver-app` is explicitly **not** a generic Git client (no staging, rebase, merge, or branch
   management UI). Its five core surfaces are:
   - **Multi-repo and monorepo fleet**: lockstep/independent member versions, unreleased commits,
     `doctor` health, and manifest drift backed by `git-gix` local reads.
   - **Two-phase release workbench (`Plan -> Authorize -> Apply -> Publish`)**: in-memory plan
     computation, byte-exact diff inspection, changelog/notes preview, digest-bound human approval,
     and live timeline of hooks, tags, publishes, and rollback traces.
   - **Gates and attestations**: offline verification (`attest-verify`), Sigstore/OIDC signing
     (`attest-sigstore`), and audit inspection.
   - **Plugins and configuration**: `cutver/registry` catalog, explicit capability grant inspection
     (Pillar VI.2, zero ambient authority), guided validated `cutver.toml` editing, and
     transactional `doctor --fix`.
   - **Agent approval bridge (Phase 2)**: surfaces human-in-the-loop approval cards for plans
     proposed by agents over `cutver-mcp`, unifying CLI, CI, agents, and UI under one type-state.

4. **Sequence platform implementation across four waves.**
   - **Wave 1 (Foundations)**: `#555` (virtual workspace `crates/cutver-cli`), `#267` (single
     authority newtypes and config resolution), `#500` (pin trait impls and macro expansions in
     `api-signatures.txt`).
   - **Wave 2 (Metaprogramming and contracts)**: `crates/cutver-macros`, `#564` (strict PDK schema
     and `decode_answer` protocol stripping), `#498` (engine DTOs, `EventEnvelope`, `xtask codegen`
     emitting JSON Schemas and `@cutver/contract`).
   - **Wave 3 (Ports and security)**: nine `cutver-core::ports` traits, AST I/O gate, `PlanDigest`
     enforcement, `#563` (`GitPort`/`git-gix`), `#561` (`AttestationPort`/`gate verify`), `#360`
     (`config init` defaults and schema).
   - **Wave 4 (Platform commands and app)**: `workspace`, `manifest`, `release apply/status/commits/rollback`,
     `doctor --fix`, and bootstrapping `cutver/cutver-app` (Tauri v2 + Angular 22+).

   Non-blocking tracked items run independently: `#556` (dogfood `v2.4.0` in `cutver.toml` once
   `github-publish 0.4.0` ships) and `#29` (Helm `Chart.yaml` as a `manifest.v1` plugin).

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| Wrap the `cutver` CLI binary (as in ADR-0010) | Zero DTO migration | **rejected**: requires CLI on `PATH`, loses `git-gix` speed, `EventSink` granularity, `WorkspaceFs` overlays, and `SecretProvider` |
| Desktop-only Tauri app with direct IPC calls | Simpler initial shell | **rejected**: locks the Angular UI to Tauri, blocking self-hosted team and MCP approval-bridge mode |
| Web-only daemon without desktop shell | Works over SSH/WSL natively | **rejected**: weakens local-first UX, OS Keyring integration, and zero-setup desktop adoption |
| Live inside `cutver/cutver` monorepo | One repo for CI | **rejected**: pollutes `Cargo.lock` and CI matrix with Node, Angular, and WebView dependencies |
| **This record**: sibling repo, dual host, Angular 22+ DI transport, embedded `cutver-core` | Requires `#498` DTO extraction first | **proposed** |

## Consequences

- **Easier**: desktop and web modes share one Angular 22+ UI and one `cutver-host` crate with zero
  duplicated release logic.
- **Easier**: `cutver/cutver` stays pure-Rust, fast to compile, and lean (`default = []`).
- **Harder**: requires promoting CLI JSON DTOs into `cutver-core::contract` (`#498`) and shipping
  `@cutver/contract` ([ADR-0024](0024-compile-time-metaprogramming-and-single-source-codegen.md))
  before `cutver-app` can bind end-to-end.

## Traceability

- Related issues: `#498` (engine-owned machine-contract DTOs), `#555`, `#267`, `#500`, `#564`,
  `#563`, `#561`, `#360`, `#556`, `#29`.
- Related ADRs: [ADR-0007](0007-publish-the-engine-as-cutver-core.md),
  [ADR-0010](0010-expose-cutver-through-a-sibling-mcp-binary.md),
  [ADR-0023](0023-cutver-core-platform-ports-operations-and-event-sink.md),
  [ADR-0024](0024-compile-time-metaprogramming-and-single-source-codegen.md).
- Contract boundaries: [CONTRACT.md](../../CONTRACT.md) Pillars I.1, I.3, I.4, VI.2, VI.4, and
  VII.1.
