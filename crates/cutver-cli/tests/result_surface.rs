//! The result surface a consumer outside this crate may rely on (#438 S12).
//!
//! T3 published the *plan* (`tests/plan_surface.rs`); this covers the three commands that report a
//! *result* instead: `bump` (`Summary`), `publish` (`PublishSummary`) and `doctor` (`NotesDrift`).
//! An integration test is the only honest proof again: it links `cutver` as an outside crate, so a
//! type left `pub(crate)` — or a field whose own type cannot serialize — is a compile error here
//! instead of a passing assertion inside the crate, where every item is reachable anyway.
//!
//! What is pinned is the shape a *library* consumer reads, not the bytes `--json` prints: each result
//! keeps its own renderer (`SummaryJson`, `PublishJson`, `NotesDriftJson`), so the derives are
//! additive and the machine surfaces stay byte-identical. A field renamed, reordered or dropped here
//! changes what a consumer sees while `--json` stays green, which is why the key lists are exact and
//! their order is asserted: serde emits a struct in declaration order, so the derive's order *is* the
//! document's order.
//!
//! Nothing here asserts a value the release machinery decides; each test builds its own value, except
//! the last, which reads one from a `--dry-run` publish because a planned command's result has no
//! public constructor.

mod common;

use std::path::PathBuf;

use common::ci::{TOML, repo};
use common::load_config;
use cutver::bump::{NotesDrift, PublishRequest, PublishSummary, Summary, Touched, UnreferencedBreaking, run_publish};
use cutver::contract::Versioned;
use cutver::conventional::BumpRationale;
use cutver::preflight::Step;
use cutver::semver_bump::Bump;
use semver::Version;
use serde_json::{Value, json};

/// The keys `Summary` reports, in the order its declaration gives them.
///
/// Every `bump` result carries them: what the run read, what it computed, what it wrote, what it
/// tagged, what it published and why it chose the level it chose.
const SUMMARY_KEYS: [&str; 22] = [
    "source",
    "current",
    "next",
    "dry_run",
    "preflight",
    "touched",
    "changelog",
    "commit_message",
    "commit",
    "tag",
    "tag_skipped",
    "floating_tag",
    "pre_bump",
    "post_bump",
    "warnings",
    "publish_push",
    "publish_push_command",
    "publish_commands",
    "deferred",
    "rationale",
    "root_dir",
    "notes",
];

/// The keys `PublishSummary` reports, in declaration order.
const PUBLISH_KEYS: [&str; 13] = [
    "tag",
    "commit",
    "push_refs",
    "floating_tag",
    "publish_push_command",
    "publish_commands",
    "publish_command_results",
    "resume_from",
    "commands_ran",
    "post_release_left_alone",
    "post_release_dispatched",
    "tag_skipped",
    "dry_run",
];

/// Asserts every key of `keys` appears in `document` after the one before it, in one pass, and that
/// none of them is missing.
fn assert_keys_in_order(document: &str, keys: &[&str], surface: &str) {
    let mut cursor = 0;
    for key in keys {
        let needle = format!("\"{key}\":");
        match document[cursor..].find(&needle) {
            Some(index) => cursor += index,
            None => panic!("{surface} must carry `{key}` after every key before it, got: {document}"),
        }
    }
}

/// The object `text` holds, or a failure naming the surface that was supposed to be one.
fn object(text: &str, surface: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|err| panic!("{surface} must be one JSON object: {err}"))
}

/// A `bump` result that exercises every field a consumer reads, built by hand: no release is cut, and
/// the shape is the subject rather than what any particular run happened to produce.
fn release_summary() -> Summary {
    Summary {
        source: "package.json".to_string(),
        current: Version::new(1, 2, 3),
        next: Version::new(1, 3, 0),
        dry_run: false,
        preflight: vec![Step {
            name: "tests".to_string(),
            command: "cargo test".to_string(),
            timeout: Some(600),
            skipped: false,
        }],
        touched: vec![Touched {
            path: "package.json".to_string(),
            old: "1.2.3".to_string(),
            new: "1.3.0".to_string(),
        }],
        changelog: Some("CHANGELOG.md".to_string()),
        commit_message: "chore(release): 1.3.0".to_string(),
        commit: "0d5c1f4".to_string(),
        tag: "v1.3.0".to_string(),
        tag_skipped: false,
        floating_tag: Some("v1".to_string()),
        pre_bump: Some("cargo fmt".to_string()),
        post_bump: None,
        warnings: vec!["a deprecation warning".to_string()],
        publish_push: true,
        publish_push_command: Some("git push origin main".to_string()),
        publish_commands: vec!["cargo publish".to_string()],
        deferred: false,
        rationale: Some(BumpRationale {
            level: Bump::Minor,
            breaking_count: 0,
            feat_count: 2,
            fix_count: 1,
            other_count: 0,
            breaking_sample: None,
        }),
        // A UTF-8 path, so the serialized value is the same string on every host.
        root_dir: Some(PathBuf::from("/repo")),
        notes: Some("## 1.3.0\n\n- Added notes field.".to_string()),
    }
}

