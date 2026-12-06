//! The plan surface a consumer outside this crate may rely on (#438 S6).
//!
//! An integration test is the only honest proof here: it links `cutver` as an outside crate, so a type
//! left `pub(crate)` is a compile error instead of a passing assertion. A `#[cfg(test)]` module inside
//! the crate compiles against those items anyway and would prove the opposite of what S6 claims.
//!
//! Two claims: the `bump::plan` types are reachable and readable, and a plan serializes into the same
//! versioned object `cutver plan --json` prints — so a sibling binary reads a release plan as data
//! instead of parsing the tree or the JSON on stdout.

mod common;

use common::{FixtureGuard, RELEASE_DATE, load_config, write_fixture};
use cutver::bump::plan::{
    PackagePlan, PlanArtifact, PlanChangelog, PlanGate, PlanManifest, PlanPhase, ReleasePlan, read_only,
};
use cutver::bump::{BumpLevel, Change, ChangelogDrift, Drift, Touched};
use cutver::contract::Versioned;
use semver::Version;

/// The plan a fixture at `1.2.3` with no tag yet reports for a `patch`, through the public entry point.
///
/// `patch` on purpose: a `minor` release owes a compatibility declaration (#307) and the fixture would
/// have to make one, which is a different subject.
fn fixture_plan(name: &str) -> ReleasePlan {
    let guard = FixtureGuard::new(name);
    write_fixture(&guard, "");
    let config = load_config(guard.fixture());
    read_only(&config, BumpLevel::Patch, &[], false, None, RELEASE_DATE).expect("a read-only plan over a clean fixture")
}

