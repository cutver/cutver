//! Canonical JSON Schema (Draft 2020-12) for the Cutver plugin wire contract.
//!
//! Covers the invocation envelope ([`PluginInvocation`]) and every capability
//! request and response DTO across `manifest.v1`, `lifecycle.v1`,
//! `changelog.v1`, `versioning.v1`, `forge.v1`, `check.v1`, and `publish.v1`.

use schemars::JsonSchema;
use serde_json::{Map, Value, json};

use crate::{
    Capability, ChangelogRenderRequest, ChangelogRenderResponse, CheckFinding, CheckGateVerdict, CheckInspectRequest,
    CheckInspectResponse, CheckPhase, CheckStatus, ForgeAssetConflictMode, ForgeSyncNotesRequest,
    ForgeSyncNotesResponse, ForgeUploadAssetRequest, ForgeUploadAssetResponse, ForgeUpsertReleaseRequest,
    ForgeUpsertReleaseResponse, ManifestDependency, ManifestDependencyKind, ManifestLockfileEntry,
    ManifestReadDependenciesRequest, ManifestReadDependenciesResponse, ManifestReadLockfileRequest,
    ManifestReadLockfileResponse, ManifestReadRequest, ManifestReadResponse, ManifestWriteDependencyRequest,
    ManifestWriteDependencyResponse, ManifestWriteRequest, ManifestWriteResponse, PROTOCOL_VERSION, PluginCommitEntry,
    PluginContributor, PluginInvocation, PluginOperation, PostBumpPayload, PostCommitPayload, PostNotesSyncPayload,
    PostPromotePayload, PostPushPayload, PostReleasePayload, PostTagPayload, PreBumpPayload, PreBumpResponse,
    PrePromotePayload, PrePublishPayload, PublishFailedPayload, PublishPluginRequest, PublishPluginResponse,
    PublishStatus, RollbackPayload, VersioningComputeRequest, VersioningComputeResponse,
};

/// Canonical `$id` URI for the Cutver v1 plugin contract schema.
pub const CONTRACT_SCHEMA_ID: &str = "https://cutver.dev/schemas/plugin-contract/v1.json";

/// All 26 valid `(capability, operation, request_def)` bindings in the v1 wire contract.
const OPERATION_BINDINGS: [(&str, &str, &str); 26] = [
    ("manifest.v1", "read", "ManifestReadRequest"),
    ("manifest.v1", "write", "ManifestWriteRequest"),
    ("manifest.v1", "read_dependencies", "ManifestReadDependenciesRequest"),
    (
        "manifest.v1",
        "write_dependency_requirement",
        "ManifestWriteDependencyRequest",
    ),
    ("manifest.v1", "read_lockfile", "ManifestReadLockfileRequest"),
    ("lifecycle.v1", "on_pre_bump", "PreBumpPayload"),
    ("lifecycle.v1", "on_post_bump", "PostBumpPayload"),
    ("lifecycle.v1", "on_post_commit", "PostCommitPayload"),
    ("lifecycle.v1", "on_pre_publish", "PrePublishPayload"),
    ("lifecycle.v1", "on_post_tag", "PostTagPayload"),
    ("lifecycle.v1", "on_post_push", "PostPushPayload"),
    ("lifecycle.v1", "on_post_release", "PostReleasePayload"),
    ("lifecycle.v1", "on_pre_promote", "PrePromotePayload"),
    ("lifecycle.v1", "on_post_promote", "PostPromotePayload"),
    ("lifecycle.v1", "on_post_notes_sync", "PostNotesSyncPayload"),
    ("lifecycle.v1", "on_rollback", "RollbackPayload"),
    ("lifecycle.v1", "on_publish_failed", "PublishFailedPayload"),
    ("changelog.v1", "render", "ChangelogRenderRequest"),
    ("versioning.v1", "compute", "VersioningComputeRequest"),
    ("forge.v1", "upsert_release", "ForgeUpsertReleaseRequest"),
    ("forge.v1", "sync_notes", "ForgeSyncNotesRequest"),
    ("forge.v1", "upload_asset", "ForgeUploadAssetRequest"),
    ("check.v1", "inspect", "CheckInspectRequest"),
    ("publish.v1", "verify", "PublishPluginRequest"),
    ("publish.v1", "dry_run", "PublishPluginRequest"),
    ("publish.v1", "publish", "PublishPluginRequest"),
];

