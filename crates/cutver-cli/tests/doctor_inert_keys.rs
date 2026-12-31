//! What became of the two inert spellings, and the `doctor --json` key set they were reported under.
//!
//! ADR-0006 rule 4's honesty pass marked two spellings the host accepted and did nothing with:
//! `[project] name` and the two inert `[version] strategy` values. The deprecation rows said both would
//! be removed in 1.0.0 and this release kept that promise in the only way that is not a second lie —
//! but the two did not end the same way, because only one of them was a key:
//!
//! - `[project]` and `[project].name` are **gone**: the table is not a key of `cutver.toml` any more,
//!   and a document that declares it is refused as an unknown key (the project name comes from the
//!   repository, so there was no replacement to write);
//! - `strategy` stays a **key**, because `"plugin"` is the one value release code reads
//!   (`crates/cutver-core/src/bump/plan/resolve.rs:134`), and the two rows were values — `"manual"` and
//!   `"conventional"` still load, still mean nothing, and no longer warn, because an empty table has
//!   nothing to say.
//!
//! The channel itself is pinned here too: `doctor --json` keeps every key it had, `warnings` among
//! them, and an empty array is what it carries.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use common::cutver_command;
use tempfile::TempDir;

/// Every key `doctor --json` may carry: a warning travels in `warnings`, never under a new name, the
/// release-notes gate travels in `notes_drift`, which is `null` without `--check-notes`, and the
/// declared per-phase needs travel in `needs`, `[]` for a document that declares none (#326 gap 8).
/// 1.0.0 emptied the table behind `warnings` and moved none of this.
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

/// The one manifest most documents here need: a JSON file holding the version.
const JSON_MANIFEST: &str = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#;

/// A workspace whose `cutver.toml` is `toml`.
fn workspace(toml: &str) -> TempDir {
    let dir = TempDir::new().expect("a temporary workspace");
    fs::write(dir.path().join("cutver.toml"), toml).expect("writing cutver.toml");
    fs::write(dir.path().join("package.json"), PACKAGE_JSON).expect("writing package.json");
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

/// The deprecation lines stderr carries, without the `warning: ` prefix: whole sentences instead of a
/// `contains`, so an extra or missing line is a failure.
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

/// `[project].name` was a key, so the removal is a refusal: the same unknown-key sentence a typo gets,
/// naming the key and the table, with no warning attached to a document that does not load.
#[test]
fn the_removed_project_name_key_is_refused_as_an_unknown_key() {
    let dir = workspace(&format!("[project]\nname = \"inert\"\n\n{JSON_MANIFEST}"));

    let output = plain(dir.path(), &["doctor"]);

    assert_exit(&output, 1);
    let stderr = stderr_of(&output);
    assert!(
        stderr.contains("unknown configuration key 'name' in [project] table in cutver.toml"),
        "the removal left an unknown key where a warning used to be; stderr: {stderr}"
    );
    assert!(
        warning_lines(&stderr).is_empty(),
        "a refused document warns about nothing; stderr: {stderr}"
    );
    assert!(
        stdout_of(&output).is_empty(),
        "the refusal prints no payload; stdout: {}",
        stdout_of(&output)
    );
}

/// The two inert `strategy` values were values, so they are still accepted — and silent, because the
/// rows that warned about them are what 1.0.0 deleted. `"plugin"` is the only value read anywhere.
#[test]
fn the_two_inert_strategy_values_still_load_and_warn_about_neither() {
    for strategy in ["manual", "conventional"] {
        let dir = workspace(&format!("[version]\nstrategy = \"{strategy}\"\n\n{JSON_MANIFEST}"));

        let output = plain(dir.path(), &["doctor", "--json"]);

        assert_exit(&output, 0);
        assert!(
            warning_lines(&stderr_of(&output)).is_empty(),
            "an empty table has nothing to say about `{strategy}`; stderr: {}",
            stderr_of(&output)
        );
        let document: serde_json::Value = serde_json::from_str(&stdout_of(&output)).expect("one JSON object on stdout");
        assert_eq!(
            document["warnings"],
            serde_json::json!([]),
            "the machine channel is empty, not absent: {}",
            stdout_of(&output)
        );
    }
}

/// The channel survives the removal: every `doctor --json` key is still there, the schema version is
/// still first, a clean run is still `ok: true`, and `warnings` is still an empty array.
#[test]
fn doctor_json_carries_every_key_and_an_empty_warnings_array() {
    let dir = workspace(&format!("[version]\nstrategy = \"manual\"\n\n{JSON_MANIFEST}"));

    let output = plain(dir.path(), &["doctor", "--json"]);

    assert_exit(&output, 0);
    let stdout = stdout_of(&output);
    assert!(
        stdout.trim_start().starts_with("{\n  \"schemaVersion\": 1,"),
        "the schema version stays the first key: {stdout}"
    );
    let document: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object on stdout");
    assert_eq!(document["ok"], true, "an empty channel is not drift: {stdout}");
    assert_eq!(
        document["warnings"],
        serde_json::json!([]),
        "an absent warning is an empty array; {stdout}"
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
        "emptying the table behind `warnings` moves no key: {stdout}"
    );
    assert!(
        !stdout.contains("warning: "),
        "the human sentence stays on stderr; stdout: {stdout}"
    );
}
