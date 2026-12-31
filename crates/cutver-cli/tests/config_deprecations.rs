//! The deprecation channel at 1.0.0: the table is empty, and the six spellings it carried are refused.
//!
//! This file used to assert the opposite — six deprecated spellings that kept working and warned. The
//! 1.0.0 release executes the removal those rows announced (S9): the rows are gone, the loader's
//! tolerance is gone, and every spelling the table named is an unknown key now. What is pinned here is
//! both halves at once:
//!
//! - the channel still exists — `DEPRECATIONS` is empty, `--json` still carries a `warnings` array, and
//!   a warning never moves an exit code — because it is the machinery the next rename needs;
//! - every removed spelling fails closed, naming the key and the table it lives in, before anything
//!   could warn about a document that does not load.
//!
//! The two `[version] strategy` rows were **values**, not keys, so they were not removed with the rest:
//! `strategy` is still a key, `"manual"` and `"conventional"` still load, and `"plugin"` is still the
//! only value release code reads. `a_strategy_value_the_host_does_not_read_still_loads_silently` pins
//! that, because an upgrading reader has to know what happened to them.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use common::ci::Sinks;
use common::cutver_command;
use tempfile::TempDir;

/// What the loader answers for the removed `[version] source` alias: not a key any more, so the
/// unknown-key pass refuses the document and names the key and the table it lives in.
const SOURCE_ERROR: &str = "unknown configuration key 'source' in [version] table in cutver.toml";

/// The same sentence for `[project].name`, whose table is not accepted either.
const PROJECT_NAME_ERROR: &str = "unknown configuration key 'name' in [project] table in cutver.toml";

/// `[project]` with no key inside it leaves no key to name, so the answer names the table as an unknown
/// top-level key of the document.
const PROJECT_TABLE_ERROR: &str = "unknown top-level key 'project' in cutver.toml";

const PACKAGE_JSON: &str = "{\n  \"name\": \"deprecations\",\n  \"version\": \"1.2.3\"\n}\n";
const CARGO_TOML: &str = "[package]\nname = \"deprecations\"\nversion = \"1.2.3\"\n";
const PYPROJECT_TOML: &str = "[project]\nname = \"deprecations\"\nversion = \"1.2.3\"\n";

/// A workspace whose `cutver.toml` is `toml`, with every manifest a document here can name.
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

fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stdout: {}\nstderr: {}",
        stdout_of(output),
        stderr_of(output)
    );
}

/// Fails closed means all four: a non-zero exit, the sentence on stderr, an empty stdout, and no
/// warning — a document the loader refuses must not be reported as a document with a deprecation.
fn assert_fails_closed(output: &Output, expected_code: i32, sentence: &str) {
    assert_exit(output, expected_code);
    let stderr = stderr_of(output);
    assert!(
        stderr.contains(sentence),
        "the refusal must name the offending spelling and where it lives ({sentence}); stderr: {stderr}"
    );
    assert!(
        stdout_of(output).is_empty(),
        "a refused document prints no payload; stdout: {}",
        stdout_of(output)
    );
    assert!(
        !stderr.contains("warning:"),
        "a document that does not load cannot carry a deprecation warning; stderr: {stderr}"
    );
}

/// The channel's first half: the table the release emptied, and the plumbing that still reads it.
///
/// A row re-added here is what turns 1.0.0's removal back into a promise, so the assertion fails on
/// purpose: adding a spelling back means restoring the loader tolerance that keeps it loading, its
/// branch in the scan, and the sentence a reader acts on.
#[test]
fn the_table_is_empty_and_the_release_that_emptied_it_was_one_zero_zero() {
    assert!(
        cutver::config::DEPRECATIONS.is_empty(),
        "1.0.0 removed the six spellings this table carried; a row here without the loader's tolerance \
         would be a deprecation that removes nothing, which is the lie this release corrected: {:?}",
        cutver::config::DEPRECATIONS
    );
    assert_eq!(
        cutver::config::REMOVAL_VERSION,
        "1.0.0",
        "the release the removed rows named is the release that shipped their removal"
    );
}

/// A canonical document is silent, and that silence is the channel working: an empty table scans to an
/// empty answer, so nothing is rendered and nothing reaches either channel.
#[test]
fn a_canonical_document_still_loads_and_warns_nothing() {
    let dir = workspace(
        r#"[version]
current_source = "package.json"
strategy = "plugin"
plugin = "probe"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    );

    let output = plain(dir.path(), &["doctor"]);

    assert_exit(&output, 0);
    assert!(
        !stderr_of(&output).contains("warning:"),
        "a canonical document warns about nothing; stderr: {}",
        stderr_of(&output)
    );
}

/// The removed `[version] source` alias, in its table form.
#[test]
fn the_removed_version_source_key_fails_closed_naming_its_table() {
    let dir = workspace(
        r#"[version]
source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    );

    assert_fails_closed(&plain(dir.path(), &["doctor"]), 1, SOURCE_ERROR);
}

