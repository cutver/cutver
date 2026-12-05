//! The two spellings the host accepts and does nothing with (ADR-0006 rule 4's honesty pass).
//!
//! ADR-0006 records that `[project] name` is parsed and never read, and that `[version] strategy` is
//! honoured only when it is `"plugin"`. The maintainer's decision is to mark both inert — not to
//! remove them and not to make them effective — and the deprecation channel is where a spelling that
//! keeps working says so (`CONTRACT.md` Pillar IV.2). A reader has to be able to tell a rename from an
//! accepted-and-ignored spelling, so the sentence names which one it is: a replacement to use, or the
//! reason nothing happens.
//!
//! Both channels carry the same sentence, and neither moves `ok` or the exit code: warnings are not
//! drift. This file drives the binary, because `tests/e2e_doctor.rs` is `#![cfg(unix)]` and executes
//! nothing on this host.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use common::cutver_command;
use tempfile::TempDir;

/// The three rename sentences, byte for byte as they read before the inert rows existed.
const SOURCE_MESSAGE: &str = "[version].source is deprecated, use current_source; it will be removed in 1.0.0";
const KIND_TOML_MESSAGE: &str =
    r#"[[manifest]].kind = "toml" is deprecated, use "cargo-package"; it will be removed in 1.0.0"#;
const KIND_PYPROJECT_MESSAGE: &str =
    r#"[[manifest]].kind = "pyproject-toml" is deprecated, use "pyproject"; it will be removed in 1.0.0"#;

/// The sentences for the spellings that are accepted and have no effect. A warning with no
/// replacement still says what happens instead, which is what makes it actionable.
const PROJECT_NAME_MESSAGE: &str = "[project].name is accepted and has no effect (the project name comes from the repository); it will be removed in 1.0.0";
const STRATEGY_MANUAL_MESSAGE: &str = r#"[version].strategy = "manual" is accepted and has no effect (the bump level comes from the command line); it will be removed in 1.0.0"#;
const STRATEGY_CONVENTIONAL_MESSAGE: &str = r#"[version].strategy = "conventional" is accepted and has no effect (the bump level comes from the command line); it will be removed in 1.0.0"#;

/// Every key `doctor --json` may carry: a warning travels in `warnings`, never under a new name, the
/// release-notes gate travels in `notes_drift`, which is `null` without `--check-notes`, and the
/// declared per-phase needs travel in `needs`, `[]` for a document that declares none (#326 gap 8).
const DOCTOR_KEYS: [&str; 10] = [
    "schemaVersion",
    "ok",
    "checks",
    "version_drift",
    "changelog_drift",
    "notes_drift",
    "warnings",
    "plugins",
    "needs",
    "plugin_load_error",
];

const PACKAGE_JSON: &str = "{\n  \"name\": \"inert\",\n  \"version\": \"1.2.3\"\n}\n";
const CARGO_TOML: &str = "[package]\nname = \"inert\"\nversion = \"1.2.3\"\n";
const PYPROJECT_TOML: &str = "[project]\nname = \"inert\"\nversion = \"1.2.3\"\n";

/// The one manifest most documents here need: a JSON file holding the version.
const JSON_MANIFEST: &str = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#;

/// A workspace whose `cutver.toml` is `toml`, with every file a document here can name.
fn workspace(toml: &str) -> TempDir {
    let dir = TempDir::new().expect("a temporary workspace");
    fs::write(dir.path().join("cutver.toml"), toml).expect("writing cutver.toml");
    fs::write(dir.path().join("package.json"), PACKAGE_JSON).expect("writing package.json");
    fs::write(dir.path().join("Cargo.toml"), CARGO_TOML).expect("writing Cargo.toml");
    fs::write(dir.path().join("pyproject.toml"), PYPROJECT_TOML).expect("writing pyproject.toml");
    dir
}

fn plain(dir: &Path, args: &[&str]) -> Output {
    cutver_command(dir)
        .args(args)
        .output()
        .expect("failed to execute the cutver binary")
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

/// The deprecation lines stderr carries, in the order they were printed, without the `warning: `
/// prefix: whole sentences instead of a `contains`, so an extra or missing line is a failure.
fn warning_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("warning: "))
        .map(str::to_string)
        .collect()
}

fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stdout: {}\nstderr: {}",
        stdout_of(output),
        stderr_of(output)
    );
}

/// `[project] name` is parsed, nothing reads it, and the one warning says exactly that: accepted,
/// no effect, why, and the release that removes it.
#[test]
fn an_inert_project_name_warns_once_and_says_what_happens_instead() {
    let dir = workspace(&format!("[project]\nname = \"inert\"\n\n{JSON_MANIFEST}"));

    let output = plain(dir.path(), &["doctor"]);

    assert_exit(&output, 0);
    let stderr = stderr_of(&output);
    let warnings = warning_lines(&stderr);
    assert_eq!(
        warnings,
        vec![PROJECT_NAME_MESSAGE.to_string()],
        "one warning, naming the key once; stderr: {stderr}"
    );
    let line = &warnings[0];
    assert!(line.starts_with("[project].name"), "stderr: {stderr}");
    assert!(
        line.contains("is accepted"),
        "the reader must know the spelling still parses; stderr: {stderr}"
    );
    assert!(
        line.contains("has no effect"),
        "an inert spelling is not a rename and must not read like one; stderr: {stderr}"
    );
    assert!(
        line.contains("removed in 1.0.0"),
        "a warning nobody can act on is not a deprecation; stderr: {stderr}"
    );
    assert!(
        !stdout_of(&output).contains("warning: "),
        "stdout carries the payload, never the warning; stdout: {}",
        stdout_of(&output)
    );
}

