//! Machine-channel stdio isolation (`#324` T2 / S7).
//!
//! In a `--json` invocation no child process may inherit `cutver`'s stdout: chatty `[preflight]`
//! steps, `[hooks]` commands, `[publish] commands` and `git` subprocesses must route their stdout
//! to stderr so stdout carries strictly one compact JSON object.
//!
//! Likewise, `cutver release publish --json` refuses `--notes-file -` before reading stdin so a
//! machine caller (such as an MCP server over stdio) can never have its protocol stream consumed
//! as release notes; non-JSON `publish --notes-file -` keeps streaming notes from stdin unchanged.

mod common;

use std::io::Write;
use std::process::{Output, Stdio};

use common::*;
use serde_json::Value;

const CHATTY_BUMP_TOML: &str = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"

[git]
tag_prefix = "v"
require_clean_tree = true

[preflight]
noisy = "echo NOISY_PREFLIGHT_TOKEN"

[hooks]
pre_bump = "echo NOISY_PRE_HOOK_TOKEN"
post_bump = "echo NOISY_POST_HOOK_TOKEN"

[publish]
push = false
commands = ["echo NOISY_PUBLISH_TOKEN"]
"#;

fn repo_with_toml(name: &str, toml: &str) -> FixtureGuard {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write("cutver.toml", toml);
    init_git_repo(fixture);
    run_git_ok(&fixture.dir, &["checkout", "-B", "main"]);
    initial_commit(fixture);
    guard
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn head_sha(fixture: &Fixture) -> String {
    let out = run_git(&fixture.dir, &["rev-parse", "HEAD"]);
    assert!(out.status.success(), "git rev-parse HEAD failed");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn bump_json_redirects_chatty_preflight_hooks_and_git_away_from_stdout() {
    let guard = repo_with_toml("t2-chatty-bump-json", CHATTY_BUMP_TOML);
    let fixture = guard.fixture();

    let out = cutver_command(&fixture.dir)
        .args(["release", "bump", "minor", "--defer-publish", "--json"])
        .output()
        .expect("failed to execute cutver");

    let stdout = stdout_of(&out);
    let stderr = stderr_of(&out);
    assert!(out.status.success(), "bump --json must succeed; stderr:\n{stderr}");
    assert_eq!(
        stdout.lines().count(),
        1,
        "stdout in --json mode must be strictly one JSON line, got:\n{stdout:?}"
    );
    let parsed: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|err| panic!("stdout must be valid JSON, got {stdout:?}: {err}"));
    assert_eq!(parsed["schemaVersion"], 1);
    assert_eq!(parsed["version"], "1.3.0");

    for leaked in [
        "NOISY_PREFLIGHT_TOKEN",
        "NOISY_PRE_HOOK_TOKEN",
        "NOISY_POST_HOOK_TOKEN",
        "[main ",
        "files changed",
    ] {
        assert!(
            !stdout.contains(leaked),
            "child output `{leaked}` must not appear on stdout in --json mode:\n{stdout}"
        );
    }
    for expected in [
        "NOISY_PREFLIGHT_TOKEN",
        "NOISY_PRE_HOOK_TOKEN",
        "NOISY_POST_HOOK_TOKEN",
        "[main ",
    ] {
        assert!(
            stderr.contains(expected),
            "child output `{expected}` should be routed to stderr rather than lost:\n{stderr}"
        );
    }
}

#[test]
fn publish_json_redirects_chatty_publish_command_away_from_stdout() {
    let guard = repo_with_toml("t2-chatty-publish-json", CHATTY_BUMP_TOML);
    let fixture = guard.fixture();

    let bump = cutver_command(&fixture.dir)
        .args(["release", "bump", "minor", "--defer-publish"])
        .output()
        .expect("failed to run prepare bump");
    assert!(bump.status.success(), "prepare bump failed:\n{}", stderr_of(&bump));

    let out = cutver_command(&fixture.dir)
        .args(["release", "publish", "--tag", "v1.3.0", "--json"])
        .output()
        .expect("failed to run publish --json");

    let stdout = stdout_of(&out);
    let stderr = stderr_of(&out);
    assert!(out.status.success(), "publish --json must succeed; stderr:\n{stderr}");
    assert_eq!(
        stdout.lines().count(),
        1,
        "stdout in publish --json mode must be strictly one JSON line, got:\n{stdout:?}"
    );
    let parsed: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|err| panic!("stdout must be valid JSON, got {stdout:?}: {err}"));
    assert_eq!(parsed["schemaVersion"], 1);
    assert_eq!(parsed["tag"], "v1.3.0");
    assert_eq!(parsed["publish_commands"][0]["exit_code"], 0);
    assert!(
        stderr.contains("NOISY_PUBLISH_TOKEN"),
        "publish command output should be routed to stderr:\n{stderr}"
    );
}

