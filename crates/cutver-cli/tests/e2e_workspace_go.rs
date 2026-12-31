//! End-to-end tests for Go (`go.mod`, `kind = "go-module"`) workspaces (ADR-0017).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cutver")
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "commit.gpgSign=false",
            "-c",
            "tag.gpgSign=false",
            "-c",
            "tag.forceSignAnnotated=false",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn init_repo(root: &Path) {
    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.email", "test@example.com"]);
    git(root, &["config", "user.name", "Test User"]);
}

fn commit_all(root: &Path, msg: &str) {
    git(root, &["add", "."]);
    git(root, &["commit", "-m", msg]);
}

fn run_cutver(root: &Path, args: &[&str]) -> Output {
    Command::new(bin()).args(args).current_dir(root).output().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn setup_go_workspace(root: &Path, require_ver: &str) {
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"
release_units = "independent"
tag_template = "{package}/{tag_prefix}{version}"

[[manifest]]
path = "core/go.mod"
kind = "go-module"
package = "core"
primary = true
changelog = "core/CHANGELOG.md"

[[manifest]]
path = "app/go.mod"
kind = "go-module"
package = "app"
changelog = "app/CHANGELOG.md"

[changelog]
path = "CHANGELOG.md"

[git]
tag_prefix = "v"
floating_major_tag = false

[publish]
push = false
"#,
    );
    write(root, "core/go.mod", "module github.com/acme/repo/core\n\ngo 1.23\n");
    write(root, "core/core.go", "package core\n\nconst Version = 1\n");
    write(root, "core/CHANGELOG.md", "# Core Changelog\n");
    write(
        root,
        "app/go.mod",
        &format!(
            "module github.com/acme/repo/app\n\ngo 1.23\n\nrequire (\n\tgithub.com/acme/repo/core {require_ver} // indirect\n)\n"
        ),
    );
    write(root, "app/app.go", "package app\n");
    write(root, "app/CHANGELOG.md", "# App Changelog\n");
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init go workspace");
    git(root, &["tag", "-a", "core/v0.1.0", "-m", "core/v0.1.0"]);
    git(root, &["tag", "-a", "app/v1.0.0", "-m", "app/v1.0.0"]);
}

#[test]
fn go_workspace_validates_constraints_and_cycles_in_doctor() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup_go_workspace(root, "v0.0.9");

    let mismatch = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(mismatch.status.code(), Some(2), "stderr: {}", stderr(&mismatch));
    let json: serde_json::Value = serde_json::from_str(&stdout(&mismatch)).unwrap();
    assert_eq!(
        json["workspace_drift"]["constraint_mismatches"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );

    // Fix constraint and introduce a blocking cycle.
    write(
        root,
        "app/go.mod",
        "module github.com/acme/repo/app\n\ngo 1.23\n\nrequire (\n\tgithub.com/acme/repo/core v0.1.0\n)\n",
    );
    write(
        root,
        "core/go.mod",
        "module github.com/acme/repo/core\n\ngo 1.23\n\nrequire github.com/acme/repo/app v1.0.0\n",
    );
    let cycle = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(cycle.status.code(), Some(2), "stderr: {}", stderr(&cycle));
    let cycle_json: serde_json::Value = serde_json::from_str(&stdout(&cycle)).unwrap();
    assert_eq!(
        cycle_json["workspace_drift"]["blocking_cycles"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn go_independent_bump_cascades_require_preserves_comments_and_publishes_deferred_tag() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup_go_workspace(root, "v0.1.0");

    let ok_doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(ok_doc.status.code(), Some(0), "stderr: {}", stderr(&ok_doc));

    write(root, "core/core.go", "package core\n\nconst Version = 2\n");
    commit_all(root, "feat(core): bump core api\n\nNO-BREAKING-CHANGE: additive");

    let plan = run_cutver(root, &["release", "plan", "minor", "--package", "core", "--json"]);
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", stderr(&plan));
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert_eq!(plan_json["tag"], "core/v0.2.0");

    let bump = run_cutver(
        root,
        &[
            "release",
            "bump",
            "minor",
            "--package",
            "core",
            "--defer-publish",
            "--no-push",
        ],
    );
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));

    let app_mod = fs::read_to_string(root.join("app/go.mod")).unwrap();
    assert!(
        app_mod.contains("\tgithub.com/acme/repo/core v0.2.0 // indirect"),
        "{app_mod}"
    );
    let head = git(root, &["rev-parse", "HEAD"]);

    let publish = run_cutver(
        root,
        &[
            "release",
            "publish",
            "--package",
            "core",
            "--tag",
            "core/v0.2.0",
            "--commit",
            &head,
            "--json",
        ],
    );
    assert_eq!(publish.status.code(), Some(0), "stderr: {}", stderr(&publish));
    let tags = git(root, &["tag", "-l"]);
    assert!(tags.lines().any(|t| t == "core/v0.2.0"), "{tags}");
}

#[test]
fn go_cascade_rolls_back_atomically_when_post_bump_hook_fails() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup_go_workspace(root, "v0.1.0");
    let before_app = fs::read_to_string(root.join("app/go.mod")).unwrap();
    let toml = fs::read_to_string(root.join("cutver.toml")).unwrap();
    write(
        root,
        "cutver.toml",
        &format!("{toml}\n[hooks]\npost_bump = \"exit 1\"\n"),
    );
    commit_all(root, "chore: add failing hook");

    let bump = run_cutver(root, &["release", "bump", "patch", "--package", "core"]);
    assert_ne!(bump.status.code(), Some(0));
    let after_app = fs::read_to_string(root.join("app/go.mod")).unwrap();
    assert_eq!(before_app, after_app);
}
