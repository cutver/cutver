//! The Cutver plugin wire contract.
//!
//! This crate owns the types that cross the host/plugin boundary: the capability
//! and operation domains, the invocation envelope, and every capability request
//! and response DTO. Both the Cutver core and the plugin SDKs depend on this
//! crate, so the contract is defined exactly once and cannot drift between them.
//!
//! The only dependencies are `serde` and `serde_json`: every dependency added
//! here is compiled into every plugin binary, so the surface stays intentionally
//! thin and `wasm32-wasip1`-friendly.

mod changelog;
mod check;
mod forge;
mod invocation;
mod lifecycle;
mod lifecycle_ext;
mod manifest;
mod manifest_workspace;
mod publish;
#[cfg(feature = "schema")]
pub mod schema;
mod types;
mod versioning;

pub use changelog::{ChangelogRenderRequest, ChangelogRenderResponse, PluginCommitEntry, PluginContributor};
pub use check::{CheckFinding, CheckGateVerdict, CheckInspectRequest, CheckInspectResponse, CheckPhase, CheckStatus};
pub use forge::{
    ForgeAssetConflictMode, ForgeSyncNotesRequest, ForgeSyncNotesResponse, ForgeUploadAssetRequest,
    ForgeUploadAssetResponse, ForgeUpsertReleaseRequest, ForgeUpsertReleaseResponse,
};
pub use invocation::{PROTOCOL_VERSION, PluginInvocation};
pub use lifecycle::{PostBumpPayload, PostReleasePayload, PreBumpPayload, PreBumpResponse};
pub use lifecycle_ext::{
    PostCommitPayload, PostNotesSyncPayload, PostPromotePayload, PostPushPayload, PostTagPayload, PrePromotePayload,
    PrePublishPayload, PublishFailedPayload, RollbackPayload,
};
pub use manifest::{ManifestReadRequest, ManifestReadResponse, ManifestWriteRequest, ManifestWriteResponse};
pub use manifest_workspace::{
    ManifestDependency, ManifestDependencyKind, ManifestLockfileEntry, ManifestReadDependenciesRequest,
    ManifestReadDependenciesResponse, ManifestReadLockfileRequest, ManifestReadLockfileResponse,
    ManifestWriteDependencyRequest, ManifestWriteDependencyResponse,
};
pub use publish::{PublishPluginRequest, PublishPluginResponse, PublishStatus};
pub use types::{Capability, ParseCapabilityError, ParsePluginOperationError, PluginOperation};
pub use versioning::{VersioningComputeRequest, VersioningComputeResponse};
