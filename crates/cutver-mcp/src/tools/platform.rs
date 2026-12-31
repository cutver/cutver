//! Read-only Wave 4 platform tools exposed by `cutver-mcp` over `cutver --json` (ADR-0010, ADR-0023).

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::args::{optional_str, require_str, root_prop};
use crate::runner::{ContractError, CutverRunner, RunOutcome};

/// Returns the 20 Wave 4 read-only tool definitions advertised by `tools/list`.
pub(super) fn platform_read_only_defs() -> Vec<Value> {
    vec![
        ro_def(
            "workspace_list",
            "List workspace members, versions, and versioning modes.",
            simple_root(),
            false,
        ),
        ro_def(
            "workspace_graph",
            "Inspect the internal workspace dependency graph and topological order.",
            simple_root(),
            false,
        ),
        ro_def(
            "workspace_affected",
            "List workspace packages affected across a Git range.",
            json!({
                "type": "object", "required": ["root"], "additionalProperties": false,
                "properties": { "root": root_prop(), "from": opt_str(), "to": opt_str() }
            }),
            false,
        ),
        ro_def(
            "manifest_list",
            "List declared manifests with kind, package, primary flag, and current version.",
            simple_root(),
            false,
        ),
        ro_def(
            "manifest_check",
            "Validate manifest parsing and report version drift (exit 2 returned as data).",
            simple_root(),
            false,
        ),
        ro_def(
            "manifest_diff",
            "Preview pure in-memory unified diffs for updating manifests to a target version.",
            json!({
                "type": "object", "required": ["root", "version"], "additionalProperties": false,
                "properties": { "root": root_prop(), "version": req_str(), "package": opt_str() }
            }),
            false,
        ),
        ro_def(
            "release_status",
            "Report primary version, branch, clean state, latest tag, and required gates.",
            simple_root(),
            false,
        ),
        ro_def(
            "release_commits",
            "List structured Conventional Commits in a release range.",
            json!({
                "type": "object", "required": ["root"], "additionalProperties": false,
                "properties": { "root": root_prop(), "from": opt_str(), "to": opt_str() }
            }),
            false,
        ),
        ro_def(
            "release_verify",
            "Verify release readiness across manifest drift, clean tree, and required gates.",
            simple_root(),
            false,
        ),
        ro_def(
            "gate_verify",
            "Verify gate attestations against [gates.trust] with Integrity, Compliance, and Freshness verdicts.",
            json!({
                "type": "object", "required": ["root", "commit"], "additionalProperties": false,
                "properties": { "root": root_prop(), "commit": req_str(), "gate": opt_str() }
            }),
            false,
        ),
        ro_def(
            "gate_inspect",
            "Inspect one recorded gate attestation from [gates] dir.",
            json!({
                "type": "object", "required": ["root", "gate"], "additionalProperties": false,
                "properties": { "root": root_prop(), "gate": req_str() }
            }),
            false,
        ),
        ro_def(
            "gate_trust",
            "Show the resolved [gates.trust] verification policy.",
            simple_root(),
            false,
        ),
        ro_def(
            "config_show",
            "Show the resolved cutver.toml configuration summary.",
            simple_root(),
            false,
        ),
        ro_def(
            "config_validate",
            "Validate cutver.toml syntax, unknown keys, and manifest declarations.",
            simple_root(),
            false,
        ),
        ro_def(
            "config_schema",
            "Return the canonical Draft 2020-12 JSON Schema for Cutver's machine contract.",
            simple_root(),
            false,
        ),
        ro_def(
            "config_migrate",
            "Report deprecated cutver.toml keys in read-only dry-run mode.",
            simple_root(),
            false,
        ),
        ro_def(
            "changelog_render",
            "Preview rendered release notes for a commit range without writing CHANGELOG.md.",
            json!({
                "type": "object", "required": ["root", "version"], "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "version": req_str(),
                    "from": opt_str(),
                    "to": opt_str(),
                    "template": opt_str()
                }
            }),
            false,
        ),
        ro_def(
            "repo_info",
            "Report structured repository metadata (branch, HEAD, origin, clean state, latest tag).",
            simple_root(),
            false,
        ),
        ro_def(
            "plugin_verify",
            "Verify plugin artifact presence and SHA-256 digests against cutver.toml.",
            simple_root(),
            false,
        ),
        ro_def(
            "plugin_check",
            "Check plugin artifacts, digests, driver initialization, and grant health.",
            simple_root(),
            false,
        ),
    ]
}

/// Returns `true` when `name` is one of the 20 Wave 4 read-only platform tools.
pub(super) fn is_platform_read_only(name: &str) -> bool {
    matches!(
        name,
        "workspace_list"
            | "workspace_graph"
            | "workspace_affected"
            | "manifest_list"
            | "manifest_check"
            | "manifest_diff"
            | "release_status"
            | "release_commits"
            | "release_verify"
            | "gate_verify"
            | "gate_inspect"
            | "gate_trust"
            | "config_show"
            | "config_validate"
            | "config_schema"
            | "config_migrate"
            | "changelog_render"
            | "repo_info"
            | "plugin_verify"
            | "plugin_check"
    )
}