/// S12: a `bump` result serializes as data, with every field the run reports, named as declared, and
/// the version envelope still opening the document.
#[test]
fn a_bump_result_serializes_with_every_field_a_consumer_reads() {
    let summary = release_summary();
    let document = serde_json::to_string(&summary).expect("a bump result serializes as one object");

    assert_keys_in_order(&document, &SUMMARY_KEYS, "`Summary`");
    let parsed = object(&document, "`Summary`");

    assert_eq!(parsed["source"], "package.json");
    // A `semver::Version` is a string, which is why the crate enables `semver/serde`.
    assert_eq!(parsed["current"], "1.2.3");
    assert_eq!(parsed["next"], "1.3.0");
    assert_eq!(parsed["dry_run"], false);
    assert_eq!(
        parsed["preflight"],
        json!([{"name": "tests", "command": "cargo test", "timeout": 600, "skipped": false}]),
        "a preflight step is readable as data, not as its `Display` line: {document}"
    );
    assert_eq!(
        parsed["touched"],
        json!([{"path": "package.json", "old": "1.2.3", "new": "1.3.0"}])
    );
    assert_eq!(parsed["changelog"], "CHANGELOG.md");
    assert_eq!(parsed["commit"], "0d5c1f4");
    assert_eq!(parsed["tag"], "v1.3.0");
    assert_eq!(parsed["tag_skipped"], false);
    assert_eq!(parsed["floating_tag"], "v1");
    assert_eq!(parsed["pre_bump"], "cargo fmt");
    assert_eq!(
        parsed["post_bump"],
        Value::Null,
        "an absent hook is `null`, never omitted"
    );
    assert_eq!(parsed["warnings"], json!(["a deprecation warning"]));
    assert_eq!(parsed["publish_push"], true);
    assert_eq!(parsed["deferred"], false);
    assert_eq!(parsed["root_dir"], "/repo");
    assert_eq!(parsed["notes"], "## 1.3.0\n\n- Added notes field.");
    // The deduced level travels with the counts it was deduced from, so a consumer can explain the
    // number it reads instead of trusting it.
    assert_eq!(parsed["rationale"]["level"], "minor");
    assert_eq!(parsed["rationale"]["feat_count"], 2);
    assert_eq!(parsed["rationale"]["fix_count"], 1);
    assert_eq!(parsed["rationale"]["breaking_count"], 0);
    assert_eq!(parsed["rationale"]["breaking_sample"], Value::Null);

    // The engine's own reading of the same value still answers what it always did.
    assert!(summary.released(), "a real run that cut a release reports one");

    // And the documented envelope still opens the document, with `schemaVersion` first.
    let versioned = serde_json::to_string(&Versioned::new(&summary)).expect("the result wraps in the envelope");
    assert!(
        versioned.starts_with(r#"{"schemaVersion":1,"source":"package.json","#),
        "the versioned object keeps `schemaVersion` first and the result's own order after it: {versioned}"
    );
}

/// S12: the types `Summary` holds are serializable in their own right, which is what makes the derive
/// on the result possible — and their wire form is pinned here so a later change cannot move it.
#[test]
fn the_preflight_step_and_the_bump_rationale_serialize_on_their_own() {
    let step = Step {
        name: "tests".to_string(),
        command: "cargo test".to_string(),
        timeout: None,
        skipped: true,
    };
    assert_eq!(
        serde_json::to_string(&step).expect("a preflight step serializes"),
        r#"{"name":"tests","command":"cargo test","timeout":null,"skipped":true}"#
    );

    let rationale = BumpRationale {
        level: Bump::Major,
        breaking_count: 1,
        feat_count: 3,
        fix_count: 2,
        other_count: 4,
        breaking_sample: Some("feat!: rewrite the parser".to_string()),
    };
    assert_eq!(
        serde_json::to_string(&rationale).expect("a bump rationale serializes"),
        r#"{"level":"major","breaking_count":1,"feat_count":3,"fix_count":2,"other_count":4,"breaking_sample":"feat!: rewrite the parser"}"#
    );
    // `Bump` is the field type that had to become serializable first; its three levels are the only
    // values a consumer of a rationale can read.
    assert_eq!(serde_json::to_string(&Bump::Patch).unwrap(), r#""patch""#);
    assert_eq!(serde_json::to_string(&Bump::Minor).unwrap(), r#""minor""#);
    assert_eq!(serde_json::to_string(&Bump::Major).unwrap(), r#""major""#);
}

/// S12: a `doctor` result serializes under the same names `doctor --json` publishes, so a consumer
/// reads the diagnosis as data instead of projecting it itself.
#[test]
fn a_notes_drift_serializes_as_the_doctor_surface_names_it() {
    let drift = NotesDrift {
        missing_files: vec!["v1.2.0".to_string()],
        unreferenced_breaking: vec![UnreferencedBreaking {
            tag: "v1.3.0".to_string(),
            short_hash: "abc1234".to_string(),
        }],
    };
    let document = serde_json::to_string(&drift).expect("notes drift serializes as one object");
    assert_eq!(
        document, r#"{"missing_files":["v1.2.0"],"unreferenced_breaking":[{"tag":"v1.3.0","short_hash":"abc1234"}]}"#,
        "the names are the ones `NotesDriftJson` publishes: `missing_files`, `unreferenced_breaking`, \
         `tag`, `short_hash`"
    );

    // `is_empty` is the reading `doctor` branches on, and it still answers for the same value.
    assert!(!drift.is_empty());
    assert!(NotesDrift::default().is_empty(), "no drift is the empty default");
    assert_eq!(
        serde_json::to_string(&NotesDrift::default()).unwrap(),
        r#"{"missing_files":[],"unreferenced_breaking":[]}"#
    );
}

/// S12: a `publish` result serializes as data, field by field, in declaration order.
#[test]
fn a_publish_result_serializes_with_every_field_a_consumer_reads() {
    let summary = PublishSummary {
        tag: "v1.2.3".to_string(),
        commit: "0d5c1f4".to_string(),
        push_refs: vec!["refs/tags/v1.3.0".to_string()],
        floating_tag: Some("v1".to_string()),
        publish_push_command: Some("git push origin refs/tags/v1.3.0".to_string()),
        publish_commands: vec!["cargo publish".to_string()],
        publish_command_results: Vec::new(),
        resume_from: None,
        commands_ran: 0,
        post_release_left_alone: vec!["deploy".to_string()],
        post_release_dispatched: vec!["notify".to_string()],
        tag_skipped: false,
        dry_run: true,
        publish_receipts: Vec::new(),
    };
    let document = serde_json::to_string(&summary).expect("a publish result serializes as one object");

    assert_keys_in_order(&document, &PUBLISH_KEYS, "`PublishSummary`");
    let parsed = object(&document, "`PublishSummary`");
    assert_eq!(parsed["tag"], "v1.2.3");
    assert_eq!(parsed["commit"], "0d5c1f4");
    assert_eq!(parsed["push_refs"], json!(["refs/tags/v1.3.0"]));
    assert_eq!(parsed["floating_tag"], "v1");
    assert_eq!(parsed["publish_commands"], json!(["cargo publish"]));
    assert_eq!(parsed["publish_command_results"], json!([]));
    assert_eq!(parsed["post_release_left_alone"], json!(["deploy"]));
    assert_eq!(parsed["post_release_dispatched"], json!(["notify"]));
    assert_eq!(parsed["tag_skipped"], false);
    assert_eq!(parsed["dry_run"], true);

    let versioned = serde_json::to_string(&Versioned::new(&summary)).expect("the result wraps in the envelope");
    assert!(
        versioned.starts_with(r#"{"schemaVersion":1,"tag":"v1.2.3","#),
        "the versioned object keeps `schemaVersion` first and the result's own order after it: {versioned}"
    );
}

/// S12, the one element no public constructor builds: a planned `[publish] commands` entry, read from
/// the `--dry-run` the engine itself returns.
///
/// The run creates neither a tag nor a command output (`published.txt`), so what it returns is the plan
/// it reported, and the entry carries the three fields a consumer parses: the 1-based position, the
/// interpolated command line and the exit code a dry run has none of.
#[test]
fn a_planned_publish_command_serializes_through_the_result_a_dry_run_returns() {
    let mut config = TOML.to_string();
    config.push_str("\n[publish]\npush = false\ncommands = [\"echo published {version}\"]\n");
    let guard = repo("result-surface-publish", &config);
    let loaded = load_config(guard.fixture());

    let request = PublishRequest {
        tag: "v1.2.3".to_string(),
        commit: None,
        notes_file: None,
        require_gate: Vec::new(),
        dry_run: true,
        resume: false,
        release_date: common::RELEASE_DATE.to_string(),
        package: None,
    };
    let summary = run_publish(&loaded, &request).expect("a dry-run publish over a clean fixture");

    assert_eq!(summary.tag, "v1.2.3");
    assert!(summary.dry_run, "the rehearsal reports itself as one");
    assert_eq!(
        summary.publish_commands,
        vec!["echo published 1.2.3".to_string()],
        "the declared command, interpolated against the version at HEAD"
    );

    let document = serde_json::to_string(&summary).expect("a publish result serializes as one object");
    assert_keys_in_order(&document, &PUBLISH_KEYS, "`PublishSummary` from a dry run");
    assert_keys_in_order(
        &document,
        &["position", "command", "exit_code"],
        "a planned `PublishCommand`",
    );
    assert_eq!(
        object(&document, "`PublishSummary` from a dry run")["publish_command_results"],
        json!([{
            "position": 1,
            "command": "echo published 1.2.3",
            "exit_code": Value::Null,
        }]),
        "a planned command reports its position and line, and no exit code: {document}"
    );
    assert!(
        !guard.fixture().dir.join("published.txt").exists(),
        "a dry run runs nothing"
    );
}
