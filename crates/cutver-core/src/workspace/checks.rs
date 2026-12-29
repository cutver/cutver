//! Pure in-memory invariant checks over a [`WorkspaceGraph`] and lockfile entries.

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;

use super::model::{DependencyKind, InternalDependency, LockfileEntry, WorkspaceGraph, WorkspacePackage};
use super::req::requirement_matches;

/// One internal dependency whose declared version requirement does not match its target package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintMismatch {
    pub from: String,
    pub to: String,
    pub kind: DependencyKind,
    pub optional: bool,
    pub requirement: String,
    pub target_version: String,
    pub invalid_requirement: bool,
}

/// One deterministic cycle discovered in the internal dependency graph.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DependencyCycle {
    pub nodes: Vec<String>,
    pub involves_dev: bool,
}

/// One local workspace package whose lockfile entry is missing or disagrees with its manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockfileMismatch {
    pub lockfile: String,
    pub package: String,
    pub manifest_path: String,
    pub expected: String,
    pub actual: Option<String>,
}

/// Complete read-only diagnostic output for one workspace analysis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceDiagnostics {
    pub graph: WorkspaceGraph,
    pub constraint_mismatches: Vec<ConstraintMismatch>,
    pub constraint_warnings: Vec<ConstraintMismatch>,
    pub blocking_cycles: Vec<DependencyCycle>,
    pub dev_cycles: Vec<DependencyCycle>,
    pub lockfile_mismatches: Vec<LockfileMismatch>,
}

impl WorkspaceDiagnostics {
    /// Returns `true` when any drift condition should fail `doctor` (exit 2) and block `bump`.
    pub fn has_blocking_drift(&self) -> bool {
        !self.constraint_mismatches.is_empty()
            || !self.blocking_cycles.is_empty()
            || !self.lockfile_mismatches.is_empty()
    }

    /// Returns human-readable non-blocking warnings (for example dev-only cycles).
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        for cycle in &self.dev_cycles {
            out.push(format!(
                "dev dependency cycle detected: {}",
                format_cycle_path(&cycle.nodes)
            ));
        }
        for mismatch in &self.constraint_warnings {
            out.push(format!(
                "optional dev dependency '{}' -> '{}' declares '{}' while target is {}",
                mismatch.from, mismatch.to, mismatch.requirement, mismatch.target_version
            ));
        }
        out
    }

    /// Returns concise one-line blocker messages suitable for `cutver plan --json`.
    pub fn blocker_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for mismatch in &self.constraint_mismatches {
            out.push(format_constraint_blocker(mismatch));
        }
        for cycle in &self.blocking_cycles {
            out.push(format!(
                "internal dependency cycle detected: {}",
                format_cycle_path(&cycle.nodes)
            ));
        }
        for mismatch in &self.lockfile_mismatches {
            out.push(format_lockfile_blocker(mismatch));
        }
        out
    }

    /// Renders all blocking workspace failures into one concise multi-line diagnostic.
    pub fn render_summary(&self) -> String {
        self.blocker_lines().join("; ")
    }
}

/// Evaluates constraint consistency, DAG cycles, and lockfile agreement purely in memory.
pub fn evaluate(graph: WorkspaceGraph, lockfiles: &[(String, Vec<LockfileEntry>)]) -> WorkspaceDiagnostics {
    let empty_owners = BTreeMap::new();
    evaluate_scoped(graph, lockfiles, &empty_owners)
}

/// Evaluates workspace invariants while scoping each lockfile check to the packages that own it.
pub fn evaluate_scoped(
    graph: WorkspaceGraph,
    lockfiles: &[(String, Vec<LockfileEntry>)],
    lockfile_owners: &BTreeMap<String, BTreeSet<String>>,
) -> WorkspaceDiagnostics {
    let packages: BTreeMap<&str, &WorkspacePackage> = graph.packages.iter().map(|p| (p.id.as_str(), p)).collect();
    let (constraint_mismatches, constraint_warnings) = check_constraints(&graph.edges, &packages);
    let (blocking_cycles, dev_cycles) = find_cycles(&graph.edges, &packages);
    let lockfile_mismatches = check_lockfiles(&graph.packages, lockfiles, lockfile_owners);

    WorkspaceDiagnostics {
        graph,
        constraint_mismatches,
        constraint_warnings,
        blocking_cycles,
        dev_cycles,
        lockfile_mismatches,
    }
}