/// Dispatches one Wave 4 read-only platform tool through `runner`.
pub(super) fn call_platform_tool(
    runner: &CutverRunner,
    root: &Path,
    name: &str,
    args: &Map<String, Value>,
) -> Result<RunOutcome, (i64, String)> {
    let mut allow_drift = false;
    let argv: Vec<String> = match name {
        "workspace_list" => sv(&["workspace", "list", "--json"]),
        "workspace_graph" => sv(&["workspace", "graph", "--json"]),
        "workspace_affected" => range_argv(&["workspace", "affected"], args)?,
        "manifest_list" => sv(&["manifest", "list", "--json"]),
        "manifest_check" => {
            allow_drift = true;
            sv(&["manifest", "check", "--json"])
        }
        "manifest_diff" => manifest_diff_argv(args)?,
        "release_status" => sv(&["release", "status", "--json"]),
        "release_commits" => range_argv(&["release", "commits"], args)?,
        "release_verify" => sv(&["release", "verify", "--json"]),
        "gate_verify" => gate_verify_argv(args)?,
        "gate_inspect" => vec![
            "gate".into(),
            "inspect".into(),
            require_str(args, "gate")?.into(),
            "--json".into(),
        ],
        "gate_trust" => sv(&["gate", "trust", "--json"]),
        "config_show" => sv(&["config", "show", "--json"]),
        "config_validate" => sv(&["config", "validate", "--json"]),
        "config_schema" => sv(&["config", "schema", "--json"]),
        "config_migrate" => sv(&["config", "migrate", "--dry-run", "--json"]),
        "changelog_render" => changelog_render_argv(args)?,
        "repo_info" => sv(&["repo", "info", "--json"]),
        "plugin_verify" => sv(&["plugin", "verify", "--json"]),
        "plugin_check" => sv(&["plugin", "check", "--json"]),
        _ => {
            return Ok(RunOutcome::Failure(ContractError {
                code: "unknown_tool".to_string(),
                exit_code: 1,
                message: format!("unknown tool '{name}'"),
            }));
        }
    };
    Ok(runner.run_json(root, &argv, allow_drift))
}

fn sv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| (*s).to_string()).collect()
}

fn range_argv(base: &[&str], args: &Map<String, Value>) -> Result<Vec<String>, (i64, String)> {
    let mut argv = sv(base);
    if let Some(from) = optional_str(args, "from")? {
        argv.push("--from".into());
        argv.push(from.into());
    }
    if let Some(to) = optional_str(args, "to")? {
        argv.push("--to".into());
        argv.push(to.into());
    }
    argv.push("--json".into());
    Ok(argv)
}

fn manifest_diff_argv(args: &Map<String, Value>) -> Result<Vec<String>, (i64, String)> {
    let mut argv = vec!["manifest".into(), "diff".into(), require_str(args, "version")?.into()];
    if let Some(pkg) = optional_str(args, "package")? {
        argv.push("--package".into());
        argv.push(pkg.into());
    }
    argv.push("--json".into());
    Ok(argv)
}

fn gate_verify_argv(args: &Map<String, Value>) -> Result<Vec<String>, (i64, String)> {
    let mut argv = vec!["gate".into(), "verify".into()];
    if let Some(gate) = optional_str(args, "gate")? {
        argv.push(gate.into());
    }
    argv.push("--commit".into());
    argv.push(require_str(args, "commit")?.into());
    argv.push("--json".into());
    Ok(argv)
}

fn changelog_render_argv(args: &Map<String, Value>) -> Result<Vec<String>, (i64, String)> {
    let mut argv = vec![
        "changelog".into(),
        "render".into(),
        require_str(args, "version")?.into(),
    ];
    if let Some(from) = optional_str(args, "from")? {
        argv.push("--from".into());
        argv.push(from.into());
    }
    if let Some(to) = optional_str(args, "to")? {
        argv.push("--to".into());
        argv.push(to.into());
    }
    if let Some(tpl) = optional_str(args, "template")? {
        argv.push("--template".into());
        argv.push(tpl.into());
    }
    argv.push("--json".into());
    Ok(argv)
}

fn ro_def(name: &str, description: &str, input_schema: Value, open_world: bool) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
        "annotations": {
            "readOnlyHint": true,
            "destructiveHint": false,
            "idempotentHint": true,
            "openWorldHint": open_world
        }
    })
}

fn simple_root() -> Value {
    json!({
        "type": "object",
        "required": ["root"],
        "additionalProperties": false,
        "properties": { "root": root_prop() }
    })
}

fn req_str() -> Value {
    json!({ "type": "string", "minLength": 1 })
}

fn opt_str() -> Value {
    json!({ "type": "string", "minLength": 1 })
}
