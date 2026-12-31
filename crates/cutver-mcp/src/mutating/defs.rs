//! JSON Schema tool definitions for the 12 mutating MCP tools (`#324` T5, S2, S8).
//!
//! Every mutating tool sets `additionalProperties: false` and exposes zero approval, confirmation,
//! or token parameters so a model cannot self-authorize.

use serde_json::{Value, json};

use crate::args::root_prop;

/// Returns the 12 mutating tool definitions advertised by `tools/list`.
pub fn mutating_tool_defs() -> Vec<Value> {
    vec![
        mutating_def(
            "release_bump",
            "Cut a release (bump manifests, run preflights/hooks, update changelog, commit, and optionally tag/publish). Requires human approval via `elicitation/create` over `release plan --json`.",
            json!({
                "type": "object",
                "required": ["root"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "level": { "type": "string", "enum": ["auto", "patch", "minor", "major"] },
                    "channel": {
                        "type": "string",
                        "minLength": 1,
                        "description": "Target channel (alpha, beta, rc, stable, or any valid lowercase SemVer prerelease identifier such as dev, canary, preview)."
                    },
                    "defer_publish": { "type": "boolean" },
                    "no_push": { "type": "boolean" },
                    "first_release": { "type": "boolean" },
                    "skip_preflight": { "type": "array", "items": { "type": "string" } },
                    "dry_run": { "type": "boolean" },
                    "package": { "type": "string", "minLength": 1 }
                }
            }),
            true,
            true,
        ),
        mutating_def(
            "release_promote",
            "Promote an existing prerelease forward along a channel (defaults to `stable`). Fails closed if already stable or if the target would downgrade SemVer 2.0 precedence. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "channel": {
                        "type": "string",
                        "minLength": 1,
                        "description": "Target channel (defaults to stable; accepts any valid lowercase SemVer prerelease identifier such as alpha, beta, rc, dev, canary, preview)."
                    },
                    "defer_publish": { "type": "boolean" },
                    "no_push": { "type": "boolean" },
                    "skip_preflight": { "type": "array", "items": { "type": "string" } },
                    "dry_run": { "type": "boolean" },
                    "package": { "type": "string", "minLength": 1 }
                }
            }),
            true,
            true,
        ),
        mutating_def(
            "release_publish",
            "Close a deferred release (create tag, push refs, run [publish] commands, dispatch on_post_release). Requires human approval via `elicitation/create`; refuses `--notes-file -`.",
            json!({
                "type": "object",
                "required": ["root", "tag"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "tag": { "type": "string", "minLength": 1 },
                    "commit": { "type": "string", "minLength": 1 },
                    "notes_file": { "type": "string", "minLength": 1 },
                    "require_gate": { "type": "array", "items": { "type": "string" } },
                    "resume": { "type": "boolean" },
                    "dry_run": { "type": "boolean" },
                    "package": { "type": "string", "minLength": 1 }
                }
            }),
            true,
            true,
        ),
        mutating_def(
            "release_notes_sync",
            "Synchronize published release notes for an existing tag through a forge.v1 plugin without modifying Git history, tags, or attestations. Requires human approval via `elicitation/create`; refuses `notes_file: \"-\"`.",
            json!({
                "type": "object",
                "required": ["root", "tag"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "tag": { "type": "string", "minLength": 1 },
                    "notes_file": { "type": "string", "minLength": 1 },
                    "plugin": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" }
                }
            }),
            false,
            true,
        ),
        mutating_def(
            "config_init",
            "Scaffold or update cutver.toml by discovering workspace manifests. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "update": { "type": "boolean" },
                    "force": { "type": "boolean" },
                    "no_template": { "type": "boolean" },
                    "dry_run": { "type": "boolean" }
                }
            }),
            false,
            false,
        ),
        mutating_def(
            "gate_attest",
            "Write a gate verdict attestation for a commit SHA. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root", "gate", "commit", "conclusion"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "gate": { "type": "string", "minLength": 1 },
                    "commit": { "type": "string", "minLength": 1 },
                    "conclusion": { "type": "string", "enum": ["success", "failure"] },
                    "run": { "type": "string", "minLength": 1 },
                    "sign_key": { "type": "string", "minLength": 1 },
                    "artifacts": { "type": "array", "items": { "type": "string" } }
                }
            }),
            false,
            false,
        ),
        mutating_def(
            "gate_add",
            "Declare a required gate in [gates] require inside cutver.toml. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root", "name"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "name": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" }
                }
            }),
            false,
            false,
        ),
        mutating_def(
            "gate_remove",
            "Remove a required gate from [gates] require inside cutver.toml. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root", "name"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "name": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" }
                }
            }),
            true,
            false,
        ),
        mutating_def(
            "plugin_add",
            "Install a plugin from the Cutver registry into cache and cutver.toml. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root", "name"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "name": { "type": "string", "minLength": 1 },
                    "version": { "type": "string", "minLength": 1 },
                    "registry": { "type": "string", "minLength": 1 },
                    "events": { "type": "array", "items": { "type": "string" } },
                    "manifest_match": { "type": "array", "items": { "type": "string" } },
                    "force": { "type": "boolean" },
                    "dry_run": { "type": "boolean" }
                }
            }),
            false,
            true,
        ),
        mutating_def(
            "plugin_update",
            "Update declared plugins to the latest matching release from the registry. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "name": { "type": "string", "minLength": 1 },
                    "version": { "type": "string", "minLength": 1 },
                    "registry": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" }
                }
            }),
            false,
            true,
        ),
        mutating_def(
            "plugin_remove",
            "Remove a [plugins.<name>] declaration and its unreferenced cached artifact. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root", "name"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "name": { "type": "string", "minLength": 1 },
                    "keep_artifact": { "type": "boolean" }
                }
            }),
            true,
            false,
        ),
        mutating_def(
            "plugin_restore",
            "Fetch missing declared plugin artifacts from the registry into the local cache. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "registry": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" }
                }
            }),
            false,
            true,
        ),
        mutating_def(
            "doctor_fix",
            "Atomically repair unambiguous lockstep manifest drift under RAII rollback. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root"],
                "additionalProperties": false,
                "properties": { "root": root_prop(), "dry_run": { "type": "boolean" } }
            }),
            false,
            false,
        ),
        mutating_def(
            "manifest_set",
            "Surgically set manifest versions to an explicit SemVer version under atomic rollback. Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root", "version"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "version": { "type": "string", "minLength": 1 },
                    "path": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" }
                }
            }),
            false,
            false,
        ),
        mutating_def(
            "release_rollback",
            "Roll back a local-only release commit and tag (refuses pushed commits or remote tags). Requires human approval via `elicitation/create`.",
            json!({
                "type": "object",
                "required": ["root"],
                "additionalProperties": false,
                "properties": {
                    "root": root_prop(),
                    "tag": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" }
                }
            }),
            true,
            false,
        ),
    ]
}

fn mutating_def(name: &str, description: &str, input_schema: Value, destructive: bool, open_world: bool) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
        "annotations": {
            "readOnlyHint": false,
            "destructiveHint": destructive,
            "idempotentHint": false,
            "openWorldHint": open_world
        }
    })
}
