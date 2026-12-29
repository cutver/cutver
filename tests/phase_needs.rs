//! Declared per-phase needs (`[needs.<phase>]`, #326 gap 8): the table, its closed key sets, and the
//! two surfaces that report it.
//!
//! A declaration is only worth writing if something reads it, so every test here drives the binary:
//! the exit code, what stdout carries and what stderr says. The statuses come from the child's own
//! environment, which each test names in full — a host variable that happens to be set can never
//! decide an assertion, and the names below are ones no host exports.
//!
//! What this suite deliberately does not test is the guard (S6-S8), which `tests/phase_needs_guard.rs`
//! owns: here a declaration is reported and nothing else, so a status is the only thing asserted,
//! and `[needs]` never changes a command's output beyond the two keys it adds.

mod common;

use std::path::Path;
use std::process::Output;

use common::{CHANGELOG_MD, FixtureGuard, PACKAGE_JSON, cutver_command, git_available, init_git_repo, initial_commit};
use serde_json::Value;

/// A variable no host exports, removed from every child before it is set: `unmet` because it is unset.
const UNSET_NEED: &str = "CUTVER_TEST_UNSET_NEED_TOKEN";
/// A variable this suite always sets to a value: `applied` because it is present and non-empty.
const SET_NEED: &str = "CUTVER_TEST_SET_NEED_TOKEN";
/// A variable this suite always sets to `""`: what a CI secret nobody populated looks like.
const BLANK_NEED: &str = "CUTVER_TEST_BLANK_NEED_TOKEN";

/// The three variables below are the only environment a child sees changed, so each test states the
/// whole answer instead of inheriting one.
const NEED_VARIABLES: [&str; 3] = [UNSET_NEED, SET_NEED, BLANK_NEED];

/// A `cutver.toml` with one JSON manifest, a changelog to render notes from, `root` above the first
/// table header — where a root-level key such as `needs = { ... }` has to be to be a root key at all,
/// so it ends with a newline — and `extra` verbatim after the tables.
fn cutver_toml(root: &str, extra: &str) -> String {
    format!(
        r#"{root}[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

{extra}
"#
    )
}

/// A committed workspace whose document carries `extra` after its tables.
fn fixture(name: &str, extra: &str) -> FixtureGuard {
    fixture_with_root(name, "", extra)
}

/// A committed workspace whose document also carries `root`, above every table header, because `plan`
/// reads Git: `HEAD`, the branch and the clean-tree guard.
fn fixture_with_root(name: &str, root: &str, extra: &str) -> FixtureGuard {
    assert!(
        git_available(),
        "the git CLI is required for the plan surface but was not found in PATH"
    );
    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write("cutver.toml", &cutver_toml(root, extra));
    init_git_repo(fixture);
    initial_commit(fixture);
    guard
}

/// Runs the binary with this suite's three variables removed first, so only `env` decides them.
fn run(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = cutver_command(dir);
    for name in NEED_VARIABLES {
        command.env_remove(name);
    }
    for (key, value) in env {
        command.env(key, value);
    }
    command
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

fn json_of(output: &Output) -> Value {
    let stdout = stdout_of(output);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|err| panic!("stdout must be one JSON object, got {stdout:?}: {err}"))
}

/// The declared needs of a run, as the surface printed them.
fn needs_of(document: &Value) -> &Vec<Value> {
    document["needs"]
        .as_array()
        .unwrap_or_else(|| panic!("the surface must carry a `needs` array: {document}"))
}

/// The order of the four keys of one need, as the bytes carry them.
///
/// `serde_json::Value` reorders object keys into a sorted map, so equality cannot see the documented
/// `phase`, `kind`, `name`, `status` order; the document's own text can.
fn first_need_key_order(raw: &str) -> Vec<&'static str> {
    const KEYS: [&str; 4] = ["phase", "kind", "name", "status"];
    let start = raw.find("\"needs\"").expect("the document carries the `needs` key");
    let entry = &raw[start..];
    let entry = &entry[..entry.find('}').expect("an entry closes")];
    let mut found: Vec<(usize, &'static str)> = KEYS
        .iter()
        .map(|key| {
            let needle = format!("\"{key}\":");
            let at = entry
                .find(&needle)
                .unwrap_or_else(|| panic!("a need carries `{key}`: {entry}"));
            (at, *key)
        })
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, key)| key).collect()
}

