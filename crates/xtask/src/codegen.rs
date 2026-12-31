//! Deterministic contract artifact generator and drift checker (ADR-0024).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use cutver_core::contract::{ERROR_CATALOG, OPERATION_CATALOG, SCHEMA_VERSION};
use serde_json::{Value, json};

use crate::typescript;

const OUTPUT_DIR: &str = "contracts/generated";

/// Writes or byte-checks every generated contract file under `contracts/generated/`.
pub fn run(repo_root: &Path, check_only: bool) -> Result<(), String> {
    let out_dir = repo_root.join(OUTPUT_DIR);
    let artifacts = build_artifacts()?;

    if check_only {
        return check_artifacts(&out_dir, &artifacts);
    }
    fs::create_dir_all(&out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;
    for (filename, content) in artifacts {
        let path = out_dir.join(filename);
        fs::write(&path, content).map_err(|e| format!("write {}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn check_artifacts(out_dir: &Path, artifacts: &[(&str, String)]) -> Result<(), String> {
    let mut drifted = Vec::new();
    for (filename, expected) in artifacts {
        let path: PathBuf = out_dir.join(filename);
        let actual = fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n"));
        match actual {
            Ok(text) if text == *expected => {}
            Ok(_) => drifted.push(format!("{filename} is out of date")),
            Err(err) => drifted.push(format!("{filename} missing or unreadable: {err}")),
        }
    }
    if drifted.is_empty() {
        return Ok(());
    }
    Err(format!(
        "generated contracts drifted ({}); run `cargo run --locked -p xtask -- codegen`",
        drifted.join(", ")
    ))
}

fn build_artifacts() -> Result<Vec<(&'static str, String)>, String> {
    let operations_json = render_json(&operations_document())?;
    let machine_schema = render_json(&machine_contract_schema())?;
    let ts_contract = typescript::render();
    Ok(vec![
        ("cutver-operations.json", operations_json),
        ("cutver-machine-contract.schema.json", machine_schema),
        ("cutver-contract.ts", ts_contract),
    ])
}

fn render_json(value: &Value) -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(value).map_err(|e| format!("serialize JSON: {e}"))?;
    text.push('\n');
    Ok(text)
}

fn operations_document() -> Value {
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "operations": OPERATION_CATALOG,
        "errors": ERROR_CATALOG,
    })
}

fn machine_contract_schema() -> Value {
    let error_codes: Vec<&str> = ERROR_CATALOG.iter().map(|e| e.code).collect();
    let op_ids: Vec<&str> = OPERATION_CATALOG.iter().map(|o| o.id).collect();
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://cutver.dev/schemas/cutver-machine-contract.schema.json",
        "title": "Cutver Machine Contract",
        "type": "object",
        "properties": {
            "schemaVersion": { "const": SCHEMA_VERSION }
        },
        "required": ["schemaVersion"],
        "$defs": {
            "FailureCode": { "type": "string", "enum": error_codes },
            "OperationId": { "type": "string", "enum": op_ids },
            "PlanDigest": { "type": "string", "pattern": "^[0-9a-f]{64}$" },
            "EventTier": { "type": "string", "enum": ["lifecycle", "stream"] },
            "RunPhase": {
                "type": "string",
                "enum": [
                    "load_config", "inspect_git", "compute_plan", "preflight",
                    "await_auth", "apply", "hooks", "git", "publish", "rollback", "finished"
                ]
            },
            "ErrorEnvelope": {
                "type": "object",
                "additionalProperties": false,
                "required": ["schemaVersion", "error"],
                "properties": {
                    "schemaVersion": { "const": SCHEMA_VERSION },
                    "error": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["code", "exitCode", "message"],
                        "properties": {
                            "code": { "$ref": "#/$defs/FailureCode" },
                            "exitCode": { "type": "integer", "minimum": 1 },
                            "message": { "type": "string" }
                        }
                    }
                }
            },
            "EngineEvent": {
                "oneOf": [
                    event_def("run_started", &["operation"]),
                    event_def("phase_changed", &["phase"]),
                    event_def("step_progress", &["step", "detail"]),
                    event_def("plan_computed", &["digest", "tag"]),
                    event_def("warning", &["message"]),
                    event_def("process_output", &["stream", "line"]),
                    event_def("rollback_triggered", &["reason"]),
                    event_def("run_finished", &["ok", "summary"])
                ]
            },
            "EventEnvelope": {
                "type": "object",
                "additionalProperties": false,
                "required": ["schemaVersion", "run_id", "seq", "ts", "repo", "tier", "phase", "event"],
                "properties": {
                    "schemaVersion": { "const": SCHEMA_VERSION },
                    "run_id": { "type": "string", "minLength": 1 },
                    "seq": { "type": "integer", "minimum": 0 },
                    "ts": { "type": "string" },
                    "repo": { "type": "string" },
                    "tier": { "$ref": "#/$defs/EventTier" },
                    "phase": { "$ref": "#/$defs/RunPhase" },
                    "event": { "$ref": "#/$defs/EngineEvent" }
                }
            },
            "OperationSpec": {
                "type": "object",
                "additionalProperties": false,
                "required": ["id", "noun", "verb", "mutating", "requires_authorization", "feature_gate"],
                "properties": {
                    "id": { "$ref": "#/$defs/OperationId" },
                    "noun": { "type": "string" },
                    "verb": { "type": "string" },
                    "mutating": { "type": "boolean" },
                    "requires_authorization": { "type": "boolean" },
                    "feature_gate": { "type": ["string", "null"] }
                }
            },
            "ReleaseDocument": {
                "type": "object",
                "required": ["released", "deferred", "version", "tag", "commit", "manifests", "publish_commands", "commit_message"]
            },
            "PublishDocument": {
                "type": "object",
                "required": ["tag", "commit", "dry_run", "tag_skipped", "pushed_refs", "floating_tag_moved", "publish_commands", "post_release"]
            },
            "DoctorReport": {
                "type": "object",
                "required": ["ok", "checks", "version_drift", "warnings", "plugins", "needs"]
            }
        }
    })
}

fn event_def(kind: &str, fields: &[&str]) -> Value {
    let mut properties = serde_json::Map::new();
    properties.insert("kind".to_string(), json!({ "const": kind }));
    let mut required = vec!["kind".to_string()];
    for field in fields {
        required.push((*field).to_string());
        let ty = if *field == "ok" { "boolean" } else { "string" };
        properties.insert((*field).to_string(), json!({ "type": ty }));
    }
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": required,
        "properties": properties
    })
}
