# MCP Tool Reference (`cutver-mcp`)

Complete surface exposed by `cutver-mcp` via `tools/list`. Every tool requires an explicit workspace
`root` path, sets `additionalProperties: false`, and never accepts an approval or token parameter.

---

## Read-Only Tools

Read-only tools declare `readOnlyHint: true`, require no elicitation, and never acquire the per-root
mutation lock.

| Tool | Required args | Optional args | Underlying CLI command | Notes |
| :--- | :--- | :--- | :--- | :--- |
| `release_plan` | `root` | `level`, `channel`, `first_release`, `skip_preflight` | `cutver release plan --json` | Returns next version, tag, manifests, rendered changelog `notes`, gates, needs, and blockers. |
| `doctor` | `root` | `check_changelog`, `check_notes` | `cutver doctor --json` | Exit `2` (drift) is returned as structured data (`isError: false`). `openWorldHint: true`: may invoke configured manifest plugins to read declared versions. |
| `changelog_latest` | `root` | — | `cutver changelog latest --json` | Latest release changelog context. |
| `changelog_show` | `root`, `version` | — | `cutver changelog show <version> --json` | Changelog context for one version. |
| `gate_list` | `root` | `commit` | `cutver gate list --json` | Lists `[gates] require` and optional commit attestations. |
| `plugin_list` | `root` | — | `cutver plugin list --json` | Lists declared plugins and cache state; lean builds fail closed with `error.code == "plugin"`. |
| `plugin_info` | `root`, `name` | `registry` | `cutver plugin info <name> --json` | `openWorldHint: true`: queries registry metadata without installing. |
| `plugin_search` | `root` | `query`, `registry` | `cutver plugin search --json` | `openWorldHint: true`: searches registry without modifying workspace. |
| `repo_url` | `root` | `target` | `cutver repo open --print-url` | Returns `structuredContent.url` without launching a browser. |

---

## Mutating Tools

Mutating tools declare `readOnlyHint: false`, acquire the non-blocking per-root lock, compute a
read-only plan, and require explicit human approval via `elicitation/create` before executing.

| Tool | Required args | Optional args | Plan presented in elicitation | Destructive / Open-world |
| :--- | :--- | :--- | :--- | :--- |
| `release_bump` | `root` | `level`, `channel`, `defer_publish`, `no_push`, `first_release`, `skip_preflight`, `dry_run` | `cutver release plan --json` (carries rendered changelog `notes`) + options | `true` / `true` |
| `release_promote` | `root` | `channel`, `defer_publish`, `no_push`, `skip_preflight`, `dry_run` | `cutver release plan --channel <ch> --json` (refuses already-stable versions before elicitation) | `true` / `true` |
| `release_publish` | `root`, `tag` | `commit`, `notes_file`, `require_gate`, `resume`, `dry_run` | `cutver release publish --dry-run --json` (`notes_file: "-"` is refused before elicitation) | `true` / `true` |
| `release_notes_sync` | `root`, `tag` | `notes_file`, `plugin`, `dry_run` | `cutver release notes-sync --dry-run --json` (`notes_file: "-"` is refused before elicitation) | `false` / `true` |
| `config_init` | `root` | `update`, `force`, `no_template`, `dry_run` | `cutver config init --dry-run --json` | `false` / `false` |
| `gate_attest` | `root`, `gate`, `commit`, `conclusion` | `run` | Structured JSON attestation summary | `false` / `false` |
| `gate_add` | `root`, `name` | `dry_run` | `cutver gate add <name> --dry-run --json` | `false` / `false` |
| `gate_remove` | `root`, `name` | `dry_run` | `cutver gate remove <name> --dry-run --json` | `true` / `false` |
| `plugin_add` | `root`, `name` | `version`, `registry`, `events`, `manifest_match`, `force`, `dry_run` | `cutver plugin add ... --dry-run` | `false` / `true` |
| `plugin_update` | `root` | `name`, `version`, `registry`, `dry_run` | `cutver plugin update ... --dry-run` | `false` / `true` |
| `plugin_remove` | `root`, `name` | `keep_artifact` | Structured JSON removal summary | `true` / `false` |
| `plugin_restore` | `root` | `registry`, `dry_run` | `cutver plugin restore ... --dry-run` | `false` / `true` |

---

## Typed Refusal Codes

CLI failures pass through unchanged as `{code, exitCode, message}` with `isError: true`. Server-side
guards emit the same envelope shape:

| `error.code` | Cause |
| :--- | :--- |
| `elicitation_unsupported` | Client did not declare `capabilities.elicitation` during `initialize`. |
| `authorization_declined` | Human answered `decline` or `accept` with `approved: false`. |
| `authorization_cancelled` | Human answered `cancel` or client sent `notifications/cancelled`. |
| `elicitation_failed` | Transport EOF, malformed response, or mismatched request ID during elicitation. |
| `authorization_invalid` | Nonce unknown, expired (> 60 s), already consumed, or binding mismatch. |
| `busy` | Another mutating tool is already active on the same canonical `root` (in this or another `cutver-mcp` process). |
| `lock_error` | Could not create, open, or acquire the per-root OS lock file; fails closed without executing the mutation. |
| `invalid_root` | `root` does not exist or is not a directory. |
| `contract_parse` / `spawn` | `cutver` could not be executed or emitted non-JSON stdout on a `--json` surface. |

JSON-RPC protocol-level errors (`2026-07-28` and legacy):

| Code | Meaning |
| :--- | :--- |
| `-32021` | `MissingRequiredClientCapabilityError`: modern mutating call omitted form-mode `elicitation` in `_meta["io.modelcontextprotocol/clientCapabilities"]`. |
| `-32022` | `UnsupportedProtocolVersionError`: `_meta["io.modelcontextprotocol/protocolVersion"]` is not supported (returns `data.supported` and `data.requested`). |
| `-32602` | Invalid params, unknown tool/parameter, or unknown resource URI in `2026-07-28`. |
| `-32002` | Unknown resource URI in legacy `2025-11-25` / `2025-06-18` mode. |

---

## Deliberately Not Exposed

| CLI surface | Reason excluded |
| :--- | :--- |
| `cutver repo open` (without `--print-url`) | Launches a desktop browser; `repo_url` exposes the resolved URL instead. |
| `cutver changelog open` | Launches a desktop browser; `changelog_latest` and `changelog_show` return structured JSON. |
| External `cutver-<name>` subcommands | Escape Cutver's versioned `--json` contract and authorization boundary. |

---

## Related Documentation

- [MCP Server Integration](../integrations/mcp.md): setup, authorization flow, and concurrency model.
- [CLI Reference](cli.md): full flag and exit-code documentation for the underlying commands.
- [Machine Contract](../internals/machine-contract.md): versioned JSON schemas returned in `structuredContent.data`.