/// S1, S2, S4: `doctor --json` reports every declared need, ordered by the closed phase set, `env`
/// before `path`, then declaration order — and each entry carries `phase`, `kind`, `name`, `status`.
#[test]
fn doctor_json_reports_every_declared_need_in_the_documented_order() {
    let guard = fixture(
        "needs-doctor-json",
        // A need this test can prove unmet must not name a variable the host may export. Naming the
        // real publish token made the assertion depend on the environment: on a machine that exports
        // `CARGO_REGISTRY_TOKEN` — which is the machine that runs a release — the status is `applied`
        // and the test fails, so the preflight of that very release could not pass.
        r#"[needs.publish]
env = ["CUTVER_TEST_UNSET_NEED_TOKEN", "CUTVER_TEST_SET_NEED_TOKEN"]
path = ["secrets/publish-token.txt"]

[needs.bump]
env = ["CUTVER_TEST_BLANK_NEED_TOKEN"]
"#,
    );
    let fixture = guard.fixture();
    fixture.write("secrets/publish-token.txt", "a token the phase needs\n");

    let output = run(
        &fixture.dir,
        &["doctor", "--json"],
        &[(SET_NEED, "a-value"), (BLANK_NEED, "")],
    );

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert!(
        stderr_of(&output).is_empty(),
        "a declaration is not a warning: {}",
        stderr_of(&output)
    );

    let document = json_of(&output);
    assert_eq!(
        needs_of(&document),
        &vec![
            serde_json::json!({"phase": "bump", "kind": "env", "name": BLANK_NEED, "status": "unmet"}),
            serde_json::json!({"phase": "publish", "kind": "env", "name": "CUTVER_TEST_UNSET_NEED_TOKEN", "status": "unmet"}),
            serde_json::json!({"phase": "publish", "kind": "env", "name": SET_NEED, "status": "applied"}),
            serde_json::json!({"phase": "publish", "kind": "path", "name": "secrets/publish-token.txt", "status": "applied"}),
        ],
        "{}",
        stdout_of(&output)
    );
    assert_eq!(
        first_need_key_order(&stdout_of(&output)),
        vec!["phase", "kind", "name", "status"],
        "the entry keys keep their documented order: {}",
        stdout_of(&output)
    );
}

/// S2: an unset **or empty** variable is `unmet`; only a present, non-empty one is `applied`.
///
/// The empty case is the one that matters: a CI secret nobody populated arrives as `""`, and calling
/// that present would send the release to a registry with nothing to authenticate with.
#[test]
fn an_empty_variable_is_unmet_and_a_set_one_is_applied() {
    let guard = fixture(
        "needs-env-status",
        r#"[needs.publish]
env = ["CUTVER_TEST_UNSET_NEED_TOKEN", "CUTVER_TEST_BLANK_NEED_TOKEN", "CUTVER_TEST_SET_NEED_TOKEN"]
"#,
    );

    let output = run(
        &guard.fixture().dir,
        &["doctor", "--json"],
        &[(BLANK_NEED, ""), (SET_NEED, "a-value")],
    );

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let document = json_of(&output);
    let statuses: Vec<(&str, &str)> = needs_of(&document)
        .iter()
        .map(|need| {
            (
                need["name"].as_str().expect("a name"),
                need["status"].as_str().expect("a status"),
            )
        })
        .collect();
    assert_eq!(
        statuses,
        vec![(UNSET_NEED, "unmet"), (BLANK_NEED, "unmet"), (SET_NEED, "applied")],
        "{}",
        stdout_of(&output)
    );
}

/// S3: a leading `~` expands to the home directory and a relative path resolves against
/// `Config::root_dir`; the need is met when the file exists and is readable.
#[test]
fn a_path_resolves_a_tilde_and_the_workspace_root() {
    let guard = fixture(
        "needs-path-status",
        r#"[needs.push]
path = ["~/.cargo/credentials.toml", "secrets/push-token.txt", "missing/push-token.txt"]
"#,
    );
    let fixture = guard.fixture();
    fixture.write(".cargo/credentials.toml", "the token the push needs\n");
    fixture.write("secrets/push-token.txt", "the token the push reads\n");
    let home = fixture.dir.to_string_lossy().to_string();

    let output = run(
        &fixture.dir,
        &["doctor", "--json"],
        &[("HOME", &home), ("USERPROFILE", &home)],
    );

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let document = json_of(&output);
    let reported: Vec<(&str, &str)> = needs_of(&document)
        .iter()
        .map(|need| {
            (
                need["name"].as_str().expect("the spelling"),
                need["status"].as_str().expect("a status"),
            )
        })
        .collect();
    assert_eq!(
        reported,
        vec![
            ("~/.cargo/credentials.toml", "applied"),
            ("secrets/push-token.txt", "applied"),
            ("missing/push-token.txt", "unmet"),
        ],
        "the spelling stays the one the document wrote: {}",
        stdout_of(&output)
    );
}

