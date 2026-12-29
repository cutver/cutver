use std::collections::BTreeMap;

use semver::Version;

use super::cascade::{CascadeError, plan_cascade};
use super::model::{DependencyKind, InternalDependency, WorkspaceGraph, WorkspacePackage};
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

#[test]
fn preserves_simple_operators_for_full_semver_requirements() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("core", "1.0.0", VersioningMode::Lockstep),
            pkg("a", "1.0.0", VersioningMode::Independent),
            pkg("b", "1.0.0", VersioningMode::Independent),
            pkg("c", "1.0.0", VersioningMode::Independent),
            pkg("d", "1.0.0", VersioningMode::Independent),
            pkg("e", "1.0.0", VersioningMode::Independent),
        ],
        vec![
            edge("a", "core", Some("1.0.0"), DependencyKind::Normal, false),
            edge("b", "core", Some("^1.0.0"), DependencyKind::Normal, false),
            edge("c", "core", Some("~0.9.0"), DependencyKind::Build, false),
            edge("d", "core", Some("=1.0.0"), DependencyKind::Dev, false),
            edge("e", "core", None, DependencyKind::Normal, false),
        ],
    );
    let bumped = BTreeMap::from([("core".to_string(), Version::parse("1.2.0").unwrap())]);
    let updates = plan_cascade(&graph, &bumped).unwrap();
    let pairs: Vec<(&str, &str)> = updates
        .iter()
        .map(|u| (u.from_package.as_str(), u.next_requirement.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![("a", "1.2.0"), ("b", "^1.2.0"), ("c", "~1.2.0"), ("d", "=1.2.0")]
    );
}

#[test]
fn partial_pins_keep_precision_and_skip_when_already_satisfied() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("core", "0.9.0", VersioningMode::Lockstep),
            pkg("stay", "1.0.0", VersioningMode::Independent),
            pkg("move_pin", "1.0.0", VersioningMode::Independent),
            pkg("major_pin", "1.0.0", VersioningMode::Independent),
        ],
        vec![
            edge("stay", "core", Some("^1.0"), DependencyKind::Normal, false),
            edge("move_pin", "core", Some("^0.9"), DependencyKind::Normal, false),
            edge("major_pin", "core", Some("^0"), DependencyKind::Normal, false),
        ],
    );

    let to_0_10 = BTreeMap::from([("core".to_string(), Version::parse("0.10.0").unwrap())]);
    let updates = plan_cascade(&graph, &to_0_10).unwrap();
    assert_eq!(updates.len(), 2);
    assert!(
        updates
            .iter()
            .any(|u| u.from_package == "move_pin" && u.next_requirement == "^0.10")
    );
    assert!(!updates.iter().any(|u| u.from_package == "major_pin"));

    let to_1_2 = BTreeMap::from([("core".to_string(), Version::parse("1.2.0").unwrap())]);
    let updates_1_2 = plan_cascade(&graph, &to_1_2).unwrap();
    assert!(!updates_1_2.iter().any(|u| u.from_package == "stay"));
    assert!(
        updates_1_2
            .iter()
            .any(|u| u.from_package == "major_pin" && u.next_requirement == "^1")
    );
}

#[test]
fn compound_requirements_pass_when_satisfied_and_fail_closed_otherwise() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("core", "1.0.0", VersioningMode::Lockstep),
            pkg("app", "2.0.0", VersioningMode::Independent),
        ],
        vec![edge(
            "app",
            "core",
            Some(">=1.0.0, <2.0.0"),
            DependencyKind::Normal,
            false,
        )],
    );

    let minor = BTreeMap::from([("core".to_string(), Version::parse("1.5.0").unwrap())]);
    assert!(plan_cascade(&graph, &minor).unwrap().is_empty());

    let major = BTreeMap::from([("core".to_string(), Version::parse("2.0.0").unwrap())]);
    let err = plan_cascade(&graph, &major).unwrap_err();
    assert!(matches!(err, CascadeError::UnsatisfiedCompoundRequirement { .. }));
    assert!(err.to_string().contains(">=1.0.0, <2.0.0"));
}

#[test]
fn dev_only_cycle_cascades_cleanly_without_looping() {
    let graph = WorkspaceGraph::new(
        vec![
            pkg("a", "1.0.0", VersioningMode::Lockstep),
            pkg("b", "1.0.0", VersioningMode::Lockstep),
        ],
        vec![
            edge("a", "b", Some("1.0.0"), DependencyKind::Normal, false),
            edge("b", "a", Some("1.0.0"), DependencyKind::Dev, false),
        ],
    );
    let bumped = BTreeMap::from([
        ("a".to_string(), Version::parse("1.1.0").unwrap()),
        ("b".to_string(), Version::parse("1.1.0").unwrap()),
    ]);
    let updates = plan_cascade(&graph, &bumped).unwrap();
    assert_eq!(updates.len(), 2);
}
