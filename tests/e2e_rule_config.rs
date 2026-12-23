//! A0 config-table rules: the closed key sets no existing suite reached, plus the `[preflight]` table
//! that is open by design. Each test asserts the whole observable effect: exit 1, the one-line
//! envelope with a `config` code naming the table and the key, and a workspace that stays untouched.

mod common;

use common::*;

const BASE_TOML: &str = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#;

fn assert_unknown_key_rejected(name: &str, table: &str, snippet: &str) {
    let fixture = Fixture::new(name);
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("cutver.toml", &format!("{BASE_TOML}\n{snippet}\n"));
    let config_before = fixture.read("cutver.toml");

    let output = cutver_command(&fixture.dir)
        .args(["release", "plan", "--json"])
        .output()
        .expect("failed to execute the cutver binary");

    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "a rejected config prints nothing on stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(stderr.lines().count(), 1, "the failure is one line: {stderr:?}");
    let parsed: serde_json::Value = serde_json::from_str(stderr.trim())
        .unwrap_or_else(|err| panic!("stderr must be one JSON object: {stderr:?}: {err}"));
    assert_eq!(parsed["schemaVersion"], 1, "{stderr}");
    assert_eq!(parsed["error"]["code"], "config", "{stderr}");
    let message = parsed["error"]["message"].as_str().expect("the message is a string");
    assert!(message.contains("bogus_key"), "the rejection names the key: {message}");
    assert!(
        message.contains(table),
        "the rejection names the table {table}: {message}"
    );
    assert_eq!(
        fixture.read("cutver.toml"),
        config_before,
        "a rejected config leaves itself untouched"
    );
    assert!(
        fixture.read("package.json").contains("1.2.3"),
        "a rejected config writes nothing"
    );
    assert_eq!(
        std::fs::read_dir(&fixture.dir).expect("fixture readable").count(),
        2,
        "no extra file"
    );
}

#[test]
fn the_git_table_rejects_an_unknown_key_without_writing() {
    assert_unknown_key_rejected("rule-git", "git", "[git]\nbogus_key = true");
}

#[test]
fn the_hooks_table_rejects_an_unknown_key_without_writing() {
    assert_unknown_key_rejected("rule-hooks", "hooks", "[hooks]\nbogus_key = true");
}

#[test]
fn the_publish_table_rejects_an_unknown_key_without_writing() {
    assert_unknown_key_rejected("rule-publish", "publish", "[publish]\nbogus_key = true");
}

#[test]
fn the_artifact_table_rejects_an_unknown_key_without_writing() {
    assert_unknown_key_rejected(
        "rule-artifact",
        "artifact",
        "[[artifact]]\nglob = \"package.json\"\nbogus_key = true",
    );
}

#[test]
fn the_preflight_table_accepts_any_step_name() {
    let fixture = Fixture::new("rule-preflight");
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            "{BASE_TOML}\n[changelog]\npath = \"CHANGELOG.md\"\nentry_template = \"Maintenance and updates.\"\n\n[preflight]\nany_custom_step = \"echo ok\"\n"
        ),
    );
    init_git_repo(&fixture);
    initial_commit(&fixture);

    let output = cutver_command(&fixture.dir)
        .args(["release", "plan", "--json"])
        .output()
        .expect("failed to execute the cutver binary");

    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        output.status.success(),
        "an arbitrary preflight step name is accepted: {stderr}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|err| panic!("stdout must be one JSON object: {stdout:?}: {err}"));
    assert_eq!(parsed["schemaVersion"], 1, "{stdout}");
    assert!(
        stdout.contains("any_custom_step"),
        "the plan lists the step by its custom name: {stdout}"
    );
}
