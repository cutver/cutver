//! Read-only MCP tool catalog and argument mapping (`#324` T4 / S8 / P6).
//!
//! Every tool maps 1-to-1 onto a read-only `cutver` CLI subcommand, requires an explicit workspace
//! `root` path (S6), and returns the CLI's documented JSON contract (or URL for `repo_url`).
//! External `cutver-<name>` subcommands and browser-launching commands are never exposed (S8).

use serde_json::{Map, Value, json};

use crate::runner::{ContractError, CutverRunner, RunOutcome, outcome_to_tool_result};

/// Returns the `tools/list` payload advertising all read-only tools shipped in T4.
pub fn tools_list_result() -> Value {
    json!({
        "tools": [
            tool_def(
                "release_plan",
                "Compute the next release plan (version, tag, manifests, changelog notes, gates, needs, blockers) without modifying disk or git.",
                json!({
                    "type": "object",
                    "required": ["root"],
                    "additionalProperties": false,
                    "properties": {
                        "root": root_schema(),
                        "level": { "type": "string", "enum": ["auto", "patch", "minor", "major"] },
                        "channel": { "type": "string", "enum": ["alpha", "beta", "rc", "stable"] },
                        "first_release": { "type": "boolean" },
                        "skip_preflight": { "type": "array", "items": { "type": "string" } }
                    }
                }),
                false
            ),
            tool_def(
                "doctor",
                "Validate cutver.toml and check manifest, changelog, and release-notes drift (exit 0 clean, exit 2 drift returned as data). Note (P6): may invoke configured manifest plugins to read declared versions.",
                json!({
                    "type": "object",
                    "required": ["root"],
                    "additionalProperties": false,
                    "properties": {
                        "root": root_schema(),
                        "check_changelog": { "type": "boolean" },
                        "check_notes": { "type": "boolean" }
                    }
                }),
                true
            ),
            tool_def(
                "changelog_latest",
                "Read the latest release changelog context from the repository as structured JSON.",
                simple_root_schema(),
                false
            ),
            tool_def(
                "changelog_show",
                "Extract the release changelog context for a specific version as structured JSON.",
                json!({
                    "type": "object",
                    "required": ["root", "version"],
                    "additionalProperties": false,
                    "properties": {
                        "root": root_schema(),
                        "version": { "type": "string", "minLength": 1 }
                    }
                }),
                false
            ),
            tool_def(
                "gate_list",
                "List gates declared in [gates] require and optionally check attestations for a commit SHA.",
                json!({
                    "type": "object",
                    "required": ["root"],
                    "additionalProperties": false,
                    "properties": {
                        "root": root_schema(),
                        "commit": { "type": "string", "minLength": 1 }
                    }
                }),
                false
            ),
            tool_def(
                "plugin_list",
                "List plugins declared in cutver.toml and their local cache/verification state.",
                simple_root_schema(),
                false
            ),
            tool_def(
                "plugin_info",
                "Fetch registry metadata for a named plugin without installing it.",
                json!({
                    "type": "object",
                    "required": ["root", "name"],
                    "additionalProperties": false,
                    "properties": {
                        "root": root_schema(),
                        "name": { "type": "string", "minLength": 1 },
                        "registry": { "type": "string", "minLength": 1 }
                    }
                }),
                true
            ),
            tool_def(
                "plugin_search",
                "Search the plugin registry by optional query string without modifying the workspace.",
                json!({
                    "type": "object",
                    "required": ["root"],
                    "additionalProperties": false,
                    "properties": {
                        "root": root_schema(),
                        "query": { "type": "string" },
                        "registry": { "type": "string", "minLength": 1 }
                    }
                }),
                true
            ),
            tool_def(
                "repo_url",
                "Resolve the repository, release tag, or compare URL without launching a browser.",
                json!({
                    "type": "object",
                    "required": ["root"],
                    "additionalProperties": false,
                    "properties": {
                        "root": root_schema(),
                        "target": { "type": "string", "minLength": 1 }
                    }
                }),
                false
            )
        ]
    })
}