fn check_constraints(
    edges: &[InternalDependency],
    packages: &BTreeMap<&str, &WorkspacePackage>,
) -> (Vec<ConstraintMismatch>, Vec<ConstraintMismatch>) {
    let mut blocking = Vec::new();
    let mut warnings = Vec::new();

    for edge in edges {
        let Some(requirement) = edge.requirement.as_deref() else {
            continue;
        };
        let Some(target) = packages.get(edge.to.as_str()) else {
            continue;
        };
        let (invalid_requirement, matches) = match requirement_matches(requirement, &target.version) {
            Ok(matched) => (false, matched),
            Err(()) => (true, false),
        };
        if matches {
            continue;
        }
        let mismatch = ConstraintMismatch {
            from: edge.from.clone(),
            to: edge.to.clone(),
            kind: edge.kind,
            optional: edge.optional,
            requirement: requirement.to_string(),
            target_version: target.version.to_string(),
            invalid_requirement,
        };
        match (edge.kind, edge.optional) {
            (DependencyKind::Dev, true) => warnings.push(mismatch),
            _ => blocking.push(mismatch),
        }
    }

    (blocking, warnings)
}

fn find_cycles(
    edges: &[InternalDependency],
    packages: &BTreeMap<&str, &WorkspacePackage>,
) -> (Vec<DependencyCycle>, Vec<DependencyCycle>) {
    let nodes: Vec<&str> = packages.keys().copied().collect();
    let blocking_adj = build_adjacency(edges, packages, false);
    let all_adj = build_adjacency(edges, packages, true);

    let blocking_raw = collect_cycles(&nodes, &blocking_adj);
    let blocking_set: BTreeSet<Vec<String>> = blocking_raw.iter().cloned().collect();
    let all_raw = collect_cycles(&nodes, &all_adj);

    let blocking_cycles = blocking_raw
        .into_iter()
        .map(|cycle| DependencyCycle {
            nodes: cycle,
            involves_dev: false,
        })
        .collect();
    let dev_cycles = all_raw
        .into_iter()
        .filter(|cycle| !blocking_set.contains(cycle) && cycle_has_dev_edge(cycle, edges))
        .map(|cycle| DependencyCycle {
            nodes: cycle,
            involves_dev: true,
        })
        .collect();

    (blocking_cycles, dev_cycles)
}

fn build_adjacency<'a>(
    edges: &'a [InternalDependency],
    packages: &BTreeMap<&str, &WorkspacePackage>,
    include_dev: bool,
) -> BTreeMap<&'a str, BTreeSet<&'a str>> {
    let mut adj: BTreeMap<&'a str, BTreeSet<&'a str>> = BTreeMap::new();
    for edge in edges {
        if !include_dev && edge.kind == DependencyKind::Dev {
            continue;
        }
        if !packages.contains_key(edge.from.as_str()) || !packages.contains_key(edge.to.as_str()) {
            continue;
        }
        adj.entry(edge.from.as_str()).or_default().insert(edge.to.as_str());
    }
    adj
}

fn collect_cycles(nodes: &[&str], adj: &BTreeMap<&str, BTreeSet<&str>>) -> Vec<Vec<String>> {
    let mut found = BTreeSet::new();
    let mut path = Vec::new();

    for &start in nodes {
        dfs_cycles(start, start, adj, &mut path, &mut found);
    }

    found.into_iter().collect()
}