/// All 13 strict response DTO definitions in `$defs`.
const RESPONSE_DEFS: [&str; 13] = [
    "ManifestReadResponse",
    "ManifestWriteResponse",
    "ManifestReadDependenciesResponse",
    "ManifestWriteDependencyResponse",
    "ManifestReadLockfileResponse",
    "PreBumpResponse",
    "ChangelogRenderResponse",
    "VersioningComputeResponse",
    "ForgeUpsertReleaseResponse",
    "ForgeSyncNotesResponse",
    "ForgeUploadAssetResponse",
    "CheckInspectResponse",
    "PublishPluginResponse",
];

/// Root schema document grouping the envelope and every capability contract.
#[derive(Debug, JsonSchema)]
#[schemars(title = "CutverPluginContract")]
pub struct PluginContractSchema {
    /// Envelope wrapping every host-to-plugin invocation.
    pub invocation: PluginInvocation,
    /// Supported capability wire identifiers.
    pub capability: Capability,
    /// Supported operation wire identifiers.
    pub operation: PluginOperation,
    /// Request and response DTOs for `manifest.v1`.
    pub manifest_v1: ManifestV1Schema,
    /// Request and response DTOs for `lifecycle.v1`.
    pub lifecycle_v1: LifecycleV1Schema,
    /// Request and response DTOs for `changelog.v1`.
    pub changelog_v1: ChangelogV1Schema,
    /// Request and response DTOs for `versioning.v1`.
    pub versioning_v1: VersioningV1Schema,
    /// Request and response DTOs for `forge.v1`.
    pub forge_v1: ForgeV1Schema,
    /// Request and response DTOs for `check.v1`.
    pub check_v1: CheckV1Schema,
    /// Request and response DTOs for `publish.v1`.
    pub publish_v1: PublishV1Schema,
}

/// DTOs for the `manifest.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct ManifestV1Schema {
    /// Request DTO for `manifest.v1` `read`.
    pub read_request: ManifestReadRequest,
    /// Response DTO for `manifest.v1` `read`.
    pub read_response: ManifestReadResponse,
    /// Request DTO for `manifest.v1` `write`.
    pub write_request: ManifestWriteRequest,
    /// Response DTO for `manifest.v1` `write`.
    pub write_response: ManifestWriteResponse,
    /// Dependency edge classification enum.
    pub dependency_kind: ManifestDependencyKind,
    /// Single declared dependency edge DTO.
    pub dependency: ManifestDependency,
    /// Single workspace lockfile entry DTO.
    pub lockfile_entry: ManifestLockfileEntry,
    /// Request DTO for `manifest.v1` `read_dependencies`.
    pub read_dependencies_request: ManifestReadDependenciesRequest,
    /// Response DTO for `manifest.v1` `read_dependencies`.
    pub read_dependencies_response: ManifestReadDependenciesResponse,
    /// Request DTO for `manifest.v1` `write_dependency_requirement`.
    pub write_dependency_request: ManifestWriteDependencyRequest,
    /// Response DTO for `manifest.v1` `write_dependency_requirement`.
    pub write_dependency_response: ManifestWriteDependencyResponse,
    /// Request DTO for `manifest.v1` `read_lockfile`.
    pub read_lockfile_request: ManifestReadLockfileRequest,
    /// Response DTO for `manifest.v1` `read_lockfile`.
    pub read_lockfile_response: ManifestReadLockfileResponse,
}

