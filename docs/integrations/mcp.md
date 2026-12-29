# MCP Server (`cutver-mcp`)

Expose Cutver's release engine to Model Context Protocol (MCP) hosts over stdio with structural human
approval for every mutation.

`cutver-mcp` is a sibling binary — never a built-in CLI subcommand and never a WASM plugin
([ADR-0010](../adr/0010-expose-cutver-through-a-sibling-mcp-binary.md)). It links neither
`cutver-core` nor `clap`, and uses the official `rmcp` Rust SDK (`3.17.1`, stdio only,
[ADR-0020](../adr/0020-adopt-rmcp-sdk-for-cutver-mcp.md)) to serve dual-era MCP (`2026-07-28`,
`2025-11-25`, and `2025-06-18`). Every tool call spawns the installed `cutver` binary with
`--root <PATH> --no-ci` and returns its versioned `--json` contract (`schemaVersion: 1`).

---

## Install

Packaged distributions install `cutver-mcp` on `PATH` beside `cutver`:

- **winget / Scoop / Homebrew / GitHub Releases**: both `cutver` and `cutver-mcp` ship in the same
  release archive and package manifest ([Installation](../guides/installation.md)).
- **OCI image (`ghcr.io/cutver/cutver`)**: both live in `/usr/local/bin/`.

Verify both binaries before wiring an MCP host:

```bash
cutver --version
cutver-mcp --version
```

---

## Configure an MCP Host

Point your MCP client (Claude Desktop, Cursor, or any stdio MCP host that supports
`capabilities.elicitation`) directly at `cutver-mcp`:

```json
{
  "mcpServers": {
    "cutver": {
      "command": "cutver-mcp",
      "args": []
    }
  }
}
```

Pass `--cutver /path/to/cutver` in `args` when you want to pin a specific `cutver` binary instead of
resolving `cutver` from `PATH`.

> **Note on `cutver mcp`:** Because `cutver` automatically dispatches any `cutver-<name>` executable
> on `PATH`, running `cutver mcp --help` or `cutver mcp --version` in a terminal works out of the
> box. MCP hosts should still launch **`cutver-mcp` directly** so closing the stdio session terminates
> the server cleanly without an intermediate wrapper process.

---

## Human Authorization Model

Read-only tools run immediately. Every mutating tool is gated structurally inside the server by the
`Planned -> Authorized -> Applied` type-state:

1. **Plan first**: the server runs a read-only probe (`cutver release plan --json` for `release_bump`,
   which carries the rendered changelog `notes`, or `--dry-run` for publish/config/gate/plugin tools).
2. **Elicit human approval**:
   - In **`2026-07-28` (MRTR)**: the server returns an `InputRequiredResult`
     (`resultType: "input_required"`, `inputRequests.approval`, and an opaque single-use 60 s
     `requestState` bound to `(tool, canonical_root, args_digest, plan_digest, argv)`). The client
     retries `tools/call` with `requestState` and `inputResponses.approval`.
   - In **legacy `2025-11-25` / `2025-06-18`**: the server sends a JSON-RPC `elicitation/create`
     request over stdio containing the target `root`, plan digest, and rendered plan.
3. **Single-use bound nonce**: only `action: "accept"` with `content.approved: true` mints a 60 s
   single-use nonce bound to `(tool, canonical_root, plan_digest)` and runs the mutation once.

Fail-closed guarantees:

- **No self-approval parameters**: every tool sets `additionalProperties: false` and exposes zero
  `approved`, `confirm`, or `token` arguments; forged keys fail with JSON-RPC `-32602`.
- **No fallback**: clients without form-mode `elicitation` receive JSON-RPC `-32021`
  (`MissingRequiredClientCapabilityError`) in `2026-07-28` or a typed `elicitation_unsupported`
  refusal in legacy mode — no flag, environment variable, or token override exists.
- **Decline, cancel, or EOF**: leaves disk and git untouched.
- **Zero ambient secrets**: `cutver-mcp` forwards no extra environment variables, reads no `.env`,
  and passes `cutver`'s own typed `{code, exitCode, message}` errors through unchanged.

