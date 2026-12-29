use semver::Version;

use super::checks::evaluate;
use super::model::{DependencyKind, InternalDependency, LockfileEntry, WorkspaceGraph, WorkspacePackage};
use crate::config::VersioningMode;

fn pkg(id: &str, version: &str, versioning: VersioningMode) -> WorkspacePackage {
    WorkspacePackage {
        id: id.to_string(),
        manifest_path: format!("packages/{id}/manifest"),
        version: Version::parse(version).unwrap(),
        versioning,
    }
}

fn edge(from: &str, to: &str, req: Option<&str>, kind: DependencyKind, optional: bool) -> InternalDependency {
    InternalDependency {
        from: from.to_string(),
        from_manifest: format!("packages/{from}/manifest"),
        to: to.to_string(),
        declared_to: None,
        requirement: req.map(str::to_string),
        kind,
        optional,
    }
}

fn lock(package: &str, version: &str, local: bool) -> LockfileEntry {
    LockfileEntry {
        package: package.to_string(),
        version: version.to_string(),
        local,
    }
}

#[test]
fn valid_graph_reports_reverse_dependents_and_topological_order() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("app", "2.0.0", VersioningMode::Lockstep),
            pkg("core", "0.9.0", VersioningMode::Independent),
            pkg("pdk", "0.3.0", VersioningMode::Independent),
        ],
        vec![
            edge("app", "core", Some("^0.9.0"), DependencyKind::Normal, false),
            edge("core", "pdk", Some("^0.3.0"), DependencyKind::Normal, false),
        ],
    );

    assert_eq!(graph.reverse_dependents_of("core").len(), 1);
    assert_eq!(graph.reverse_dependents_of("core")[0].from, "app");
    assert_eq!(graph.topological_order(), Some(vec!["pdk", "core", "app"]));

    let diag = evaluate(
        graph,
        &[(
            "workspace.lock".to_string(),
            vec![
                lock("app", "2.0.0", true),
                lock("core", "0.9.0", true),
                lock("pdk", "0.3.0", true),
                lock("serde", "1.0.219", false),
            ],
        )],
    );
    assert!(!diag.has_blocking_drift());
    assert!(diag.warnings().is_empty());
}

#[test]
fn constraint_mismatch_blocks_unless_optional_dev() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("app", "2.0.0", VersioningMode::Lockstep),
            pkg("core", "0.9.0", VersioningMode::Independent),
            pkg("helper", "1.4.0", VersioningMode::Independent),
        ],
        vec![
            edge("app", "core", Some("^0.8.0"), DependencyKind::Normal, false),
            edge("app", "helper", Some("^0.9.0"), DependencyKind::Dev, true),
        ],
    );

    let diag = evaluate(graph, &[]);
    assert!(diag.has_blocking_drift());
    assert_eq!(diag.constraint_mismatches.len(), 1);
    assert_eq!(diag.constraint_mismatches[0].to, "core");
    assert_eq!(diag.constraint_warnings.len(), 1);
    assert_eq!(diag.constraint_warnings[0].to, "helper");
}

#[test]
fn invalid_semver_requirement_reports_blocking_mismatch() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("app", "1.0.0", VersioningMode::Lockstep),
            pkg("core", "1.0.0", VersioningMode::Lockstep),
        ],
        vec![edge("app", "core", Some("not-a-req"), DependencyKind::Normal, false)],
    );

    let diag = evaluate(graph, &[]);
    assert!(diag.has_blocking_drift());
    assert!(diag.constraint_mismatches[0].invalid_requirement);
    assert!(diag.blocker_lines()[0].contains("invalid version requirement"));
}

#[test]
fn normal_and_build_cycles_fail_while_dev_cycles_warn() {
    let blocking = WorkspaceGraph::new(
        vec![
            pkg("a", "1.0.0", VersioningMode::Lockstep),
            pkg("b", "1.0.0", VersioningMode::Lockstep),
        ],
        vec![
            edge("a", "b", None, DependencyKind::Normal, false),
            edge("b", "a", None, DependencyKind::Build, false),
        ],
    );
    assert_eq!(blocking.topological_order(), None);
    let diag = evaluate(blocking, &[]);
    assert!(diag.has_blocking_drift());
    assert_eq!(diag.blocking_cycles.len(), 1);
    assert_eq!(diag.blocking_cycles[0].nodes, vec!["a", "b"]);
    assert!(diag.dev_cycles.is_empty());

    let dev_only = WorkspaceGraph::new(
        vec![
            pkg("a", "1.0.0", VersioningMode::Lockstep),
            pkg("b", "1.0.0", VersioningMode::Lockstep),
        ],
        vec![
            edge("a", "b", None, DependencyKind::Normal, false),
            edge("b", "a", None, DependencyKind::Dev, false),
        ],
    );
    assert_eq!(dev_only.topological_order(), Some(vec!["b", "a"]));
    let dev_diag = evaluate(dev_only, &[]);
    assert!(!dev_diag.has_blocking_drift());
    assert!(dev_diag.blocking_cycles.is_empty());
    assert_eq!(dev_diag.dev_cycles.len(), 1);
    assert_eq!(dev_diag.warnings(), vec!["dev dependency cycle detected: a -> b -> a"]);
}

#[test]
fn lockfile_check_ignores_external_entries_and_flags_missing_or_mismatched_local_entries() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("alpha", "1.2.0", VersioningMode::Lockstep),
            pkg("beta", "0.4.0", VersioningMode::Independent),
        ],
        vec![],
    );

    let diag = evaluate(
        graph,
        &[(
            "workspace.lock".to_string(),
            vec![
                lock("alpha", "1.1.0", true),
                lock("beta", "0.4.0", false),
                lock("external", "9.9.9", false),
            ],
        )],
    );
    assert!(diag.has_blocking_drift());
    assert_eq!(diag.lockfile_mismatches.len(), 2);
    assert_eq!(diag.lockfile_mismatches[0].package, "alpha");
    assert_eq!(diag.lockfile_mismatches[0].actual.as_deref(), Some("1.1.0"));
    assert_eq!(diag.lockfile_mismatches[1].package, "beta");
    assert_eq!(diag.lockfile_mismatches[1].actual, None);
}
