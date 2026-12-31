//! Single-source Draft 2020-12 JSON Schema for Cutver's machine contract (ADR-0024).
//!
//! Shared by both `cutver config schema` and `xtask codegen` so published crate tarballs stay
//! self-contained without cross-crate `include_str!` paths.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use super::{ERROR_CATALOG, OPERATION_CATALOG, SCHEMA_VERSION};

/// Builds the canonical Draft 2020-12 machine-contract JSON Schema document.
pub fn machine_contract_schema() -> Value {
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