/// DTOs for the `lifecycle.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct LifecycleV1Schema {
    /// Payload DTO for `on_pre_bump`.
    pub pre_bump_payload: PreBumpPayload,
    /// Response DTO for `on_pre_bump`.
    pub pre_bump_response: PreBumpResponse,
    /// Payload DTO for `on_post_bump`.
    pub post_bump_payload: PostBumpPayload,
    /// Payload DTO for `on_post_commit`.
    pub post_commit_payload: PostCommitPayload,
    /// Payload DTO for `on_pre_publish`.
    pub pre_publish_payload: PrePublishPayload,
    /// Payload DTO for `on_post_tag`.
    pub post_tag_payload: PostTagPayload,
    /// Payload DTO for `on_post_push`.
    pub post_push_payload: PostPushPayload,
    /// Payload DTO for `on_post_release`.
    pub post_release_payload: PostReleasePayload,
    /// Payload DTO for `on_pre_promote`.
    pub pre_promote_payload: PrePromotePayload,
    /// Payload DTO for `on_post_promote`.
    pub post_promote_payload: PostPromotePayload,
    /// Payload DTO for `on_post_notes_sync`.
    pub post_notes_sync_payload: PostNotesSyncPayload,
    /// Payload DTO for `on_rollback`.
    pub rollback_payload: RollbackPayload,
    /// Payload DTO for `on_publish_failed`.
    pub publish_failed_payload: PublishFailedPayload,
}

/// DTOs for the `changelog.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct ChangelogV1Schema {
    /// Request DTO for `changelog.v1` `render`.
    pub render_request: ChangelogRenderRequest,
    /// Response DTO for `changelog.v1` `render`.
    pub render_response: ChangelogRenderResponse,
    /// Commit entry DTO passed to changelog renderers.
    pub commit_entry: PluginCommitEntry,
    /// Contributor DTO passed to changelog renderers.
    pub contributor: PluginContributor,
}

/// DTOs for the `versioning.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct VersioningV1Schema {
    /// Request DTO for `versioning.v1` `compute`.
    pub compute_request: VersioningComputeRequest,
    /// Response DTO for `versioning.v1` `compute`.
    pub compute_response: VersioningComputeResponse,
}

/// DTOs for the `forge.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct ForgeV1Schema {
    /// Conflict handling policy enum for release asset uploads.
    pub asset_conflict_mode: ForgeAssetConflictMode,
    /// Request DTO for `forge.v1` `upsert_release`.
    pub upsert_release_request: ForgeUpsertReleaseRequest,
    /// Response DTO for `forge.v1` `upsert_release`.
    pub upsert_release_response: ForgeUpsertReleaseResponse,
    /// Request DTO for `forge.v1` `sync_notes`.
    pub sync_notes_request: ForgeSyncNotesRequest,
    /// Response DTO for `forge.v1` `sync_notes`.
    pub sync_notes_response: ForgeSyncNotesResponse,
    /// Request DTO for `forge.v1` `upload_asset`.
    pub upload_asset_request: ForgeUploadAssetRequest,
    /// Response DTO for `forge.v1` `upload_asset`.
    pub upload_asset_response: ForgeUploadAssetResponse,
}

/// DTOs for the `check.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct CheckV1Schema {
    /// Typed status enum for `check.v1` inspections and findings.
    pub status: CheckStatus,
    /// Phase enum indicating where a `check.v1` plugin runs.
    pub phase: CheckPhase,
    /// Structured finding DTO emitted by a `check.v1` plugin.
    pub finding: CheckFinding,
    /// Optional gate verdict DTO emitted by a `check.v1` plugin.
    pub gate_verdict: CheckGateVerdict,
    /// Request DTO for `check.v1` `inspect`.
    pub inspect_request: CheckInspectRequest,
    /// Response DTO for `check.v1` `inspect`.
    pub inspect_response: CheckInspectResponse,
}

/// DTOs for the `publish.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct PublishV1Schema {
    /// Typed status enum for `publish.v1` receipts.
    pub status: PublishStatus,
    /// Request DTO for `publish.v1` `verify`, `dry_run`, and `publish`.
    pub request: PublishPluginRequest,
    /// Response DTO for `publish.v1` `verify`, `dry_run`, and `publish`.
    pub response: PublishPluginResponse,
}

