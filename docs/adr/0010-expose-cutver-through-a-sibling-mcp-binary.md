# ADR-0010: Expose cutver through a sibling `cutver-mcp` binary that drives the machine contract

**Status**: accepted
**Date**: 2026-12-12
**Owner**: repository maintainer
**Review date**: 2027-06-12
**Issue**: #324

## Context

An agent that wants to cut a release with `cutver` today spawns a shell and scrapes prose, or follows
the skills in `github.com/cutver/skills`. Issue #324 asks for a Model Context Protocol server so the
capability has a typed schema and a machine result instead of a shell.

Three facts constrain the decision, and each was verified against this tree rather than assumed:

- **The machine contract already exists and is pinned.** `--json` emits a `schemaVersion` envelope per
  surface (`docs/internals/machine-contract.md`, `machine-contract-surfaces.md`,
  `machine-contract-release-tail.md`), failures carry `{code, exitCode, message}` with `Where:`/`Fix:`
  inside the message (`src/cli/machine.rs:126-166`), and exit codes are `0`/`1`/`2`
  (`src/cli/machine.rs:110-119`). It is pinned by `tests/schema_compat.rs`, `machine_error_contract.rs`
  and `result_surface.rs`, and `test/cli_reference_parity.rs` already refuses a flag no page documents.
- **The engine is deliberately clap-free.** `crates/cutver-core` exists so a consumer compiles the
  release engine without the command tree (ADR-0007), and `cutver-core`'s public surface is now pinned
  by a committed snapshot (`odd/tasks/engine-api-snapshot.md`, #493).
- **Nothing in the product authorizes an action.** `[needs.<phase>]` is a host precondition, not a
  grant (`crates/cutver-core/src/config/needs.rs:1-4`); `PolicyVerdict` is serializable but never
  emitted, and its own comment reserves it for "a later consumer — an MCP server, a report writer, a
  sibling binary" (`crates/cutver-core/src/policy.rs:11-14`); attestations are data, not trust
  (`crates/cutver-core/src/config/gates.rs:19-23`). `release publish --require-gate` authorizes a
  *commit and a gate name*, self-attested on the machine that wrote the file.

The tempting alternative — `cutver mcp serve` as a subcommand — would drag an async runtime and an SDK
into the binary most people install, and feature-gating it would delete it from the lean build, which is
the opposite of what #324 asks for.

## Decision

**`cutver-mcp` is a second binary in this workspace that links nothing of this repository and drives the
installed `cutver` through its documented machine contract.**

1. **Adapter, not plugin, not subcommand.** The server spawns the `cutver` it finds on `PATH` (or the
   one `--cutver <path>` names), reads `--json`, and returns the envelope as the tool result. It never
   imports `cutver-core` or `clap`, so it cannot drift from the CLI and cannot be compiled against an
   engine the CLI does not have.
2. **No new runtime and no protocol SDK.** *(Superseded by [ADR-0020](0020-adopt-rmcp-sdk-for-cutver-mcp.md), `#531`, which adopts the official `rmcp` Rust SDK solely inside `crates/cutver-mcp` for dual-era `2026-07-28` + `2025-11-25` / `2025-06-18` support.)* stdio MCP is newline-delimited JSON-RPC 2.0. The server
   implements the subset it uses — `initialize`, `tools/list`, `tools/call`, `resources/list`,
   `resources/read`, `elicitation/create` as a client-side request, and the error codes for each —
   in-house, with a conformance list in the crate's module comment naming what is *not* implemented.
   This keeps `Cargo.lock` unchanged and the lean dependency shape untouched (Pillar IV.3, VI.4). HTTP
   transport, prompts, sampling and logging are out of scope; adding any of them is a new ADR.
3. **Authorization is a type-state inside the server, entered only from a human answer.** The server
   holds `Planned -> Authorized -> Applied`, exactly as `CONTRACT.md` Pillar V.5 demands for critical
   workflows, and the transition into `Authorized` is minted only from the human's reply to an
   `elicitation/create` request that renders the plan. A tool argument can never produce it: the
   mutating tools take no token parameter at all. If the client does not support elicitation, the
   server refuses every mutating tool with a typed error naming the missing capability — it does not
   fall back to a flag, an environment variable, or a token the model can pass.
4. **One process serves several workspaces; it never changes directory.** Every tool call names its
   root (`--root`), the server canonicalizes it and takes one lock per root, so two mutating calls on
   the same repository answer *busy* instead of queueing behind a release (Pillar I.3), while two
   repositories proceed in parallel.
5. **Zero ambient authority.** The server passes no environment to the child beyond what it inherited
   from its own launcher, forwards no token, and never reads `.env`, credentials or plugin secrets. It
   inherits `cutver`'s model: preconditions are `[needs.*]`, evidence is the gate channel, and every
   refusal is the CLI's own words.
6. **It ships in both release variants as-is**, because it exposes whatever the installed binary can do:
   the lean archive gets read-only tools plus `bump`, and a plugin-only tool fails closed with the CLI's
   existing typed error.

## Consequences

- The tool surface is the command tree, mapped one command to one tool, with read-only tools separated
  from mutating ones and external `cutver-<name>` subcommands deliberately not exposed (they escape the
  contract).
- `cutver`'s JSON must grow where the `Planned` state has nothing to authorize: `bump --dry-run --json`
  carries eight fields today and no plan (`src/cli/runner/bump.rs:83-92`), so `touched[]` with old and
  new versions, the changelog entry and the commit message are prerequisites, not nice-to-haves.
- A child that inherits stdout breaks the protocol: `External` inherits all three descriptors
  (`src/cli/runner/external.rs:74-76`) and `publish --notes-file -` reads stdin. Both need a
  non-inheriting mode before a long-lived server can call them.
- `tests/engine_surface.rs:77-79` defines the CLI layer as exactly `src/main.rs` or `src/cli/`, and
  fails any module outside it that imports `clap`; the new binary is a third layer and that predicate
  has to name it (the test's own failure message already anticipates it, `:108-109`).
- `release.yml` packages one binary per archive (`:341-366`) and `Containerfile:80-99` copies one; both
  gain a second copy. `cutver/setup` resolves the archive, so it changes nothing.
- Version skew is visible rather than silent: at `initialize` the server reports its own version and the
  `cutver --version` it drives, and a contract it cannot parse is a typed failure, not a best effort.

## Alternatives rejected

- **MCP inside the CLI (`cutver mcp serve`)** — cost in every install, or absence from the lean build.
- **MCP as a WASM plugin** — `lifecycle.v1` is host-calls-plugin inside an already-decided transaction;
  a server must answer before a release exists and outlive it, and plugin tools would require the
  `plugins` feature (Pillar VI.4 forbids that outside the runtime).
- **An SDK plus async runtime (`rmcp`/`tokio`)** — a new dependency class for one transport and one
  protocol shape, against IV.3; reconsider only if HTTP transport or JSON-RPC batching is required.
- **A token the model can pass** as authorization — that is a flag the model can set on itself, which
  is the failure #324 exists to prevent.
- **Wrapping the engine (`cutver-core`) instead of the CLI** — the documented JSON documents are
  rendered in the CLI crate (`tests/result_surface.rs:8-12`), so an engine caller would have to
  reimplement the surface the contract promises, and would then be a second source of truth.
