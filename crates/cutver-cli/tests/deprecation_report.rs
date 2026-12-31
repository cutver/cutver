//! The deprecation channel as data at 1.0.0 (#272, v1.0 block 2 of #346).
//!
//! `tests/config_deprecations.rs` owns what a reader sees: the refusal each removed spelling gets, the
//! exit code, the two output streams. This file owns the half a machine reads — the `warnings` array
//! `doctor --json` carries — and the two surfaces `CONTRACT.md` names as migration warnings.
//!
//! The channel is empty in 1.0.0 and it still has to behave like a channel: an array, never a missing
//! key, in the same place, with `schemaVersion` unmoved. A machine that branches on `warnings` keeps
//! working across the removal, and a document with nothing to warn about still says so explicitly.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use common::cutver_command;
use tempfile::TempDir;

const PACKAGE_JSON: &str = "{\n  \"name\": \"report\",\n  \"version\": \"1.2.3\"\n}\n";

/// The removed `[version] source` spelling: the loader refuses it, so no document reaches the channel.
const REMOVED_SOURCE: &str = r#"[version]
source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#;

const CANONICAL: &str = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#;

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

/// An empty table is still a channel: the key exists, it is an array, and the schema does not move.
#[test]
fn doctor_json_carries_an_empty_warnings_array_and_the_schema_version_does_not_move() {
    let dir = workspace(CANONICAL);

    let output = plain(dir.path(), &["doctor", "--json"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let stdout = stdout_of(&output);
    let document: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object on stdout");
    assert_eq!(document["schemaVersion"], 1, "the version does not move: {stdout}");
    assert_eq!(
        document["warnings"],
        serde_json::json!([]),
        "a channel with nothing to report is an empty array, never a missing key: {stdout}"
    );
    assert!(
        !stdout.contains("warning: "),
        "the human sentence stays on stderr; stdout: {stdout}"
    );
}

/// The other half of the same claim: a document that does not load has nothing to warn about, so the
/// machine channel reports the failure alone and stdout carries no payload at all.
#[test]
fn a_refused_document_reports_the_failure_and_no_warnings() {
    let dir = workspace(REMOVED_SOURCE);

    let output = plain(dir.path(), &["doctor", "--json"]);

    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr_of(&output));
    assert!(
        stdout_of(&output).is_empty(),
        "a refused load renders no document; stdout: {}",
        stdout_of(&output)
    );
    let stderr = stderr_of(&output);
    assert!(
        stderr.contains("unknown configuration key 'source' in [version] table in cutver.toml"),
        "the failure names the removed spelling and its table; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("warning:") && !stderr.contains("\"warnings\""),
        "a refused document carries no deprecation data; stderr: {stderr}"
    );
}

/// A warning is not drift, and the removal changed neither: drift is still `ok: false` and exit `2`,
/// and the channel it reports alongside is empty rather than absent.
#[test]
fn drift_is_still_the_only_reason_the_exit_code_is_two() {
    let dir = workspace(
        r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
"#,
    );
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"report\"\nversion = \"9.9.9\"\n",
    )
    .expect("writing Cargo.toml");

    let output = plain(dir.path(), &["doctor", "--json"]);

    assert_eq!(
        output.status.code(),
        Some(2),
        "drift is the outcome; stderr: {}",
        stderr_of(&output)
    );
    let document: serde_json::Value = serde_json::from_str(&stdout_of(&output)).expect("one JSON object on stdout");
    assert_eq!(document["ok"], false, "stdout: {}", stdout_of(&output));
    assert_eq!(
        document["warnings"],
        serde_json::json!([]),
        "drift is not a deprecation: {}",
        stdout_of(&output)
    );
}

/// `CONTRACT.md` names `cutver init --update` as the second migration-warning surface. It still runs,
/// still finds nothing to add, and warns about nothing, because there is nothing left to migrate.
#[test]
fn init_update_reports_nothing_to_migrate_and_warns_nothing() {
    let dir = workspace(CANONICAL);

    let output = plain(dir.path(), &["config", "init", "--update"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert!(
        stdout_of(&output).contains("already up to date"),
        "the fixture has no new manifest to add; stdout: {}",
        stdout_of(&output)
    );
    assert!(
        !stderr_of(&output).contains("warning:"),
        "an empty table warns about nothing; stderr: {}",
        stderr_of(&output)
    );
}

/// And the same surface on a document it cannot load: `init --update` parses with `toml_edit` and
/// appends a manifest — it has never loaded the schema — so it neither refuses the removed spelling nor
/// claims it is deprecated, which is the half the removal did change. The refusal arrives on the next
/// load, which is where the removal is enforced.
#[test]
fn init_update_reports_no_deprecation_and_refuses_nothing() {
    let dir = workspace(REMOVED_SOURCE);

    let output = plain(dir.path(), &["config", "init", "--update"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let stderr = stderr_of(&output);
    assert!(
        !stderr.contains("warning:"),
        "an empty table cannot claim a removed spelling is deprecated; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("::warning::"),
        "nor can it reach a runner as an annotation; stderr: {stderr}"
    );

    // What the removal did move is the surface that answers about the document: the loader refuses it.
    let doctor = plain(dir.path(), &["doctor"]);
    assert_eq!(doctor.status.code(), Some(1), "stderr: {}", stderr_of(&doctor));
    assert!(
        stderr_of(&doctor).contains("unknown configuration key 'source' in [version] table in cutver.toml"),
        "stderr: {}",
        stderr_of(&doctor)
    );
}
