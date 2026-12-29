//! The polymorphic editing contract every manifest kind implements (Pillar IV.3).

use super::Error;
use crate::workspace::{DeclaredDependencies, DependencyKind, LockfileEntry};
use semver::Version;

pub trait ManifestEditor: std::fmt::Debug + Send + Sync {
    fn read_version(&self, content: &str) -> Result<Version, Error>;
    fn write_version(&self, content: &str, version: &Version) -> Result<String, Error>;

    /// The template renderer behind this editor, when it is a `kind = "template"` sink.
    ///
    /// Defaults to `None` so the five in-place editors need no change: a sink is the only editor
    /// that generates its file from the release context instead of rewriting a version token.
    fn as_template(&self) -> Option<&super::TemplateEditor> {
        None
    }

    /// True when this manifest inherits its version from an enclosing workspace manifest
    /// (for example Cargo `version.workspace = true`) rather than declaring its own literal.
    fn inherits_workspace_version(&self, _content: &str) -> Result<bool, Error> {
        Ok(false)
    }

    /// True when this manifest derives its version from Git tags rather than storing a literal.
    fn uses_git_tag_version(&self) -> bool {
        false
    }

    /// Opt-in ADR-0017 port: reads the manifest's declared package id and dependencies.
    fn read_dependencies(&self, _content: &str) -> Result<Option<DeclaredDependencies>, Error> {
        Ok(None)
    }

    /// Opt-in ADR-0017 port: surgically rewrites one dependency version requirement.
    fn write_dependency_requirement(
        &self,
        _content: &str,
        _dependency: &str,
        _kind: DependencyKind,
        _current_requirement: &str,
        _next_requirement: &str,
    ) -> Result<String, Error> {
        Err(Error::UnsupportedWorkspaceOperation {
            operation: "write_dependency_requirement",
        })
    }

    /// Opt-in ADR-0017 port: workspace-relative lockfile paths associated with this manifest kind.
    fn lockfile_paths(&self) -> Vec<String> {
        Vec::new()
    }

    /// Opt-in ADR-0017 port: parses local and external entries from a workspace lockfile.
    fn read_lockfile(&self, _content: &str) -> Result<Option<Vec<LockfileEntry>>, Error> {
        Ok(None)
    }
}