/// S5: `plan --json` advertises the same array, so a CI job preflights a phase without running it.
#[test]
fn plan_json_carries_the_same_needs_array() {
    let guard = fixture(
        "needs-plan-json",
        r#"[needs.publish]
env = ["CARGO_REGISTRY_TOKEN", "CUTVER_TEST_SET_NEED_TOKEN"]
path = ["secrets/publish-token.txt"]
"#,
    );
    let fixture = guard.fixture();
    fixture.write("secrets/publish-token.txt", "a token the phase needs\n");
    let env = [(SET_NEED, "a-value")];

    let doctor = run(&fixture.dir, &["doctor", "--json"], &env);
    assert_eq!(doctor.status.code(), Some(0), "stderr: {}", stderr_of(&doctor));

    let plan = run(&fixture.dir, &["release", "plan", "--json", "patch"], &env);
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", stderr_of(&plan));

    let planned = json_of(&plan);
    assert_eq!(
        needs_of(&planned),
        needs_of(&json_of(&doctor)),
        "the two surfaces carry one array: {}",
        stdout_of(&plan)
    );
    assert_eq!(
        first_need_key_order(&stdout_of(&plan)),
        vec!["phase", "kind", "name", "status"],
        "{}",
        stdout_of(&plan)
    );
}

/// S5, S8: a project that declares nothing emits the plan it always did — no `needs` key at all, so
/// the bytes a consumer already parses cannot move.
#[test]
fn a_document_that_declares_nothing_adds_no_key_to_the_plan() {
    let guard = fixture("needs-plan-absent", "");

    let output = run(&guard.fixture().dir, &["release", "plan", "--json", "patch"], &[]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let raw = stdout_of(&output);
    assert!(
        !raw.contains("\"needs\""),
        "a document that declares nothing emits no `needs` key: {raw}"
    );

    let document = json_of(&output);
    let mut keys: Vec<String> = document
        .as_object()
        .expect("the plan is one object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "artifacts",
            "blockers",
            "branch",
            "changelog",
            "commit",
            "commit_message",
            "current_version",
            "floating_tag",
            "gates",
            "level",
            "manifests",
            "next_version",
            "notes",
            "notes_path",
            "phases",
            "preflight",
            "read_only",
            "releasable",
            "schemaVersion",
            "tag",
            "tag_prefix",
        ],
        "{raw}"
    );
}

