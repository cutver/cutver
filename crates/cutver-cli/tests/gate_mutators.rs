//! `cutver gate add|remove|list`: ADR-0006 rule 2's mutators for `[gates] require` (S2-S4).
//!
//! Each one edits that key and nothing else: comments, key order, blank lines and formatting survive
//! (`CONTRACT.md`, Pillar II.2), a refusal is a refusal with a named exit code rather than a silent no-op, and
//! `--json` carries the same facts through the envelope every surface shares (`schemaVersion` first,
//! then the payload, and an `error` object with `code`, `exitCode` and `message` on a failure).
//!
//! The behaviour is pinned through the binary, not through `src/cli/args/tests.rs`: that file sits at
//! its recorded line cap (S8), so a new flag is proven here.

mod common;

use std::process::Output;

use common::{Fixture, FixtureGuard, cutver_command};
use serde_json::Value;

/// The commit `attest` records below. `attest` validates the shape of a commit and reads no
/// repository, so a fixed sha keeps this suite free of git.
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// The configuration every fixture starts from, with `[gates]` appended by the caller.
///
/// It carries a comment, two tables and a blank line between them, because those are exactly the
/// bytes a surgical edit must not touch.
const BASE: &str = r#"# A comment that must survive every edit
[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"

"#;

/// A `[gates]` table that already declares `lint`, with a key whose comment must survive an append.
const DECLARED: &str = "[gates]\ndir = \".cutver/attestations\"\nrequire = [\"lint\"] # the gates a release requires\n";

/// A `[gates]` table with three gates, so an edit in the middle has neighbours on both sides.
const THREE: &str = "[gates]\nrequire = [\"lint\", \"smoke\", \"e2e\"]\n";

/// Every legal spelling of `[gates] require` a no-op edit must leave byte for byte as it was.
const FORMS: [(&str, &str); 3] = [
    ("single-line", "[gates]\nrequire = [\"lint\", \"smoke\"]\n"),
    (
        "multi-line-trailing-comma",
        "[gates]\nrequire = [\n  \"lint\",\n  \"smoke\",\n]\n",
    ),
    ("multi-line", "[gates]\nrequire = [\n  \"lint\",\n  \"smoke\"\n]\n"),
];

/// A workspace whose `cutver.toml` is [`BASE`] with `gates` appended.
fn workspace(name: &str, gates: &str) -> FixtureGuard {
    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();
    fixture.write("package.json", r#"{"version":"1.2.3"}"#);
    fixture.write("cutver.toml", &format!("{BASE}{gates}"));
    guard
}

fn cutver(fixture: &Fixture, args: &[&str]) -> Output {
    cutver_command(&fixture.dir)
        .env_remove("NO_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("CLICOLOR")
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

/// The one line of a `cutver.toml` that carries `[gates] require`.
fn require_line(text: &str) -> &str {
    text.lines()
        .find(|line| line.trim_start().starts_with("require"))
        .unwrap_or_else(|| panic!("the file declares `require`: {text:?}"))
}

/// The gates `cutver gate list --json` reports, in the order it reports them.
fn listed(fixture: &Fixture) -> Vec<String> {
    let output = cutver(fixture, &["gate", "list", "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "`gate list --json` must read back the file the mutator wrote: {}",
        stderr_of(&output)
    );
    let parsed: Value = serde_json::from_str(stdout_of(&output).trim()).expect("`gate list --json` prints one object");
    parsed["gates"]
        .as_array()
        .expect("`gates` is an array")
        .iter()
        .map(|entry| entry["name"].as_str().expect("every entry names its gate").to_string())
        .collect()
}

#[test]
fn add_appends_the_gate_and_keeps_every_comment_line_and_key_before_it() {
    let guard = workspace("gate-add", DECLARED);
    let fixture = guard.fixture();
    let before = fixture.read("cutver.toml");

    let output = cutver(fixture, &["gate", "add", "smoke"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert_eq!(stderr_of(&output), "", "a successful edit writes nothing on stderr");
    let after = fixture.read("cutver.toml");
    assert_ne!(after, before, "`add` writes the file it edited");
    assert!(
        after.starts_with(BASE),
        "every line before `[gates]` survives byte for byte: {after:?}"
    );
    let require = require_line(&after);
    assert!(
        require.contains("\"lint\""),
        "the gate already there stays: {require:?}"
    );
    assert!(require.contains("\"smoke\""), "the new gate is appended: {require:?}");
    assert!(
        require.ends_with("# the gates a release requires"),
        "the comment on the key survives the edit: {require:?}"
    );
    assert!(
        after.contains("dir = \".cutver/attestations\""),
        "the table's other key is untouched: {after:?}"
    );
    assert_eq!(
        listed(fixture),
        vec!["lint".to_string(), "smoke".to_string()],
        "the file still loads and declares both gates in order"
    );
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("smoke"),
        "the report names the gate it declared: {stdout}"
    );
}

#[test]
fn add_creates_the_gates_table_and_the_key_when_the_file_has_neither() {
    let guard = workspace("gate-add-creates", "");
    let fixture = guard.fixture();
    let before = fixture.read("cutver.toml");

    let output = cutver(fixture, &["gate", "add", "smoke"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert_eq!(stderr_of(&output), "");
    let after = fixture.read("cutver.toml");
    assert!(
        after.starts_with(&before),
        "a created table is appended: no byte before the original end changes: {after:?}"
    );
    assert!(after.contains("[gates]"), "the table is created: {after:?}");
    assert!(
        require_line(&after).contains("\"smoke\""),
        "the key is created with the gate: {after:?}"
    );
    assert_eq!(listed(fixture), vec!["smoke".to_string()], "the created table loads");
}

#[test]
fn add_refuses_a_gate_that_is_already_declared_and_leaves_the_file_byte_identical() {
    let guard = workspace("gate-add-duplicate", DECLARED);
    let fixture = guard.fixture();
    let before = fixture.read("cutver.toml");

    let output = cutver(fixture, &["gate", "add", "lint"]);

    assert_eq!(
        output.status.code(),
        Some(1),
        "a duplicate is a refusal, not a silent no-op: {}",
        stderr_of(&output)
    );
    assert!(stdout_of(&output).is_empty(), "a refusal prints nothing on stdout");
    let stderr = stderr_of(&output);
    assert!(stderr.contains("lint"), "the refusal names the gate: {stderr}");
    assert!(stderr.contains("cutver.toml"), "the refusal names the file: {stderr}");
    assert_eq!(fixture.read("cutver.toml"), before, "a refused edit writes no byte");
}

#[test]
fn add_refuses_a_name_that_could_not_be_a_gate_and_writes_nothing() {
    let guard = workspace("gate-add-invalid", DECLARED);
    let fixture = guard.fixture();
    let before = fixture.read("cutver.toml");

    let output = cutver(fixture, &["gate", "add", ".hidden"]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    assert!(stdout_of(&output).is_empty());
    assert!(
        stderr_of(&output).contains(".hidden"),
        "the refusal names the value it rejected: {}",
        stderr_of(&output)
    );
    assert_eq!(fixture.read("cutver.toml"), before, "nothing was written");
}

#[test]
fn remove_drops_the_gate_and_keeps_the_others_in_order_and_the_file_around_them() {
    let guard = workspace("gate-remove", THREE);
    let fixture = guard.fixture();

    let output = cutver(fixture, &["gate", "remove", "smoke"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert_eq!(stderr_of(&output), "");
    let after = fixture.read("cutver.toml");
    assert!(after.starts_with(BASE), "the lines before `[gates]` survive: {after:?}");
    let require = require_line(&after);
    assert!(!require.contains("smoke"), "the removed gate is gone: {require:?}");
    let lint = require.find("\"lint\"").expect("lint stays");
    let e2e = require.find("\"e2e\"").expect("e2e stays");
    assert!(
        lint < e2e,
        "the surviving gates keep their declaration order: {require:?}"
    );
    assert_eq!(
        listed(fixture),
        vec!["lint".to_string(), "e2e".to_string()],
        "the file still loads and declares the survivors in order"
    );
    assert!(
        stdout_of(&output).contains("smoke"),
        "the report names the gate it removed: {}",
        stdout_of(&output)
    );
}

#[test]
fn remove_keeps_the_key_when_the_last_gate_goes_and_says_so() {
    let guard = workspace(
        "gate-remove-empty",
        "[gates]\ndir = \".cutver/attestations\"\nrequire = [\"smoke\"]\n",
    );
    let fixture = guard.fixture();

    let output = cutver(fixture, &["gate", "remove", "smoke"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert_eq!(stderr_of(&output), "");
    let after = fixture.read("cutver.toml");
    assert!(after.contains("[gates]"), "the table is not deleted: {after:?}");
    assert!(
        after.contains("dir = \".cutver/attestations\""),
        "the table's other key is untouched: {after:?}"
    );
    assert!(
        require_line(&after).trim_end() == "require = []",
        "an empty `require` is written, not deleted: {after:?}"
    );
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("require is now empty") || stdout.contains("require = []"),
        "the report says the array is empty and the key stays: {stdout}"
    );
    assert!(listed(fixture).is_empty(), "the file still loads with no gate declared");
}

#[test]
fn remove_refuses_a_gate_that_is_not_declared_and_leaves_the_file_byte_identical() {
    let guard = workspace("gate-remove-absent", THREE);
    let fixture = guard.fixture();
    let before = fixture.read("cutver.toml");

    let output = cutver(fixture, &["gate", "remove", "docs"]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    assert!(stdout_of(&output).is_empty(), "a refusal prints nothing on stdout");
    let stderr = stderr_of(&output);
    assert!(stderr.contains("docs"), "the refusal names the gate: {stderr}");
    assert!(stderr.contains("cutver.toml"), "the refusal names the file: {stderr}");
    assert_eq!(fixture.read("cutver.toml"), before, "a refused edit writes no byte");
}

#[test]
fn a_dry_run_prints_the_edit_and_leaves_any_legal_require_spelling_byte_identical() {
    for (label, gates) in FORMS {
        let name = format!("gate-dry-{label}");
        let guard = workspace(&name, gates);
        let fixture = guard.fixture();
        let before = fixture.read("cutver.toml");

        for args in [
            vec!["gate", "add", "e2e", "--dry-run"],
            vec!["gate", "remove", "lint", "--dry-run"],
        ] {
            let output = cutver(fixture, &args);
            assert_eq!(
                output.status.code(),
                Some(0),
                "{label} {args:?}: {}",
                stderr_of(&output)
            );
            assert_eq!(
                stderr_of(&output),
                "",
                "{label} {args:?}: a rehearsal writes nothing on stderr"
            );
            let stdout = stdout_of(&output);
            assert!(
                stdout.contains("--dry-run"),
                "{label} {args:?}: a rehearsal says no file was written: {stdout}"
            );
            assert!(
                stdout.contains("require ="),
                "{label} {args:?}: a rehearsal prints the key it would write: {stdout}"
            );
            assert_eq!(
                fixture.read("cutver.toml"),
                before,
                "{label} {args:?}: a --dry-run leaves every byte as it was"
            );
        }

        // And the real edit changes that key alone: the file around it, in this spelling, survives.
        let added = cutver(fixture, &["gate", "add", "e2e"]);
        assert_eq!(added.status.code(), Some(0), "{label}: {}", stderr_of(&added));
        let after = fixture.read("cutver.toml");
        assert!(
            after.starts_with(BASE),
            "{label}: the lines before `[gates]` survive: {after:?}"
        );
        assert_eq!(
            listed(fixture),
            vec!["lint".to_string(), "smoke".to_string(), "e2e".to_string()],
            "{label}: the appended gate lands after the declared ones, in order"
        );
    }
}

#[test]
fn the_mutators_json_opens_with_the_version_and_pins_its_key_order() {
    let guard = workspace("gate-json", DECLARED);
    let fixture = guard.fixture();

    let added = cutver(fixture, &["gate", "add", "smoke", "--json"]);
    assert_eq!(added.status.code(), Some(0), "stderr: {}", stderr_of(&added));
    assert_eq!(stderr_of(&added), "");
    let added_stdout = stdout_of(&added);
    assert_eq!(
        added_stdout.lines().count(),
        1,
        "the surface is one compact object: {added_stdout:?}"
    );
    assert_eq!(
        added_stdout.trim_end(),
        r#"{"schemaVersion":1,"action":"add","gate":"smoke","path":"cutver.toml","require":["lint","smoke"],"dry_run":false,"written":true}"#
    );
    assert!(
        !added_stdout.contains("Next steps"),
        "the next-steps block belongs to the human channel: {added_stdout}"
    );

    let removed = cutver(fixture, &["gate", "remove", "smoke", "--json"]);
    assert_eq!(removed.status.code(), Some(0), "stderr: {}", stderr_of(&removed));
    assert_eq!(
        stdout_of(&removed).trim_end(),
        r#"{"schemaVersion":1,"action":"remove","gate":"smoke","path":"cutver.toml","require":["lint"],"dry_run":false,"written":true}"#
    );

    let listed_json = cutver(fixture, &["gate", "list", "--json"]);
    assert_eq!(
        listed_json.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&listed_json)
    );
    assert_eq!(
        stdout_of(&listed_json).trim_end(),
        r#"{"schemaVersion":1,"commit":null,"dir":".cutver/attestations","gates":[{"name":"lint","attested":null}]}"#
    );
}

#[test]
fn a_json_refusal_is_one_envelope_on_stderr_naming_the_gate_and_the_file() {
    let guard = workspace("gate-json-refusal", DECLARED);
    let fixture = guard.fixture();
    let before = fixture.read("cutver.toml");

    let output = cutver(fixture, &["gate", "add", "lint", "--json"]);

    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr_of(&output));
    assert!(stdout_of(&output).is_empty(), "a refusal prints nothing on stdout");
    let stderr = stderr_of(&output);
    assert_eq!(stderr.lines().count(), 1, "the failure is one line: {stderr:?}");
    assert!(
        stderr.trim_end().starts_with(r#"{"schemaVersion":1,"error":{"code":"#),
        "the version is the first key and the error object follows it: {stderr}"
    );
    let parsed: Value = serde_json::from_str(stderr.trim()).unwrap_or_else(|err| {
        panic!("stderr must be one JSON object, got {stderr:?}: {err}");
    });
    assert_eq!(parsed["schemaVersion"], 1, "{stderr}");
    assert_eq!(parsed["error"]["exitCode"], 1, "{stderr}");
    let message = parsed["error"]["message"]
        .as_str()
        .expect("the envelope carries its message");
    assert!(message.contains("lint"), "the message names the gate: {stderr}");
    assert!(message.contains("cutver.toml"), "the message names the file: {stderr}");
    assert_eq!(fixture.read("cutver.toml"), before, "a refused edit writes no byte");
}

#[test]
fn list_reports_the_declared_gates_in_declaration_order() {
    let guard = workspace("gate-list-order", THREE);
    let fixture = guard.fixture();
    let before = fixture.read("cutver.toml");

    let output = cutver(fixture, &["gate", "list"]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert_eq!(stderr_of(&output), "");
    let text = stdout_of(&output);
    let lint = text.find("lint").expect("lint is reported");
    let smoke = text.find("smoke").expect("smoke is reported");
    let e2e = text.find("e2e").expect("e2e is reported");
    assert!(
        lint < smoke && smoke < e2e,
        "declaration order, not alphabetical order: {text}"
    );
    assert!(
        !text.to_lowercase().contains("attested"),
        "without --commit a declaration is reported, never an attestation: {text}"
    );
    assert_eq!(fixture.read("cutver.toml"), before, "list writes nothing");
}

#[test]
fn list_reports_whether_each_gate_has_an_attestation_when_a_commit_is_named() {
    let guard = workspace(
        "gate-list-attested",
        "[gates]\ndir = \".cutver/attestations\"\nrequire = [\"lint\", \"smoke\"]\n",
    );
    let fixture = guard.fixture();

    let recorded = cutver(
        fixture,
        &["gate", "attest", "smoke", "--commit", SHA, "--conclusion", "success"],
    );
    assert_eq!(recorded.status.code(), Some(0), "attest: {}", stderr_of(&recorded));

    let output = cutver(fixture, &["gate", "list", "--commit", SHA]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let text = stdout_of(&output);
    let smoke_line = text
        .lines()
        .find(|line| line.contains("smoke"))
        .unwrap_or_else(|| panic!("smoke is reported: {text}"));
    let lint_line = text
        .lines()
        .find(|line| line.contains("lint"))
        .unwrap_or_else(|| panic!("lint is reported: {text}"));
    assert!(
        smoke_line.contains("success"),
        "an attested gate reports its conclusion: {smoke_line:?}"
    );
    assert!(
        lint_line.contains("no attestation"),
        "an unattested gate says so instead of staying silent: {lint_line:?}"
    );

    let machine = cutver(fixture, &["gate", "list", "--commit", SHA, "--json"]);
    assert_eq!(machine.status.code(), Some(0), "stderr: {}", stderr_of(&machine));
    let parsed: Value = serde_json::from_str(stdout_of(&machine).trim()).expect("one object");
    assert_eq!(
        parsed["commit"], SHA,
        "the commit it answered for is part of the answer"
    );
    assert_eq!(parsed["gates"][0]["name"], "lint");
    assert_eq!(parsed["gates"][0]["attested"], false);
    assert_eq!(parsed["gates"][1]["name"], "smoke");
    assert_eq!(parsed["gates"][1]["attested"], true);
}
