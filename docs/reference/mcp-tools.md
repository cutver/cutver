# MCP Tool Reference (`cutver-mcp`)

Complete surface exposed by `cutver-mcp` via `tools/list`: **29 read-only tools** and **15 mutating tools**. Every tool requires an explicit workspace `root` path, sets `additionalProperties: false`, and never accepts an approval or token parameter.

---

## Read-Only Tools (29)

Read-only tools declare `readOnlyHint: true`, require no elicitation, and never acquire the per-root mutation lock.

| Tool | Required args | Optional args | Underlying CLI command | Notes |
| :--- | :--- | :--- | :--- | :--- |
| `release_plan` | `root` | `level`, `channel`, `first_release`, `skip_preflight`, `package` | `cutver release plan --json` | Next version, tag, manifests, `notes`, gates, needs, and blockers. |
| `release_status` | `root` | — | `cutver release status --json` | Primary version, branch, clean state, latest tag, and required gates. |
| `release_commits` | `root` | `from`, `to` | `cutver release commits --json` | Structured Conventional Commits across `<from>..<to>`. |
| `release_verify` | `root` | — | `cutver release verify --json` | Release readiness (drift, clean tree, required gate attestations). |
| `doctor` | `root` | `check_changelog`, `check_notes` | `cutver doctor --json` | Exit `2` (drift) returned as data (`openWorldHint: true`). |
| `workspace_list` | `root` | — | `cutver workspace list --json` | Workspace members, versions, and versioning modes. |
| `workspace_graph` | `root` | — | `cutver workspace graph --json` | Internal dependency graph and topological order. |
| `workspace_affected` | `root` | `from`, `to` | `cutver workspace affected --json` | Packages affected across a Git range. |
| `manifest_list` | `root` | — | `cutver manifest list --json` | Declared manifests, kinds, packages, and versions. |
| `manifest_check` | `root` | — | `cutver manifest check --json` | Exit `2` (drift) returned as structured data. |
| `manifest_diff` | `root`, `version` | `package` | `cutver manifest diff --json` | Pure in-memory unified diffs (zero disk writes). |
| `changelog_latest` | `root` | — | `cutver changelog latest --json` | Latest release changelog context. |
| `changelog_show` | `root`, `version` | — | `cutver changelog show --json` | Changelog context for one version. |
| `changelog_render` | `root`, `version` | `from`, `to`, `template` | `cutver changelog render --json` | Preview rendered release notes without writing disk. |
| `gate_list` | `root` | `commit` | `cutver gate list --json` | Lists `[gates] require` and optional commit attestations. |
| `gate_verify` | `root`, `commit` | `gate` | `cutver gate verify --json` | Unmerged Integrity, Compliance, and Freshness verdicts. |
| `gate_inspect` | `root`, `gate` | — | `cutver gate inspect --json` | Summary of one recorded gate attestation. |
| `gate_trust` | `root` | — | `cutver gate trust --json` | Resolved `[gates.trust]` policy. |
| `config_show` | `root` | — | `cutver config show --json` | Resolved `cutver.toml` summary. |
| `config_validate` | `root` | — | `cutver config validate --json` | Validates syntax, unknown keys, and manifests. |
| `config_schema` | `root` | — | `cutver config schema --json` | Canonical Draft 2020-12 machine-contract schema. |
| `config_migrate` | `root` | — | `cutver config migrate --dry-run --json` | Read-only deprecation report. |
| `repo_info` | `root` | — | `cutver repo info --json` | Branch, `HEAD`, origin, clean state, and latest tag. |
| `repo_url` | `root` | `target` | `cutver repo open --print-url` | Returns URL without launching a browser. |
| `plugin_list` | `root` | — | `cutver plugin list --json` | Declared plugins and local cache state. |
| `plugin_info` | `root`, `name` | `registry` | `cutver plugin info --json` | Queries registry metadata (`openWorldHint: true`). |
| `plugin_search` | `root` | `query`, `registry` | `cutver plugin search --json` | Searches registry (`openWorldHint: true`). |
| `plugin_verify` | `root` | — | `cutver plugin verify --json` | Artifact presence and SHA-256 digest checks. |
| `plugin_check` | `root` | — | `cutver plugin check --json` | Digest, driver initialization, and grant health checks. |

