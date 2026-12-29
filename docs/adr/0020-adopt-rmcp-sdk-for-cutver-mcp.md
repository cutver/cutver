# ADR-0020: Adopt `rmcp` Official Rust SDK for `cutver-mcp`

**Status**: accepted
**Date**: 2026-12-29
**Owner**: repository maintainer
**Review date**: 2027-06-29
**Issue**: #531
**Supersedes**: Decision #2 of [ADR-0010](0010-expose-cutver-through-a-sibling-mcp-binary.md) (no-SDK / no-async-runtime constraint only)

## Context

[ADR-0010](0010-expose-cutver-through-a-sibling-mcp-binary.md) originally avoided pulling an MCP SDK or
async runtime into `cutver-mcp` because the `2025-06-18` stdio subset was small enough to frame by
hand (`initialize`, `tools/list`, `tools/call`, `resources/*`, and server-initiated
`elicitation/create`).

The latest stable MCP revision (`2026-07-28`) introduces a substantially larger dual-era protocol
surface:

- Stateless per-request `_meta` (`io.modelcontextprotocol/protocolVersion`,
  `io.modelcontextprotocol/clientCapabilities`, `io.modelcontextprotocol/serverInfo`).
- Mandatory `server/discover` for version and capability discovery and stdio era probing.
- Multi Round-Trip Requests (MRTR, `SEP-2322`) replacing server-initiated `elicitation/create` with
  `InputRequiredResult`, `inputRequests`, `inputResponses`, and `requestState`.
- Required `resultType` discriminators and `CacheableResult` metadata (`ttlMs`, `cacheScope`).
- Updated error codes (`-32021`, `-32022`, and `-32602` for resource-not-found on `2026-07-28+` while
  keeping `-32002` for legacy `2025-11-25` / `2025-06-18` peers).

Maintaining both modern `2026-07-28` and legacy `2025-11-25` / `2025-06-18` wire shaping in-house
duplicates what the official Tier-1 Rust SDK (`modelcontextprotocol/rust-sdk`, crate `rmcp`) already
implements and verifies against the specification schemas.

## Decision

1. **Adopt `rmcp 3.17.1` inside `crates/cutver-mcp` only**, with `default-features = false` and
   minimal features (`["server", "transport-io", "elicitation"]`) plus `tokio` solely for the
   sibling MCP binary. HTTP transport, client mode, and proc-macro features stay disabled.
2. **Preserve every other ADR-0010 invariant unchanged:**
   - `cutver-mcp` remains a sibling binary driving the installed `cutver` CLI over `--json`.
   - Zero imports of `cutver-core`, `crate::cli`, or `clap` (`tests/engine_surface.rs`).
   - The lean `cutver` CLI binary remains free of `tokio`, `rmcp`, `extism`, and `wasmtime`.
   - Structural human authorization (`Planned -> Authorized -> Applied`, bound single-use 60 s nonce
     and MRTR `requestState` in `auth.rs`), strict `additionalProperties: false` key rejection, and
     per-root non-blocking locking (`locks.rs`) remain server-owned invariants.
   - Zero ambient secrets; stdio transport only (adding Streamable HTTP requires a new ADR).

## Consequences

- `Cargo.lock` gains `rmcp`, `tokio`, and their minimal stdio/server transitive dependencies,
  scoped to `cutver-mcp` only.
- Hand-rolled JSON-RPC framing, request correlation (`ElicitationHub`), and per-era wire shaping
  (`resultType`, `ttlMs`/`cacheScope`, `-32002` → `-32602` upgrade, `UnsupportedProtocolVersionError`)
  are delegated to `rmcp::ServerHandler`.
- Future MCP revisions and optional extensions (such as Streamable HTTP or Tasks) become a focused
  SDK upgrade instead of a protocol re-implementation.
- `serverInfo` uses standard `Implementation` fields (`name`, `version`, `description`); the driven
  `cutver --version` stays visible in both `serverInfo.description` and the `cutver://server/info`
  resource.

## Alternatives rejected

- **Continue maintaining hand-rolled JSON-RPC framing** — keeps `Cargo.lock` smaller, but forces
  Cutver to reimplement and audit every future MCP revision, MRTR edge case, and dual-era shaping
  rule by hand.
- **Drop legacy `2025-06-18` / `2025-11-25` support** — MCP protocol version negotiation is driven
  by the host SDK (Antigravity, Claude Code, Codex, Cursor, OpenCode), not by updating `cutver` or
  `prompt.md`; removing `initialize` breaks hosts that have not yet shipped `2026-07-28`.