/// The same key in the inline spelling of the same table: the scan used to read both forms, so the
/// refusal has to reach both forms too.
#[test]
fn the_removed_version_source_key_fails_closed_in_an_inline_table() {
    let dir = workspace(
        r#"version = { source = "package.json" }

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    );

    assert_fails_closed(&plain(dir.path(), &["doctor"]), 1, SOURCE_ERROR);
}

/// `[project] name`, the removed key with no replacement: the project name comes from the repository.
#[test]
fn the_removed_project_name_key_fails_closed_naming_its_table() {
    let dir = workspace(
        r#"[project]
name = "probe"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    );

    assert_fails_closed(&plain(dir.path(), &["doctor"]), 1, PROJECT_NAME_ERROR);
}

/// `[project]` alone: the table is not a table of `cutver.toml` any more, and because it has no key
/// inside it, the answer names the table itself as the unknown top-level key.
#[test]
fn the_removed_project_table_fails_closed_naming_the_table() {
    let dir = workspace(
        r#"[project]

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    );

    assert_fails_closed(&plain(dir.path(), &["doctor"]), 1, PROJECT_TABLE_ERROR);
}

/// The two removed `kind` values. They are values, so serde's tag dispatch is what refuses them: the
/// message names the value, the line the `[[manifest]]` table starts on, and every value that is
/// accepted, which is what tells a reader what to write instead.
#[test]
fn the_removed_manifest_kind_values_fail_closed_naming_the_value_and_its_line() {
    for (document, value) in [
        (
            r#"[version]
current_source = "Cargo.toml"

[[manifest]]
path = "Cargo.toml"
kind = "toml"
"#,
            "toml",
        ),
        (
            r#"[version]
current_source = "pyproject.toml"

[[manifest]]
path = "pyproject.toml"
kind = "pyproject-toml"
"#,
            "pyproject-toml",
        ),
    ] {
        let dir = workspace(document);
        let output = plain(dir.path(), &["doctor"]);

        assert_fails_closed(&output, 1, &format!("unknown variant `{value}`"));
        let stderr = stderr_of(&output);
        assert!(
            stderr.contains("TOML parse error at line 4, column 1"),
            "serde's tag dispatch points at the table the value sits in, so a reader can find it; stderr: {stderr}"
        );
        assert!(
            stderr.contains("`cargo-package`") && stderr.contains("`pyproject`"),
            "the refusal lists what is accepted instead; stderr: {stderr}"
        );
    }
}

/// The removed `kind` value in a root-level inline array, the second form the old scan read.
#[test]
fn the_removed_manifest_kind_fails_closed_in_an_inline_array() {
    let dir = workspace(
        r#"manifest = [{ path = "Cargo.toml", kind = "toml" }]

[version]
current_source = "Cargo.toml"
"#,
    );

    assert_fails_closed(&plain(dir.path(), &["doctor"]), 1, "unknown variant `toml`");
}

/// `strategy` is a key, and its two inert values are values: neither was in the removal. The one value
/// release code reads is `"plugin"` (`crates/cutver-core/src/bump/plan/resolve.rs:134`), so `"manual"`
/// and `"conventional"` load, mean nothing, and warn about nothing now that the row is gone.
#[test]
fn a_strategy_value_the_host_does_not_read_still_loads_silently() {
    for strategy in ["manual", "conventional"] {
        let dir = workspace(&format!(
            r#"[version]
strategy = "{strategy}"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#
        ));

        let output = plain(dir.path(), &["doctor"]);

        assert_exit(&output, 0);
        assert!(
            !stderr_of(&output).contains("warning:"),
            "the table is empty, so no value warns; stderr: {}",
            stderr_of(&output)
        );
    }
}

/// A key that was never valid stays a different failure from a removed one: both are refused, and the
/// sentence names the table, the key and the document in the same words. Nothing about the removal
/// softened the unknown-key rule.
#[test]
fn a_typo_is_refused_with_the_same_sentence_a_removed_key_gets() {
    let dir = workspace(
        r#"[version]
current_source = "package.json"
colour = "deprecations"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    );

    assert_fails_closed(
        &plain(dir.path(), &["doctor"]),
        1,
        "unknown configuration key 'colour' in [version] table in cutver.toml",
    );
}

/// Under a detected CI the refusal is an error annotation, not a warning annotation: the removed key
/// is a load failure now, and the two channels must not be confused by a runner that only reads the
/// command stream.
#[test]
fn a_removed_key_is_an_error_annotation_under_ci_never_a_warning_annotation() {
    let dir = workspace(
        r#"[version]
source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    );
    let sinks = Sinks::new("config-deprecations");

    let output = common::ci::with_ci(dir.path(), &["doctor"], &sinks);

    assert_exit(&output, 1);
    let stderr = stderr_of(&output);
    assert!(
        stderr.contains("::error::"),
        "a refused document is an error for the runner; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("::warning::") && !stderr.contains("warning:"),
        "nothing about a document that does not load is a warning; stderr: {stderr}"
    );
}
