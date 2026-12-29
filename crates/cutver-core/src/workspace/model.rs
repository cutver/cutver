//! Pure domain types for the ecosystem-agnostic workspace dependency graph (ADR-0017 Phase 1).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use semver::Version;

use crate::config::VersioningMode;

/// Dependency edge classification shared across all manifest adapters.
pub use cutver_pdk::ManifestDependencyKind as DependencyKind;

/// One declared dependency edge extracted from a manifest before internal resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredDependency {
    pub name: String,
    pub requirement: Option<String>,
    pub kind: DependencyKind,
    pub optional: bool,
    pub path: Option<String>,
}

/// Dependencies reported by a manifest adapter for one manifest file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeclaredDependencies {
    pub package_id: Option<String>,
    pub dependencies: Vec<DeclaredDependency>,
}

/// One versioned package participating in a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspacePackage {
    pub id: String,
    pub manifest_path: String,
    pub version: Version,
    pub versioning: VersioningMode,
}

/// One resolved dependency edge targeting a member package in the same workspace.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InternalDependency {
    pub from: String,
    pub from_manifest: String,
    pub to: String,
    pub declared_to: Option<String>,
    pub requirement: Option<String>,
    pub kind: DependencyKind,
    pub optional: bool,
}

impl InternalDependency {
    /// Returns the exact dependency name spelled in the dependent manifest.
    pub fn declared_name(&self) -> &str {
        self.declared_to.as_deref().unwrap_or(&self.to)
    }
}

/// One resolved entry extracted from a workspace lockfile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockfileEntry {
    pub package: String,
    pub version: String,
    pub local: bool,
}

/// Validated view of workspace packages and their resolved internal dependency edges.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceGraph {
    pub packages: Vec<WorkspacePackage>,
    pub edges: Vec<InternalDependency>,
}

impl WorkspaceGraph {
    /// Constructs a deterministically ordered graph from packages and internal edges.
    pub fn new(mut packages: Vec<WorkspacePackage>, mut edges: Vec<InternalDependency>) -> Self {
        packages.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.manifest_path.cmp(&b.manifest_path)));
        edges.sort();
        Self { packages, edges }
    }

    /// Returns the package with the given identifier, if present.
    pub fn package(&self, id: &str) -> Option<&WorkspacePackage> {
        self.packages.iter().find(|pkg| pkg.id == id)
    }

    /// Returns all outgoing internal dependencies declared by `id`.
    pub fn dependencies_of(&self, id: &str) -> Vec<&InternalDependency> {
        self.edges.iter().filter(|edge| edge.from == id).collect()
    }

    /// Returns all internal dependencies pointing to `id`.
    pub fn reverse_dependents_of(&self, id: &str) -> Vec<&InternalDependency> {
        self.edges.iter().filter(|edge| edge.to == id).collect()
    }

    /// Computes a deterministic topological order over `Normal` and `Build` edges.
    ///
    /// Returns `None` when a blocking cycle prevents ordering.
    pub fn topological_order(&self) -> Option<Vec<&str>> {
        let mut indegree: BTreeMap<&str, usize> = self.packages.iter().map(|p| (p.id.as_str(), 0)).collect();
        let mut adjacency: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();

        for edge in &self.edges {
            if edge.kind == DependencyKind::Dev {
                continue;
            }
            if !indegree.contains_key(edge.from.as_str()) || !indegree.contains_key(edge.to.as_str()) {
                continue;
            }
            if adjacency
                .entry(edge.to.as_str())
                .or_default()
                .insert(edge.from.as_str())
                && let Some(count) = indegree.get_mut(edge.from.as_str())
            {
                *count += 1;
            }
        }

        let mut ready: VecDeque<&str> = indegree
            .iter()
            .filter_map(|(id, count)| (*count == 0).then_some(*id))
            .collect();
        let mut order = Vec::with_capacity(indegree.len());

        while let Some(node) = ready.pop_front() {
            order.push(node);
            let Some(dependents) = adjacency.get(node) else {
                continue;
            };
            for dep in dependents {
                let Some(count) = indegree.get_mut(dep) else {
                    continue;
                };
                *count -= 1;
                if *count == 0 {
                    ready.push_back(dep);
                }
            }
        }

        (order.len() == self.packages.len()).then_some(order)
    }
}