/// Builds the canonical JSON Schema document as a [`serde_json::Value`].
#[must_use]
pub fn contract_schema() -> Value {
    let schema = schemars::schema_for!(PluginContractSchema);
    let mut value = serde_json::to_value(&schema).expect("cutver-pdk schema serialization is infallible");
    harden_contract_schema(&mut value);
    value
}

/// Renders the canonical JSON Schema document as pretty-printed JSON with a trailing newline.
#[must_use]
pub fn contract_schema_json() -> String {
    let value = contract_schema();
    let mut json = serde_json::to_string_pretty(&value).expect("cutver-pdk schema JSON formatting is infallible");
    json.push('\n');
    json
}

fn harden_contract_schema(root: &mut Value) {
    let Some(root_obj) = root.as_object_mut() else {
        return;
    };
    root_obj.insert("$id".to_string(), json!(CONTRACT_SCHEMA_ID));

    let Some(defs) = root_obj.get_mut("$defs").and_then(Value::as_object_mut) else {
        return;
    };

    harden_invocation(defs);
    harden_responses(defs);
    harden_forge_constraints(defs);
}

fn harden_invocation(defs: &mut Map<String, Value>) {
    let Some(inv) = defs.get_mut("PluginInvocation").and_then(Value::as_object_mut) else {
        return;
    };
    if let Some(protocol) = inv
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .and_then(|props| props.get_mut("protocol"))
        .and_then(Value::as_object_mut)
    {
        protocol.insert("const".to_string(), json!(PROTOCOL_VERSION));
    }

    let valid_pairs: Vec<Value> = OPERATION_BINDINGS
        .iter()
        .map(|(cap, op, _)| {
            json!({
                "properties": {
                    "capability": { "const": cap },
                    "operation": { "const": op }
                }
            })
        })
        .collect();
    inv.insert("anyOf".to_string(), Value::Array(valid_pairs));

    let dispatch_rules: Vec<Value> = OPERATION_BINDINGS
        .iter()
        .map(|(cap, op, req_def)| {
            json!({
                "if": {
                    "properties": {
                        "capability": { "const": cap },
                        "operation": { "const": op }
                    },
                    "required": ["capability", "operation"]
                },
                "then": {
                    "properties": {
                        "payload": { "$ref": format!("#/$defs/{req_def}") }
                    }
                }
            })
        })
        .collect();
    inv.insert("allOf".to_string(), Value::Array(dispatch_rules));
}

fn harden_responses(defs: &mut Map<String, Value>) {
    for name in RESPONSE_DEFS {
        let Some(def) = defs.get_mut(name).and_then(Value::as_object_mut) else {
            continue;
        };
        def.insert("additionalProperties".to_string(), json!(false));
        if let Some(props) = def.get_mut("properties").and_then(Value::as_object_mut) {
            props.insert(
                "protocol".to_string(),
                json!({
                    "description": "Optional wire protocol version echoed by the plugin.",
                    "type": "string",
                    "const": PROTOCOL_VERSION
                }),
            );
        }
    }
}

fn harden_forge_constraints(defs: &mut Map<String, Value>) {
    if let Some(sha256) = defs
        .get_mut("ForgeUploadAssetRequest")
        .and_then(Value::as_object_mut)
        .and_then(|def| def.get_mut("properties"))
        .and_then(Value::as_object_mut)
        .and_then(|props| props.get_mut("sha256"))
        .and_then(Value::as_object_mut)
    {
        sha256.insert("pattern".to_string(), json!("^[0-9a-fA-F]{64}$"));
    }

    if let Some(resp) = defs.get_mut("ForgeUploadAssetResponse").and_then(Value::as_object_mut) {
        resp.insert(
            "not".to_string(),
            json!({
                "properties": {
                    "uploaded": { "const": true },
                    "skipped": { "const": true }
                },
                "required": ["uploaded", "skipped"]
            }),
        );
    }
}
