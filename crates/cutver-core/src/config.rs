pub(crate) mod artifact;
mod deprecations;
mod discovery;
pub mod gates;
mod git;
pub(crate) mod glob;
mod hooks;
pub mod needs;
mod path;
mod preflight;
mod publish;
mod release_notes;
mod types;
mod validation;
mod workspace;

pub use artifact::Artifact;
// `Deprecation.kind` is a public field, so `DeprecationKind` is already this module's public API:
// naming it is what makes a public struct a caller can actually construct.
pub use deprecations::{
    DEPRECATIONS, Deprecation, DeprecationKind, REMOVAL_VERSION, deprecations_in, deprecations_in_document,
};
pub use discovery::{discover, load};
pub use gates::Gates;
pub use git::Git;
pub use hooks::{HookSpec, HookWhen, Hooks};
pub use needs::{Need, NeedKind, NeedStatus, Needs, PhaseNeeds};
pub use path::ManifestPath;
pub use publish::Publish;
pub use release_notes::ReleaseNotes;
pub use types::*;
pub use workspace::{ReleaseUnits, VersioningMode, Workspace, WorkspaceConfigError};
