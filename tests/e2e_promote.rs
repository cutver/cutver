//! End-to-end tests for custom prerelease channels and `cutver release promote` (ADR-0012).

mod common;

use common::cutver_command;
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn git_cmd(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_repo(version: &str) -> TempDir {
    let dir = TempDir::new().expect("create temp dir");
    let pkg = format!("{{\n  \"name\": \"demo\",\n  \"version\": \"{version}\"\n}}\n");
    std::fs::write(dir.path().join("package.json"), pkg).expect("write package.json");
    std::fs::write(
        dir.path().join("CHANGELOG.md"),
        format!("# Changelog\n\n## [v{version}] - 2026-01-01\n\n### Features\n\n- Initial\n"),
    )
    .expect("write CHANGELOG.md");
    std::fs::write(
        dir.path().join("cutver.toml"),
        "[[manifest]]\npath = \"package.json\"\nkind = \"json\"\nfield = \"version\"\nprimary = true\n\n[changelog]\npath = \"CHANGELOG.md\"\n\n[git]\ntag_prefix = \"v\"\nrequire_clean_tree = true\n",
    )
    .expect("write cutver.toml");
    git_cmd(dir.path(), &["init", "-q", "-b", "main"]);
    git_cmd(dir.path(), &["config", "user.email", "test@example.com"]);
    git_cmd(dir.path(), &["config", "user.name", "Test"]);
    git_cmd(dir.path(), &["add", "."]);
    git_cmd(dir.path(), &["commit", "-q", "-m", "chore: initial"]);
    git_cmd(dir.path(), &["tag", "-a", &format!("v{version}"), "-m", version]);
    dir
}

fn commit_change(dir: &Path, msg: &str) {
    let path = dir.join("note.txt");
    let prev = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::write(&path, format!("{prev}{msg}\n")).expect("write note.txt");
    git_cmd(dir, &["add", "note.txt"]);
    git_cmd(dir, &["commit", "-q", "-m", msg]);
}

#[test]
fn custom_channels_cut_and_promote_to_rc_and_stable() {
    let dir = init_repo("0.1.0");
    commit_change(
        dir.path(),
        "feat: add canary work\n\nNO-BREAKING-CHANGE: additive canary feature",
    );

    let out = cutver_command(dir.path())
        .args(["release", "bump", "minor", "--channel", "canary", "--json"])
        .output()
        .expect("run bump canary");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let json: Value = serde_json::from_slice(&out.stdout).expect("parse json");
    assert_eq!(json["version"], "0.2.0-canary.1");
    assert_eq!(json["tag"], "v0.2.0-canary.1");

    let out = cutver_command(dir.path())
        .args(["release", "promote", "rc", "--json"])
        .output()
        .expect("run promote rc");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let json: Value = serde_json::from_slice(&out.stdout).expect("parse json");
    assert_eq!(json["version"], "0.2.0-rc.1");
    assert_eq!(json["tag"], "v0.2.0-rc.1");

    let out = cutver_command(dir.path())
        .args(["release", "promote", "--json"])
        .output()
        .expect("run promote stable");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let json: Value = serde_json::from_slice(&out.stdout).expect("parse json");
    assert_eq!(json["version"], "0.2.0");
    assert_eq!(json["tag"], "v0.2.0");
}

#[test]
fn invalid_channels_are_rejected_by_cli() {
    let dir = init_repo("0.1.0");
    for invalid in ["Alpha", "123", "a.b", "-dev", "dev-"] {
        let out = cutver_command(dir.path())
            .args(["release", "plan", "--channel", invalid])
            .output()
            .expect("run plan invalid");
        assert!(
            !out.status.success(),
            "expected invalid channel '{invalid}' to be rejected"
        );
    }
}

#[test]
fn promote_on_stable_version_fails_closed_with_promote_code() {
    let dir = init_repo("1.0.0");
    let out = cutver_command(dir.path())
        .args(["release", "promote", "--json"])
        .output()
        .expect("run promote on stable");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "stdout must stay empty on failure");
    let err: Value = serde_json::from_slice(&out.stderr).expect("parse stderr json");
    assert_eq!(err["error"]["code"], "promote");
    let pkg = std::fs::read_to_string(dir.path().join("package.json")).unwrap();
    assert!(pkg.contains("\"1.0.0\""));
}

#[test]
fn promote_and_bump_reject_semver_downgrades() {
    let dir = init_repo("0.2.0-rc.1");

    let out = cutver_command(dir.path())
        .args(["release", "promote", "alpha", "--json"])
        .output()
        .expect("run promote downgrade");
    assert_eq!(out.status.code(), Some(1));
    let err: Value = serde_json::from_slice(&out.stderr).expect("parse stderr json");
    assert_eq!(err["error"]["code"], "promote");

    let out = cutver_command(dir.path())
        .args(["release", "bump", "--channel", "alpha", "--json"])
        .output()
        .expect("run bump downgrade");
    assert_eq!(out.status.code(), Some(1));
    let err: Value = serde_json::from_slice(&out.stderr).expect("parse stderr json");
    assert_eq!(err["error"]["code"], "bump");

    let dev_dir = init_repo("0.2.0-dev.1");
    let out = cutver_command(dev_dir.path())
        .args(["release", "promote", "alpha", "--json"])
        .output()
        .expect("run dev -> alpha downgrade");
    assert_eq!(out.status.code(), Some(1));
    let err: Value = serde_json::from_slice(&out.stderr).expect("parse stderr json");
    assert_eq!(err["error"]["code"], "promote");
}

#[test]
fn promote_supports_defer_publish_no_push_and_rejects_bare_no_push() {
    let dir = init_repo("0.2.0-dev.1");

    let out = cutver_command(dir.path())
        .args(["release", "promote", "--no-push", "--json"])
        .output()
        .expect("run bare no-push");
    assert_eq!(out.status.code(), Some(1));
    let err: Value = serde_json::from_slice(&out.stderr).expect("parse stderr json");
    assert_eq!(err["error"]["code"], "promote");

    let out = cutver_command(dir.path())
        .args(["release", "promote", "--defer-publish", "--no-push", "--json"])
        .output()
        .expect("run defer no-push");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let json: Value = serde_json::from_slice(&out.stdout).expect("parse json");
    assert_eq!(json["version"], "0.2.0");
    assert_eq!(json["deferred"], true);
    assert_eq!(json["released"], true);
}