fn dfs_cycles<'a>(
    start: &'a str,
    current: &'a str,
    adj: &BTreeMap<&'a str, BTreeSet<&'a str>>,
    path: &mut Vec<&'a str>,
    found: &mut BTreeSet<Vec<String>>,
) {
    path.push(current);
    let Some(neighbors) = adj.get(current) else {
        path.pop();
        return;
    };
    for &next in neighbors {
        if next < start {
            continue;
        }
        if next == start {
            let cycle = path.iter().map(|node| (*node).to_string()).collect();
            found.insert(cycle);
            continue;
        }
        if !path.contains(&next) {
            dfs_cycles(start, next, adj, path, found);
        }
    }
    path.pop();
}

fn cycle_has_dev_edge(cycle: &[String], edges: &[InternalDependency]) -> bool {
    let len = cycle.len();
    for idx in 0..len {
        let from = &cycle[idx];
        let to = &cycle[(idx + 1) % len];
        let has_dev = edges
            .iter()
            .any(|edge| edge.from == *from && edge.to == *to && edge.kind == DependencyKind::Dev);
        let has_non_dev = edges
            .iter()
            .any(|edge| edge.from == *from && edge.to == *to && edge.kind != DependencyKind::Dev);
        if has_dev && !has_non_dev {
            return true;
        }
    }
    false
}

fn check_lockfiles(
    packages: &[WorkspacePackage],
    lockfiles: &[(String, Vec<LockfileEntry>)],
    lockfile_owners: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<LockfileMismatch> {
    let mut mismatches = Vec::new();
    for (lockfile, entries) in lockfiles {
        let owners = lockfile_owners.get(lockfile);
        for pkg in packages {
            if let Some(owner_set) = owners
                && !owner_set.is_empty()
                && !owner_set.contains(&pkg.id)
            {
                continue;
            }
            let local_versions: Vec<&str> = entries
                .iter()
                .filter(|entry| entry.local && entry.package == pkg.id)
                .map(|entry| entry.version.as_str())
                .collect();
            let expected = pkg.version.to_string();
            if local_versions.is_empty() {
                mismatches.push(LockfileMismatch {
                    lockfile: lockfile.clone(),
                    package: pkg.id.clone(),
                    manifest_path: pkg.manifest_path.clone(),
                    expected,
                    actual: None,
                });
                continue;
            }
            if local_versions.iter().all(|v| versions_match(v, &pkg.version)) {
                continue;
            }
            let actual = local_versions
                .iter()
                .copied()
                .find(|v| !versions_match(v, &pkg.version))
                .map(str::to_string);
            mismatches.push(LockfileMismatch {
                lockfile: lockfile.clone(),
                package: pkg.id.clone(),
                manifest_path: pkg.manifest_path.clone(),
                expected,
                actual,
            });
        }
    }
    mismatches
}

fn versions_match(actual: &str, expected: &Version) -> bool {
    Version::parse(actual).is_ok_and(|parsed| parsed == *expected)
}

fn format_cycle_path(nodes: &[String]) -> String {
    let Some(first) = nodes.first() else {
        return String::new();
    };
    let mut chain = nodes.join(" -> ");
    chain.push_str(" -> ");
    chain.push_str(first);
    chain
}

fn format_constraint_blocker(mismatch: &ConstraintMismatch) -> String {
    let kind = mismatch.kind.as_str();
    if mismatch.invalid_requirement {
        return format!(
            "internal {kind} dependency '{}' -> '{}' has invalid version requirement '{}' (target is {})",
            mismatch.from, mismatch.to, mismatch.requirement, mismatch.target_version
        );
    }
    format!(
        "internal {kind} dependency '{}' -> '{}' requires '{}' but target is {}",
        mismatch.from, mismatch.to, mismatch.requirement, mismatch.target_version
    )
}

fn format_lockfile_blocker(mismatch: &LockfileMismatch) -> String {
    match &mismatch.actual {
        Some(actual) => format!(
            "lockfile '{}' disagrees for '{}': expected {}, found {}",
            mismatch.lockfile, mismatch.package, mismatch.expected, actual
        ),
        None => format!(
            "lockfile '{}' is missing local entry for '{}' (expected {})",
            mismatch.lockfile, mismatch.package, mismatch.expected
        ),
    }
}
