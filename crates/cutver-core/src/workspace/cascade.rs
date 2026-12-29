//! Pure in-memory dependency cascade planning over a [`WorkspaceGraph`] (ADR-0017 Phase 2).

use std::collections::BTreeMap;

use semver::Version;
use thiserror::Error;

use super::model::{DependencyKind, WorkspaceGraph};
use super::req::{compute_next_requirement, requirement_matches};

/// One surgical dependency requirement rewrite computed for a reverse dependent.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CascadeUpdate {
    pub from_manifest: String,
    pub kind: DependencyKind,
    pub to_package: String,
    pub declared_to: Option<String>,
    pub current_requirement: String,
    pub next_requirement: String,
    pub from_package: String,
}

impl CascadeUpdate {
    /// Returns the exact dependency name spelled in the dependent manifest.
    pub fn declared_name(&self) -> &str {
        self.declared_to.as_deref().unwrap_or(&self.to_package)
    }
}

/// Failure returned when a dependency requirement cannot be updated deterministically.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CascadeError {
    #[error(
        "cannot cascade '{to_package}' to {next_version} for dependent '{from_package}'\n  Where: {from_manifest} declares '{to_package}' with requirement '{requirement}'\n  Fix: update '{requirement}' in '{from_manifest}' manually (compound or open ranges that exclude {next_version} are not rewritten automatically). Nothing was written."
    )]
    UnsatisfiedCompoundRequirement {
        from_package: String,
        from_manifest: String,
        to_package: String,
        requirement: String,
        next_version: String,
    },
}

/// Computes deterministic, operator-preserving dependency requirement updates in memory.
///
/// Iterates the graph edges once so `Dev`-only cycles terminate cleanly without recursion.
pub fn plan_cascade(
    graph: &WorkspaceGraph,
    bumped: &BTreeMap<String, Version>,
) -> Result<Vec<CascadeUpdate>, CascadeError> {
    if bumped.is_empty() {
        return Ok(Vec::new());
    }
    let mut updates = Vec::new();
    for edge in &graph.edges {
        let Some(next_version) = bumped.get(&edge.to) else {
            continue;
        };
        let Some(current_req) = edge.requirement.as_deref() else {
            continue;
        };
        if edge.kind == DependencyKind::Dev
            && edge.optional
            && requirement_matches(current_req, next_version).unwrap_or(false)
        {
            continue;
        }
        let Some(next_req) = compute_next_requirement(current_req, next_version).map_err(|_| {
            CascadeError::UnsatisfiedCompoundRequirement {
                from_package: edge.from.clone(),
                from_manifest: edge.from_manifest.clone(),
                to_package: edge.to.clone(),
                requirement: current_req.to_string(),
                next_version: next_version.to_string(),
            }
        })?
        else {
            continue;
        };
        updates.push(CascadeUpdate {
            from_manifest: edge.from_manifest.clone(),
            kind: edge.kind,
            to_package: edge.to.clone(),
            declared_to: edge.declared_to.clone(),
            current_requirement: current_req.to_string(),
            next_requirement: next_req,
            from_package: edge.from.clone(),
        });
    }
    updates.sort();
    updates.dedup();
    Ok(updates)
}
