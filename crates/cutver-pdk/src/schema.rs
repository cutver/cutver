//! Canonical JSON Schema (Draft 2020-12) for the Cutver plugin wire contract.
//!
//! Covers the invocation envelope ([`PluginInvocation`]) and every capability
//! request and response DTO across `manifest.v1`, `lifecycle.v1`,
//! `changelog.v1`, `versioning.v1`, and `forge.v1`.

use schemars::JsonSchema;

use crate::{
    Capability, ChangelogRenderRequest, ChangelogRenderResponse, ForgeAssetConflictMode, ForgeSyncNotesRequest,
    ForgeSyncNotesResponse, ForgeUploadAssetRequest, ForgeUploadAssetResponse, ForgeUpsertReleaseRequest,
    ForgeUpsertReleaseResponse, ManifestDependency, ManifestDependencyKind, ManifestLockfileEntry,
    ManifestReadDependenciesRequest, ManifestReadDependenciesResponse, ManifestReadLockfileRequest,
    ManifestReadLockfileResponse, ManifestReadRequest, ManifestReadResponse, ManifestWriteDependencyRequest,
    ManifestWriteDependencyResponse, ManifestWriteRequest, ManifestWriteResponse, PluginCommitEntry, PluginContributor,
    PluginInvocation, PluginOperation, PostBumpPayload, PostCommitPayload, PostNotesSyncPayload, PostPromotePayload,
    PostPushPayload, PostReleasePayload, PostTagPayload, PreBumpPayload, PreBumpResponse, PrePromotePayload,
    PrePublishPayload, PublishFailedPayload, RollbackPayload, VersioningComputeRequest, VersioningComputeResponse,
};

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
}

/// DTOs for the `manifest.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct ManifestV1Schema {
    pub read_request: ManifestReadRequest,
    pub read_response: ManifestReadResponse,
    pub write_request: ManifestWriteRequest,
    pub write_response: ManifestWriteResponse,
    pub dependency_kind: ManifestDependencyKind,
    pub dependency: ManifestDependency,
    pub lockfile_entry: ManifestLockfileEntry,
    pub read_dependencies_request: ManifestReadDependenciesRequest,
    pub read_dependencies_response: ManifestReadDependenciesResponse,
    pub write_dependency_request: ManifestWriteDependencyRequest,
    pub write_dependency_response: ManifestWriteDependencyResponse,
    pub read_lockfile_request: ManifestReadLockfileRequest,
    pub read_lockfile_response: ManifestReadLockfileResponse,
}

/// DTOs for the `lifecycle.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct LifecycleV1Schema {
    pub pre_bump_payload: PreBumpPayload,
    pub pre_bump_response: PreBumpResponse,
    pub post_bump_payload: PostBumpPayload,
    pub post_commit_payload: PostCommitPayload,
    pub pre_publish_payload: PrePublishPayload,
    pub post_tag_payload: PostTagPayload,
    pub post_push_payload: PostPushPayload,
    pub post_release_payload: PostReleasePayload,
    pub pre_promote_payload: PrePromotePayload,
    pub post_promote_payload: PostPromotePayload,
    pub post_notes_sync_payload: PostNotesSyncPayload,
    pub rollback_payload: RollbackPayload,
    pub publish_failed_payload: PublishFailedPayload,
}

/// DTOs for the `changelog.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct ChangelogV1Schema {
    pub render_request: ChangelogRenderRequest,
    pub render_response: ChangelogRenderResponse,
    pub commit_entry: PluginCommitEntry,
    pub contributor: PluginContributor,
}

/// DTOs for the `versioning.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct VersioningV1Schema {
    pub compute_request: VersioningComputeRequest,
    pub compute_response: VersioningComputeResponse,
}

/// DTOs for the `forge.v1` capability.
#[derive(Debug, JsonSchema)]
pub struct ForgeV1Schema {
    pub asset_conflict_mode: ForgeAssetConflictMode,
    pub upsert_release_request: ForgeUpsertReleaseRequest,
    pub upsert_release_response: ForgeUpsertReleaseResponse,
    pub sync_notes_request: ForgeSyncNotesRequest,
    pub sync_notes_response: ForgeSyncNotesResponse,
    pub upload_asset_request: ForgeUploadAssetRequest,
    pub upload_asset_response: ForgeUploadAssetResponse,
}

/// Builds the canonical JSON Schema document as a [`serde_json::Value`].
#[must_use]
pub fn contract_schema() -> serde_json::Value {
    let schema = schemars::schema_for!(PluginContractSchema);
    serde_json::to_value(&schema).expect("cutver-pdk schema serialization is infallible")
}

/// Renders the canonical JSON Schema document as pretty-printed JSON with a trailing newline.
#[must_use]
pub fn contract_schema_json() -> String {
    let value = contract_schema();
    let mut json = serde_json::to_string_pretty(&value).expect("cutver-pdk schema JSON formatting is infallible");
    json.push('\n');
    json
}