/// S1: a phase outside `bump`, `push` and `publish` is a configuration error that names the spelling
/// and exits `1` — a table nothing reads is worse than no table.
#[test]
fn a_phase_outside_the_closed_set_is_a_configuration_error_that_names_it() {
    let guard = fixture(
        "needs-unknown-phase",
        r#"[needs.deploy]
env = ["CUTVER_TEST_SET_NEED_TOKEN"]
"#,
    );

    let output = run(&guard.fixture().dir, &["doctor"], &[(SET_NEED, "a-value")]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    assert!(stderr.contains("deploy"), "the error names the phase: {stderr}");
    assert!(
        stderr.contains("bump") && stderr.contains("push") && stderr.contains("publish"),
        "the error names the closed set it belongs to: {stderr}"
    );
}

/// S1: a key outside `env` and `path` is refused instead of ignored — including `network`, which no
/// key in this table can honour (S9), and an `env` written directly under `[needs]`.
#[test]
fn a_key_outside_the_closed_set_is_a_configuration_error_that_names_it() {
    for (needs, spelling) in [
        ("[needs.publish]\nnetwork = true\n", "network"),
        ("[needs.publish]\npaths = [\"a\"]\n", "paths"),
    ] {
        let guard = fixture("needs-unknown-key", needs);

        let output = run(&guard.fixture().dir, &["doctor"], &[]);

        assert_eq!(output.status.code(), Some(1), "{needs}: stdout: {}", stdout_of(&output));
        let stderr = stderr_of(&output);
        assert!(stderr.contains(spelling), "the error names the key: {stderr}");
        assert!(stderr.contains("needs.publish"), "the error names the table: {stderr}");
    }

    // A key directly under `[needs]` is read as a phase, so `env` there is an unknown phase.
    let guard = fixture(
        "needs-key-as-phase",
        "[needs]\nenv = [\"CUTVER_TEST_SET_NEED_TOKEN\"]\n",
    );
    let output = run(&guard.fixture().dir, &["doctor"], &[]);
    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    assert!(
        stderr.contains("env") && stderr.contains("phase"),
        "a key under `[needs]` is a phase, and the error says so: {stderr}"
    );
}

/// S1, S9: both spellings of a phase table answer the same question. The inline form is the one
/// `toml_edit` records as a value instead of a table, and a schema pass that only reads tables accepts
/// `network` without a word — the promise nothing verifies S9 forbids.
#[test]
fn an_inline_phase_table_refuses_an_unknown_key() {
    for (root, extra, table, key) in [
        ("", "[needs]\npublish = { network = true }", "needs.publish", "network"),
        (
            "",
            "[needs]\npush = { registry = \"crates.io\" }",
            "needs.push",
            "registry",
        ),
        (
            "needs = { publish = { network = true } }\n",
            "",
            "needs.publish",
            "network",
        ),
    ] {
        let document = format!("{root}{extra}");
        let guard = fixture_with_root("needs-inline-unknown-key", root, extra);

        let output = run(&guard.fixture().dir, &["doctor"], &[]);

        assert_eq!(
            output.status.code(),
            Some(1),
            "{document}: stdout: {}",
            stdout_of(&output)
        );
        let stderr = stderr_of(&output);
        assert!(
            stderr.contains("unknown configuration key"),
            "{document}: the schema pass refuses it, not a parse accident: {stderr}"
        );
        assert!(
            stderr.contains(&format!("'{key}'")),
            "{document}: the error names the key: {stderr}"
        );
        assert!(
            stderr.contains(&format!("[{table}]")),
            "{document}: the error names the table: {stderr}"
        );
    }
}

/// S1: a phase whose value is not a table at all is refused naming the phase, in either spelling.
/// The inline form is the silent one: serde ignores the unknown field `deploy`, so without the schema
/// pass the document loads and the declaration is simply gone.
#[test]
fn a_phase_value_that_is_not_a_table_is_refused_naming_the_phase() {
    for (root, extra, phase) in [
        ("needs = { deploy = \"x\" }\n", "", "deploy"),
        ("needs = { deploy = [\"x\"] }\n", "", "deploy"),
        ("", "[needs]\ndeploy = \"x\"", "deploy"),
        ("", "[needs]\ndeploy = [\"x\"]", "deploy"),
    ] {
        let document = format!("{root}{extra}");
        let guard = fixture_with_root("needs-phase-shape", root, extra);

        let output = run(&guard.fixture().dir, &["doctor"], &[]);

        assert_eq!(
            output.status.code(),
            Some(1),
            "{document}: stdout: {}",
            stdout_of(&output)
        );
        let stderr = stderr_of(&output);
        assert!(
            stderr.contains("unknown phase"),
            "{document}: the error names the phase: {stderr}"
        );
        assert!(
            stderr.contains(&format!("'{phase}'")),
            "{document}: the error names `{phase}`: {stderr}"
        );
    }
}

/// S1: an unknown key inside `[needs.<phase>]` is refused, not silently dropped — the same rule
/// every other closed table obeys.
#[test]
fn an_unknown_key_inside_a_phase_table_is_refused() {
    let guard = fixture(
        "needs-unknown-phase-key",
        r#"[needs.publish]
env = ["CUTVER_TEST_SET_NEED_TOKEN"]
registry = "crates.io"
"#,
    );

    let output = run(&guard.fixture().dir, &["doctor"], &[(SET_NEED, "a-value")]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    assert!(stderr.contains("registry"), "the error names the key: {stderr}");
    assert!(
        stderr.contains("unknown configuration key"),
        "the error is the schema pass's, not a parse accident: {stderr}"
    );
}

/// S4: the human dashboard carries one row per declared need, naming the phase, the kind, the
/// spelling and the status. Without a declaration the dashboard keeps the bytes it had.
#[test]
fn the_dashboard_carries_one_row_per_need() {
    let guard = fixture(
        "needs-dashboard",
        r#"[needs.publish]
env = ["CUTVER_TEST_SET_NEED_TOKEN", "CUTVER_TEST_UNSET_NEED_TOKEN"]
path = ["secrets/publish-token.txt"]
"#,
    );
    let workspace = guard.fixture();
    workspace.write("secrets/publish-token.txt", "a token the phase needs\n");

    let output = run(&workspace.dir, &["doctor"], &[(SET_NEED, "a-value")]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let stdout = stdout_of(&output);
    for expected in [
        "publish",
        "env",
        SET_NEED,
        "applied",
        UNSET_NEED,
        "unmet",
        "path",
        "secrets/publish-token.txt",
    ] {
        assert!(stdout.contains(expected), "the dashboard names `{expected}`: {stdout}");
    }
    let rows: Vec<&str> = stdout
        .lines()
        .filter(|line| line.trim_start().starts_with("Need"))
        .collect();
    assert_eq!(rows.len(), 3, "one row per need, and no row beyond them: {stdout}");

    // Nothing declared: no row, and therefore no new bytes on the dashboard.
    let empty = fixture("needs-dashboard-empty", "");
    let output = run(&empty.fixture().dir, &["doctor"], &[]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert!(
        !stdout_of(&output).contains("Need"),
        "no declaration prints no row: {}",
        stdout_of(&output)
    );
}
