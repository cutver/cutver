//! Ecosystem-agnostic workspace dependency graph and deterministic read-only guards (ADR-0017).
//!
//! Zero ecosystem-specific parsing lives here: every manifest adapter (built-in or `manifest.v1`
//! plugin) projects its packages, dependencies, and lockfile entries into the shared types in
//! [`model`], and [`checks`] evaluates consistency, DAG cycles, and lockfile agreement purely in
//! memory.

mod cascade;
#[cfg(test)]
mod cascade_tests;
mod checks;
mod inspect;
mod model;
mod req;
#[cfg(test)]
mod req_tests;
#[cfg(test)]
mod tests;

pub use cascade::{CascadeError, CascadeUpdate, plan_cascade};
pub use checks::{
    ConstraintMismatch, DependencyCycle, LockfileMismatch, WorkspaceDiagnostics, evaluate, evaluate_scoped,
};
pub use inspect::{LoadedManifest, analyze_loaded, inspect_workspace};
pub use model::{
    DeclaredDependencies, DeclaredDependency, DependencyKind, InternalDependency, LockfileEntry, WorkspaceGraph,
    WorkspacePackage,
};
pub(crate) use req::is_valid_scoped_npm_name;
pub use req::normalize_pkg_alias;