#[test]
fn publish_json_refuses_notes_file_stdin_before_touching_git() {
    let guard = repo_with_toml("t2-publish-json-notes-stdin", CHATTY_BUMP_TOML);
    let fixture = guard.fixture();

    let bump = cutver_command(&fixture.dir)
        .args(["release", "bump", "minor", "--defer-publish"])
        .output()
        .expect("failed to run prepare bump");
    assert!(bump.status.success(), "prepare bump failed:\n{}", stderr_of(&bump));
    let head = head_sha(fixture);

    let mut child = cutver_command(&fixture.dir)
        .args([
            "release",
            "publish",
            "--tag",
            "v1.3.0",
            "--commit",
            &head,
            "--notes-file",
            "-",
            "--json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn cutver");
    {
        let mut stdin = child.stdin.take().expect("piped stdin");
        let _ = stdin.write_all(b"Notes that must not be read under --json\n");
    }
    let out = child.wait_with_output().expect("failed to wait for cutver");

    let stdout = stdout_of(&out);
    let stderr = stderr_of(&out);
    assert_eq!(out.status.code(), Some(1), "stderr:\n{stderr}");
    assert!(
        stdout.is_empty(),
        "refused publish --json must write nothing to stdout, got: {stdout:?}"
    );
    assert_eq!(
        stderr.lines().count(),
        1,
        "refused publish --json must emit one JSON error envelope on stderr, got: {stderr:?}"
    );
    let envelope: Value = serde_json::from_str(stderr.trim())
        .unwrap_or_else(|err| panic!("stderr must be valid JSON envelope, got {stderr:?}: {err}"));
    assert_eq!(envelope["schemaVersion"], 1);
    assert_eq!(envelope["error"]["code"], "publish");
    assert_eq!(envelope["error"]["exitCode"], 1);
    let message = envelope["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("--notes-file -") && message.contains("--json"),
        "error message must name `--notes-file -` and `--json`: {message}"
    );
    assert!(
        !tag_exists(fixture, "v1.3.0"),
        "refused publish must not create the release tag"
    );
}

#[test]
fn publish_human_still_accepts_notes_file_stdin() {
    let guard = repo_with_toml("t2-publish-human-notes-stdin", CHATTY_BUMP_TOML);
    let fixture = guard.fixture();

    let bump = cutver_command(&fixture.dir)
        .args(["release", "bump", "minor", "--defer-publish"])
        .output()
        .expect("failed to run prepare bump");
    assert!(bump.status.success(), "prepare bump failed:\n{}", stderr_of(&bump));
    let head = head_sha(fixture);

    let mut child = cutver_command(&fixture.dir)
        .args([
            "release",
            "publish",
            "--tag",
            "v1.3.0",
            "--commit",
            &head,
            "--notes-file",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn cutver");
    {
        let mut stdin = child.stdin.take().expect("piped stdin");
        stdin
            .write_all(b"Human streamed release notes\n")
            .expect("failed to write notes");
    }
    let out = child.wait_with_output().expect("failed to wait for cutver");

    assert!(
        out.status.success(),
        "human publish --notes-file - must still succeed; stderr:\n{}",
        stderr_of(&out)
    );
    assert!(
        tag_exists(fixture, "v1.3.0"),
        "human publish must create the release tag"
    );
}