/// Dispatches one `tools/call` invocation. Returns `Err((code, message))` for unknown tools or
/// malformed parameters (JSON-RPC protocol error), and `Ok(tool_result)` for CLI outcomes.
pub fn call_tool(runner: &CutverRunner, name: &str, args: &Map<String, Value>) -> Result<Value, (i64, String)> {
    if !is_known_tool(name) {
        return Err((
            crate::protocol::error_code::INVALID_PARAMS,
            format!("unknown tool '{name}'"),
        ));
    }
    let raw_root = require_str(args, "root")?;
    let root = match CutverRunner::canonicalize_root(raw_root) {
        Ok(path) => path,
        Err(err) => return Ok(outcome_to_tool_result(RunOutcome::Failure(err))),
    };

    let outcome = match name {
        "release_plan" => {
            let mut argv = vec!["release".to_string(), "plan".to_string()];
            if let Some(level) = optional_enum(args, "level", &["auto", "patch", "minor", "major"])? {
                argv.push(level.to_string());
            }
            if let Some(ch) = optional_enum(args, "channel", &["alpha", "beta", "rc", "stable"])? {
                argv.push("--channel".to_string());
                argv.push(ch.to_string());
            }
            if optional_bool(args, "first_release")? {
                argv.push("--first-release".to_string());
            }
            for step in optional_string_array(args, "skip_preflight")? {
                argv.push("--skip-preflight".to_string());
                argv.push(step);
            }
            argv.push("--json".to_string());
            runner.run_json(&root, &argv, false)
        }
        "doctor" => {
            let mut argv = vec!["doctor".to_string()];
            if optional_bool(args, "check_changelog")? {
                argv.push("--check-changelog".to_string());
            }
            if optional_bool(args, "check_notes")? {
                argv.push("--check-notes".to_string());
            }
            argv.push("--json".to_string());
            runner.run_json(&root, &argv, true)
        }
        "changelog_latest" => {
            let argv = vec!["changelog".to_string(), "latest".to_string(), "--json".to_string()];
            runner.run_json(&root, &argv, false)
        }
        "changelog_show" => {
            let version = require_str(args, "version")?;
            let argv = vec![
                "changelog".to_string(),
                "show".to_string(),
                version.to_string(),
                "--json".to_string(),
            ];
            runner.run_json(&root, &argv, false)
        }
        "gate_list" => {
            let mut argv = vec!["gate".to_string(), "list".to_string()];
            if let Some(commit) = optional_str(args, "commit")? {
                argv.push("--commit".to_string());
                argv.push(commit.to_string());
            }
            argv.push("--json".to_string());
            runner.run_json(&root, &argv, false)
        }
        "plugin_list" => {
            let argv = vec!["plugin".to_string(), "list".to_string(), "--json".to_string()];
            runner.run_json(&root, &argv, false)
        }
        "plugin_info" => {
            let plugin = require_str(args, "name")?;
            let mut argv = vec!["plugin".to_string(), "info".to_string(), plugin.to_string()];
            if let Some(reg) = optional_str(args, "registry")? {
                argv.push("--registry".to_string());
                argv.push(reg.to_string());
            }
            argv.push("--json".to_string());
            runner.run_json(&root, &argv, false)
        }
        "plugin_search" => {
            let mut argv = vec!["plugin".to_string(), "search".to_string()];
            if let Some(query) = optional_str(args, "query")? {
                argv.push(query.to_string());
            }
            if let Some(reg) = optional_str(args, "registry")? {
                argv.push("--registry".to_string());
                argv.push(reg.to_string());
            }
            argv.push("--json".to_string());
            runner.run_json(&root, &argv, false)
        }
        "repo_url" => {
            let mut argv = vec!["repo".to_string(), "open".to_string(), "--print-url".to_string()];
            if let Some(target) = optional_str(args, "target")? {
                argv.push(target.to_string());
            }
            runner.run_text(&root, &argv)
        }
        _ => RunOutcome::Failure(ContractError {
            code: "unknown_tool".to_string(),
            exit_code: 1,
            message: format!("unknown tool '{name}'"),
        }),
    };

    Ok(outcome_to_tool_result(outcome))
}

fn is_known_tool(name: &str) -> bool {
    matches!(
        name,
        "release_plan"
            | "doctor"
            | "changelog_latest"
            | "changelog_show"
            | "gate_list"
            | "plugin_list"
            | "plugin_info"
            | "plugin_search"
            | "repo_url"
    )
}

fn tool_def(name: &str, description: &str, input_schema: Value, open_world: bool) -> Value {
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

fn root_schema() -> Value {
    json!({
        "type": "string",
        "minLength": 1,
        "description": "Path to the target git repository root."
    })
}

fn simple_root_schema() -> Value {
    json!({
        "type": "object",
        "required": ["root"],
        "additionalProperties": false,
        "properties": {
            "root": root_schema()
        }
    })
}

fn require_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, (i64, String)> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            (
                crate::protocol::error_code::INVALID_PARAMS,
                format!("missing or empty string parameter '{key}'"),
            )
        })
}

fn optional_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(_) => Err((
            crate::protocol::error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be a string"),
        )),
    }
}

fn optional_enum<'a>(
    args: &'a Map<String, Value>,
    key: &str,
    allowed: &[&str],
) -> Result<Option<&'a str>, (i64, String)> {
    let Some(value) = optional_str(args, key)? else {
        return Ok(None);
    };
    if allowed.contains(&value) {
        Ok(Some(value))
    } else {
        Err((
            crate::protocol::error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be one of {allowed:?}, got '{value}'"),
        ))
    }
}

fn optional_bool(args: &Map<String, Value>, key: &str) -> Result<bool, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err((
            crate::protocol::error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be a boolean"),
        )),
    }
}

fn optional_string_array(args: &Map<String, Value>, key: &str) -> Result<Vec<String>, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str().map(str::to_string).ok_or_else(|| {
                    (
                        crate::protocol::error_code::INVALID_PARAMS,
                        format!("every entry in '{key}' must be a string"),
                    )
                })
            })
            .collect(),
        Some(_) => Err((
            crate::protocol::error_code::INVALID_PARAMS,
            format!("parameter '{key}' must be an array of strings"),
        )),
    }
}