/// Two inert spellings in one document: one warning each, each naming its own key and value.
#[test]
fn the_two_inert_spellings_warn_once_each_naming_their_own_key_and_value() {
    let dir = workspace(&format!(
        "[version]\nstrategy = \"manual\"\n\n[project]\nname = \"inert\"\n\n{JSON_MANIFEST}"
    ));

    let output = plain(dir.path(), &["doctor"]);

    assert_exit(&output, 0);
    assert_eq!(
        warning_lines(&stderr_of(&output)),
        vec![PROJECT_NAME_MESSAGE.to_string(), STRATEGY_MANUAL_MESSAGE.to_string()],
        "two warnings — not one, not three; stderr: {}",
        stderr_of(&output)
    );
}

/// A document can carry both kinds at once, and the human output has to stay readable: one line per
/// spelling, each a whole sentence, so `[project].name`, `[version].source` and `strategy` never
/// share a line or lose their own subject.
#[test]
fn two_inert_spellings_and_a_rename_are_three_warnings_naming_their_own_key() {
    let dir = workspace(&format!(
        "[version]\nsource = \"package.json\"\nstrategy = \"conventional\"\n\n[project]\nname = \"inert\"\n\n{JSON_MANIFEST}"
    ));

    let output = plain(dir.path(), &["doctor"]);

    assert_exit(&output, 0);
    assert_eq!(
        warning_lines(&stderr_of(&output)),
        vec![
            SOURCE_MESSAGE.to_string(),
            PROJECT_NAME_MESSAGE.to_string(),
            STRATEGY_CONVENTIONAL_MESSAGE.to_string(),
        ],
        "stderr: {}",
        stderr_of(&output)
    );
}

/// No false warning: `"plugin"` is the one value any code reads (`crates/cutver-core/src/bump/plan/resolve.rs:134`),
/// and a document with no `[project]` table has no `name` to warn about.
#[test]
fn a_strategy_the_host_honours_and_an_absent_project_table_warn_about_neither() {
    let dir = workspace(&format!("[version]\nstrategy = \"plugin\"\n\n{JSON_MANIFEST}"));

    let output = plain(dir.path(), &["doctor", "--json"]);

    assert_exit(&output, 0);
    let stderr = stderr_of(&output);
    assert!(
        warning_lines(&stderr).is_empty(),
        "neither spelling is deprecated here; stderr: {stderr}"
    );
    let document: serde_json::Value = serde_json::from_str(&stdout_of(&output)).expect("one JSON object on stdout");
    assert_eq!(
        document["warnings"],
        serde_json::json!([]),
        "an absent warning is an empty array; stdout: {}",
        stdout_of(&output)
    );
}

/// The same sentences reach the machine channel, under the existing key, and change neither `ok`
/// nor the exit code: a warning is not drift.
#[test]
fn doctor_json_carries_the_same_sentences_and_a_warning_is_not_drift() {
    let dir = workspace(&format!(
        "[version]\nstrategy = \"manual\"\n\n[project]\nname = \"inert\"\n\n{JSON_MANIFEST}"
    ));

    let output = plain(dir.path(), &["doctor", "--json"]);

    assert_exit(&output, 0);
    let stdout = stdout_of(&output);
    assert!(
        stdout.trim_start().starts_with("{\n  \"schemaVersion\": 1,"),
        "the schema version stays the first key: {stdout}"
    );
    let document: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object on stdout");
    assert_eq!(document["ok"], true, "warnings are not drift: {stdout}");
    assert_eq!(
        document["warnings"],
        serde_json::json!([PROJECT_NAME_MESSAGE, STRATEGY_MANUAL_MESSAGE]),
        "the same sentences, in the same order, as data: {stdout}"
    );
    let mut keys: Vec<&str> = document
        .as_object()
        .expect("one JSON object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    let mut expected = DOCTOR_KEYS.to_vec();
    expected.sort_unstable();
    assert_eq!(
        keys, expected,
        "a warning travels in `warnings`; it never adds a key: {stdout}"
    );
    assert!(
        !stdout.contains("warning: "),
        "the human sentence stays on stderr; stdout: {stdout}"
    );
    assert_eq!(
        warning_lines(&stderr_of(&output)),
        vec![PROJECT_NAME_MESSAGE.to_string(), STRATEGY_MANUAL_MESSAGE.to_string()],
        "the human line is emitted either way; stderr: {}",
        stderr_of(&output)
    );
}

/// The rename rows keep their message text: changing the row type must not change a single byte a
/// reader already learned.
#[test]
fn the_three_rename_sentences_are_byte_for_byte_unchanged() {
    let dir = workspace(
        r#"[version]
source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[manifest]]
path = "Cargo.toml"
kind = "toml"

[[manifest]]
path = "pyproject.toml"
kind = "pyproject-toml"
"#,
    );

    let output = plain(dir.path(), &["doctor", "--json"]);

    assert_exit(&output, 0);
    let document: serde_json::Value = serde_json::from_str(&stdout_of(&output)).expect("one JSON object on stdout");
    assert_eq!(
        document["warnings"],
        serde_json::json!([SOURCE_MESSAGE, KIND_TOML_MESSAGE, KIND_PYPROJECT_MESSAGE]),
        "stdout: {}",
        stdout_of(&output)
    );
}