---

## Multi-Repository Concurrency

One `cutver-mcp` process serves any number of repositories without ever changing its working
directory. Every tool call requires an explicit `root` path, canonicalized once:

- **Distinct roots run in parallel**: concurrent `tools/call` requests on different repositories
  execute simultaneously across scoped worker threads.
- **Same-root mutations never queue**: a second mutating call targeting the same canonical `root`
  (within the same server or in a separate `cutver-mcp` process on the same host) immediately
  receives `error.code == "busy"` (`isError: true`) while the active mutation is planning, awaiting
  elicitation, or applying. Cross-process coordination uses non-blocking OS file locks
  (`File::try_lock()`) under `<temp_dir>/cutver-mcp-locks/`, leaving the repository working tree
  clean and releasing automatically if a process exits or crashes.
- **Read-only calls stay non-blocking**: `doctor`, `release_plan`, `gate_list`, etc. run even while
  a mutating call holds the lock on that root.

---

## Protocol Conformance

`cutver-mcp` is dual-era over newline-delimited JSON-RPC 2.0 stdio, powered by the official `rmcp`
Rust SDK ([ADR-0020](../adr/0020-adopt-rmcp-sdk-for-cutver-mcp.md)):

- **Modern (`2026-07-28`, default)**: stateless per-request `_meta`
  (`io.modelcontextprotocol/protocolVersion`, `io.modelcontextprotocol/clientCapabilities`),
  `resultType`, `CacheableResult` (`ttlMs` / `cacheScope`),
  `server/discover` (carrying `_meta["io.modelcontextprotocol/serverInfo"]`), and MRTR (`input_required`).
- **Legacy (`2025-11-25` and `2025-06-18`)**: `initialize` handshake, `ping`, server-initiated
  `elicitation/create`, and `-32002` for unknown resource URIs.

| Surface | Status | Notes |
| :--- | :--- | :--- |
| `server/discover` | Implemented | Advertises `["2026-07-28", "2025-11-25", "2025-06-18"]`, capabilities, and cache metadata. |
| `initialize` | Implemented | Legacy handshake negotiating `2025-11-25` / `2025-06-18`; reports `cutver --version`. |
| `notifications/initialized`, `notifications/cancelled` | Implemented | Notifications emit no response; cancellation aborts pending legacy elicitation. |
| `ping` | Legacy only | Returns `{}` in legacy mode; returns `-32601` in `2026-07-28` (removed from spec). |
| `tools/list`, `tools/call` | Implemented | 9 read-only + 11 mutating tools; see [MCP Tool Reference](../reference/mcp-tools.md). |
| MRTR (`input_required`) / `elicitation/create` | Implemented | Form-mode human authorization gating every mutating tool in both eras. |
| `resources/list`, `resources/read` | Implemented | Exposes `cutver://server/info`; missing URI returns `-32602` (`2026-07-28`) or `-32002` (legacy). |
| Protocol errors (`-32021`, `-32022`) | Implemented | Missing form-mode `elicitation` (`-32021`) and unsupported `_meta` version (`-32022`). |
| HTTP/SSE, batch arrays, `prompts/*`, `sampling/*`, `logging/*` | Not implemented | Answered with JSON-RPC `-32601` (or `-32600` for batch arrays). |

---

## Related Documentation

- [MCP Tool Reference](../reference/mcp-tools.md): every read-only and mutating tool, refusal codes, and excluded commands.
- [AI Coding Skills](agent-skills.md): skill bundle for assistants driving Cutver via shell.
- [Machine Contract](../internals/machine-contract.md): the `--json` contract `cutver-mcp` decodes.
- [ADR-0010](../adr/0010-expose-cutver-through-a-sibling-mcp-binary.md): sibling binary architecture and authorization boundary.
- [ADR-0020](../adr/0020-adopt-rmcp-sdk-for-cutver-mcp.md): adopting the official `rmcp` Rust SDK for `2026-07-28` and legacy compatibility.
