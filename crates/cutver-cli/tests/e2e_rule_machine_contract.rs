//! The A0 failure-code rules promoted in slice 2 (T3): the four codes a machine surface can carry —
//! `doctor`, `changelog_check`, `plugin`, `report` — each with the smallest fixture that reaches it.
//!
//! `external` and `open` stay internal-only: `wants_machine` never routes them to an envelope, so their
//! rules live in `tests/e2e_external.rs` and `tests/e2e_open.rs`, which pin what those paths print.
//!
//! Every test asserts the whole observable effect: exit 1, the one-line envelope with
//! `schemaVersion` first and `error.code` exact, and that the refused run wrote nothing.

mod common;

use common::*;
use std::process::Output;

/// A `cutver.toml` whose single manifest file does not exist on disk.
const MISSING_MANIFEST_TOML: &str = r#"[version]
current_source = "a.json"

[[manifest]]
path = "a.json"
kind = "json"
field = "version"
"#;

/// The smallest workspace a dry run of `release bump` can plan against.
const SINGLE_MANIFEST_TOML: &str = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "v"
require_clean_tree = true
"#;

fn run(fixture: &Fixture, args: &[&str]) -> Output {
    cutver_command(&fixture.dir)
        .args(args)
        .output()
        .expect("failed to execute the cutver binary")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn entry_count(fixture: &Fixture) -> usize {
    std::fs::read_dir(&fixture.dir).expect("fixture readable").count()
}

/// One compact JSON line on stderr, `schemaVersion` first, `error.code` exact, `error.exitCode` 1.
fn assert_envelope(output: &Output, code: &str) {
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr_of(output));
    let stderr = stderr_of(output);
    assert_eq!(stderr.lines().count(), 1, "the failure is one line: {stderr:?}");
    let parsed: serde_json::Value = serde_json::from_str(stderr.trim())
        .unwrap_or_else(|err| panic!("stderr must be one JSON object, got {stderr:?}: {err}"));
    assert_eq!(parsed["schemaVersion"], 1, "{stderr}");
    assert_eq!(parsed["error"]["code"], code, "{stderr}");
    assert_eq!(parsed["error"]["exitCode"], 1, "{stderr}");
    let message = parsed["error"]["message"].as_str().expect("the message is a string");
    assert!(!message.is_empty(), "the envelope carries a diagnosis: {stderr}");
    let version_at = stderr.find("\"schemaVersion\"").expect("the schema version is present");
    let error_at = stderr.find("\"error\"").expect("the error is present");
    assert!(version_at < error_at, "the schema version is the first key: {stderr}");
}

#[test]
fn a_doctor_failure_names_its_code_and_writes_nothing() {
    let fixture = Fixture::new("rule-doctor");
    fixture.write("cutver.toml", MISSING_MANIFEST_TOML);
    let before = fixture.read("cutver.toml");

    let output = run(&fixture, &["doctor", "--json"]);

    assert_envelope(&output, "doctor");
    assert!(
        output.stdout.is_empty(),
        "a failed diagnosis prints nothing on stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(
        fixture.read("cutver.toml"),
        before,
        "the refused doctor leaves its config untouched"
    );
    assert_eq!(entry_count(&fixture), 1, "a refused doctor creates no file");
}

#[test]
fn a_changelog_check_failure_names_its_code_and_writes_nothing() {
    let fixture = Fixture::new("rule-changelog-check");
    fixture.write("cutver.toml", MISSING_MANIFEST_TOML);
    fixture.write("a.json", r#"{"version": "1.0.0"}"#);

    let output = run(&fixture, &["doctor", "--check-changelog", "--json"]);

    assert_envelope(&output, "changelog_check");
    assert!(
        output.stdout.is_empty(),
        "a failed check prints nothing on stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        !fixture.dir.join("CHANGELOG.md").exists(),
        "a refused check never creates a changelog"
    );
    assert_eq!(entry_count(&fixture), 2, "a refused check creates no file");
}

#[test]
fn a_plugin_failure_names_its_code_and_writes_nothing() {
    let fixture = Fixture::new("rule-plugin");

    let output = run(&fixture, &["plugin", "info", "Bad Name", "--json"]);

    assert_envelope(&output, "plugin");
    assert!(
        output.stdout.is_empty(),
        "a refused plugin operation prints nothing on stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(entry_count(&fixture), 0, "a refused plugin operation writes nothing");
}

#[test]
fn a_report_write_failure_names_its_code_and_leaves_the_release_alone() {
    let fixture = Fixture::new("rule-report");
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write("cutver.toml", SINGLE_MANIFEST_TOML);
    init_git_repo(&fixture);
    initial_commit(&fixture);
    let changelog_before = fixture.read("CHANGELOG.md");
    let report = fixture.dir.join("missing-dir").join("report.json");
    let report_arg = report.to_str().expect("a UTF-8 report path").to_string();

    let output = run(
        &fixture,
        &["release", "bump", "--dry-run", "--json", "--report", &report_arg],
    );

    assert_envelope(&output, "report");
    assert!(
        !output.stdout.is_empty(),
        "the run prints its result before the report write fails"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let document: serde_json::Value = serde_json::from_str(stdout.trim()).expect("the result is one JSON object");
    assert_eq!(document["schemaVersion"], 1, "{stdout}");
    assert!(!report.exists(), "the failed write creates no report");
    assert_eq!(commit_count(&fixture), 1, "a dry run leaves the git history alone");
    assert!(fixture.read("package.json").contains("\"version\": \"1.2.3\""));
    assert_eq!(
        fixture.read("CHANGELOG.md"),
        changelog_before,
        "a dry run leaves the changelog alone"
    );
}