---

## Mutating Tools (15)

Mutating tools declare `readOnlyHint: false`, acquire the non-blocking per-root lock, compute a read-only plan, and require explicit human approval via `elicitation/create` before executing.

| Tool | Required args | Optional args | Plan presented in elicitation | Destructive / Open-world |
| :--- | :--- | :--- | :--- | :--- |
| `release_bump` | `root` | `level`, `channel`, `defer_publish`, `no_push`, `first_release`, `skip_preflight`, `dry_run`, `package` | `cutver release plan --json` + options | `true` / `true` |
| `release_promote` | `root` | `channel`, `defer_publish`, `no_push`, `skip_preflight`, `dry_run`, `package` | `cutver release plan --channel <ch> --json` | `true` / `true` |
| `release_publish` | `root`, `tag` | `commit`, `notes_file`, `require_gate`, `resume`, `dry_run`, `package` | `cutver release publish --dry-run --json` | `true` / `true` |
| `release_notes_sync` | `root`, `tag` | `notes_file`, `plugin`, `dry_run` | `cutver release notes-sync --dry-run --json` | `false` / `true` |
| `release_rollback` | `root` | `tag`, `dry_run` | `cutver release rollback --dry-run --json` | `true` / `false` |
| `doctor_fix` | `root` | `dry_run` | `cutver doctor --fix --dry-run --json` | `false` / `false` |
| `manifest_set` | `root`, `version` | `path`, `dry_run` | `cutver manifest set --dry-run --json` | `false` / `false` |
| `config_init` | `root` | `update`, `force`, `no_template`, `dry_run` | `cutver config init --dry-run --json` | `false` / `false` |
| `gate_attest` | `root`, `gate`, `commit`, `conclusion` | `run`, `sign_key`, `artifacts` | Structured JSON attestation summary | `false` / `false` |
| `gate_add` | `root`, `name` | `dry_run` | `cutver gate add <name> --dry-run --json` | `false` / `false` |
| `gate_remove` | `root`, `name` | `dry_run` | `cutver gate remove <name> --dry-run --json` | `true` / `false` |
| `plugin_add` | `root`, `name` | `version`, `registry`, `events`, `manifest_match`, `force`, `dry_run` | `cutver plugin add ... --dry-run` | `false` / `true` |
| `plugin_update` | `root` | `name`, `version`, `registry`, `dry_run` | `cutver plugin update ... --dry-run` | `false` / `true` |
| `plugin_remove` | `root`, `name` | `keep_artifact` | Structured JSON removal summary | `true` / `false` |
| `plugin_restore` | `root` | `registry`, `dry_run` | `cutver plugin restore ... --dry-run` | `false` / `true` |

---

## Typed Refusal Codes

CLI failures pass through unchanged as `{code, exitCode, message}` with `isError: true`. Server-side guards emit: `elicitation_unsupported`, `authorization_declined`, `authorization_cancelled`, `elicitation_failed`, `authorization_invalid`, `busy`, `lock_error`, `invalid_root`, `contract_parse`, and `spawn`.

JSON-RPC protocol codes: `-32021` (missing form-mode `elicitation`), `-32022` (unsupported protocol version), `-32602` (invalid params/unknown tool), and `-32002` (unknown legacy resource URI).

---

## Deliberately Not Exposed

| CLI surface | Reason excluded |
| :--- | :--- |
| `cutver release apply --digest` | Violates Pillar V.5: MCP enforces approval through its own `NonceLedger` + `elicitation/create` rather than accepting digest/token parameters from a model. |
| `cutver config completions` | Generates shell completion scripts for human terminals. |
| `--events jsonl` | MCP streams progress through JSON-RPC notifications instead of a stderr CLI flag. |
| `cutver repo open` / `changelog open` | Launch desktop browsers; use `repo_url` and `changelog_latest`/`show`/`render`. |
| External `cutver-<name>` subcommands | Escape Cutver's versioned `--json` contract and authorization boundary. |

---

## Related Documentation

- [MCP Server Integration](../integrations/mcp.md): setup, authorization flow, and concurrency model.
- [CLI Reference](cli.md): full flag and exit-code documentation for the underlying commands.
- [Machine Contract](../internals/machine-contract.md): versioned JSON schemas returned in `structuredContent.data`.