#[test]
fn an_out_of_tree_consumer_reads_the_plan_as_data() {
    let plan = fixture_plan("plan-surface");

    // The document's own fields are readable, not merely printable.
    assert!(plan.read_only);
    assert_eq!(plan.level, "patch");
    assert_eq!(plan.current_version, Version::new(1, 2, 3));
    assert_eq!(plan.next_version, Version::new(1, 2, 4));
    assert_eq!(plan.tag, "v1.2.4");
    assert!(
        plan.floating_tag.is_none(),
        "a `1.x` release has no floating major tag to move"
    );
    assert!(
        !plan.commit.is_empty(),
        "the plan names the commit it would cut the release from"
    );
    assert!(
        plan.notes.contains("1.2.4"),
        "the plan carries the rendered entry: {}",
        plan.notes
    );
    assert!(
        plan.notes.starts_with(&format!("## [v1.2.4] - {RELEASE_DATE}\n")),
        "the entry a plan previews is headed by the date the invocation supplied, \
         exactly as the bump that writes it: {}",
        plan.notes
    );
    assert!(!plan.manifests.is_empty(), "the declared manifests are reported");
    assert!(
        plan.manifests
            .iter()
            .all(|manifest| manifest.from == "1.2.3" && manifest.to == "1.2.4"),
        "{:?}",
        plan.manifests
    );
    assert_eq!(
        plan.changelog.as_ref().map(|changelog| changelog.path.as_str()),
        Some("CHANGELOG.md")
    );
    assert_eq!(
        plan.phases.iter().map(|phase| phase.name.as_str()).collect::<Vec<_>>(),
        vec!["validate", "mutate", "publish"]
    );
    assert!(plan.artifacts.is_empty(), "the fixture declares no `[[artifact]]`");
    assert!(plan.gates.is_empty(), "the fixture requires no gate");

    // The same value, wrapped in the contract envelope: `schemaVersion` first, then the plan.
    let json = serde_json::to_string(&Versioned::new(&plan)).expect("the plan serializes as one object");
    assert!(
        json.starts_with(r#"{"schemaVersion":1,"#),
        "the versioned object opens schemaVersion first: {json}"
    );
    let document: serde_json::Value = serde_json::from_str(&json).expect("the plan is one JSON object");
    assert_eq!(document["schemaVersion"], 1);
    assert_eq!(document["read_only"], true);
    assert_eq!(document["current_version"], "1.2.3");
    assert_eq!(document["next_version"], "1.2.4");
    assert_eq!(document["tag"], "v1.2.4");
}

/// #449 S1: `packages` is reserved, and reserved means **absent** for a repository with one manifest.
///
/// The proof is the document's bytes, not the field: a present-but-empty array would add a key to
/// every plan the tool writes today, and that is the break the reservation exists to avoid.
#[test]
fn a_single_manifest_plan_reports_no_packages() {
    let plan = fixture_plan("plan-surface-packages");

    assert!(
        plan.packages.is_none(),
        "a single-manifest repository has no per-package breakdown: {:?}",
        plan.packages
    );
    let document: serde_json::Value =
        serde_json::to_value(Versioned::new(&plan)).expect("the plan serializes as one object");
    assert!(
        document.get("packages").is_none(),
        "the key is absent, not present and empty: {document}"
    );
}

/// #449 S1: the reserved shape a multi-package release will carry, one entry per package.
#[test]
fn the_reserved_package_entry_serializes_as_data() {
    let package = PackagePlan {
        name: "cutver-core".to_string(),
        manifest: "crates/cutver-core/Cargo.toml".to_string(),
        from: "0.1.0".to_string(),
        to: "0.2.0".to_string(),
        tag: "cutver-core-v0.2.0".to_string(),
    };

    assert_eq!(
        serde_json::to_string(&package).unwrap(),
        r#"{"name":"cutver-core","manifest":"crates/cutver-core/Cargo.toml","from":"0.1.0","to":"0.2.0","tag":"cutver-core-v0.2.0"}"#
    );
}

#[test]
fn the_plan_entry_types_are_constructible_and_serialize() {
    let manifest = PlanManifest {
        path: "Cargo.toml".to_string(),
        from: "1.2.3".to_string(),
        to: "1.2.4".to_string(),
    };
    let changelog = PlanChangelog {
        path: "CHANGELOG.md".to_string(),
        prepends: "1.2.4".to_string(),
    };
    let phase = PlanPhase {
        name: "mutate".to_string(),
        mutates: true,
        steps: vec!["manifest Cargo.toml: 1.2.3 -> 1.2.4".to_string()],
    };
    // `description` is optional and omitted when absent; `matched` is a count, never a verdict.
    let artifact = PlanArtifact {
        glob: "dist/*.tar.gz".to_string(),
        at_least: 1,
        description: None,
        matched: 0,
    };
    let gate = PlanGate {
        name: "ci".to_string(),
        conclusion: Some("success"),
        commit: Some("0d5c1f4".to_string()),
        verified_at: Some("2026-12-03T00:00:00Z".to_string()),
        run: None,
    };

    assert_eq!(
        serde_json::to_string(&manifest).unwrap(),
        r#"{"path":"Cargo.toml","from":"1.2.3","to":"1.2.4"}"#
    );
    assert_eq!(
        serde_json::to_string(&changelog).unwrap(),
        r#"{"path":"CHANGELOG.md","prepends":"1.2.4"}"#
    );
    assert_eq!(
        serde_json::to_string(&phase).unwrap(),
        r#"{"name":"mutate","mutates":true,"steps":["manifest Cargo.toml: 1.2.3 -> 1.2.4"]}"#
    );
    assert_eq!(
        serde_json::to_string(&artifact).unwrap(),
        r#"{"glob":"dist/*.tar.gz","at_least":1,"matched":0}"#
    );
    assert_eq!(
        serde_json::to_string(&gate).unwrap(),
        r#"{"name":"ci","conclusion":"success","commit":"0d5c1f4","verified_at":"2026-12-03T00:00:00Z","run":null}"#
    );
}

#[test]
fn the_release_result_structs_serialize_as_data() {
    let touched = Touched {
        path: "package.json".to_string(),
        old: "1.2.3".to_string(),
        new: "1.2.4".to_string(),
    };
    let drift = Drift {
        path: "Cargo.toml".to_string(),
        expected: "1.2.3".to_string(),
        actual: "1.2.4".to_string(),
    };
    let changelog_drift = ChangelogDrift {
        missing_in_changelog: vec!["v1.2.3".to_string()],
        orphan_sections: Vec::new(),
    };
    // `old` is a `semver::Version`, which is why the crate enables `semver/serde`.
    let change = Change {
        path: "package.json".to_string(),
        old: Version::new(1, 2, 3),
        original: None,
        new: "1.2.4".to_string(),
        changed: true,
    };

    assert_eq!(
        serde_json::to_string(&touched).unwrap(),
        r#"{"path":"package.json","old":"1.2.3","new":"1.2.4"}"#
    );
    assert_eq!(
        serde_json::to_string(&drift).unwrap(),
        r#"{"path":"Cargo.toml","expected":"1.2.3","actual":"1.2.4"}"#
    );
    assert_eq!(
        serde_json::to_string(&changelog_drift).unwrap(),
        r#"{"missing_in_changelog":["v1.2.3"],"orphan_sections":[]}"#
    );
    assert_eq!(
        serde_json::to_string(&change).unwrap(),
        r#"{"path":"package.json","old":"1.2.3","original":null,"new":"1.2.4","changed":true}"#
    );
}
