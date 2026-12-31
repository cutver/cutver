//! Integration tests for Wave 4 CLI nouns and verbs (ADR-0018, ADR-0023).

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cutver")
}

fn run_git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .expect("git must be installed");
    assert!(status.success(), "git {args:?} failed with {status}");
}

fn write_file(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn cutver_json(dir: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(bin())
        .current_dir(dir)
        .env_remove("GITHUB_ACTIONS")
        .args(args)
        .output()
        .expect("run cutver");
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!(
            "expected JSON stdout for {args:?} (exit {code}): {e}\nstdout:\n{stdout}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (code, parsed)
}

fn setup_workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run_git(root, &["init", "-b", "main", "-q"]);
    run_git(root, &["config", "user.name", "Alice"]);
    run_git(root, &["config", "user.email", "alice@example.com"]);
    run_git(root, &["remote", "add", "origin", "https://github.com/cutver/demo.git"]);

    write_file(
        root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/a\", \"crates/b\"]\n",
    );
    write_file(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"pkg-a\"\nversion = \"1.0.0\"\n",
    );
    write_file(
        root,
        "crates/b/Cargo.toml",
        "[package]\nname = \"pkg-b\"\nversion = \"1.0.0\"\n\n[dependencies]\npkg-a = { version = \"1.0.0\", path = \"../a\" }\n",
    );
    write_file(
        root,
        "cutver.toml",
        "[[manifest]]\npath = \"crates/a/Cargo.toml\"\nkind = \"cargo-package\"\nprimary = true\npackage = \"pkg-a\"\n\n[[manifest]]\npath = \"crates/b/Cargo.toml\"\nkind = \"cargo-package\"\npackage = \"pkg-b\"\n\n[git]\ntag_prefix = \"v\"\nrequire_clean_tree = true\n",
    );
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "chore: initial workspace", "-q"]);
    run_git(root, &["tag", "-a", "v1.0.0", "-m", "Release 1.0.0"]);

    write_file(root, "crates/a/lib.rs", "pub fn hello() {}\n");
    run_git(root, &["add", "crates/a/lib.rs"]);
    run_git(root, &["commit", "-m", "feat(a): add hello", "-q"]);

    dir
}

#[test]
fn workspace_list_graph_and_affected_json_work() {
    let dir = setup_workspace();
    let root = dir.path();

    let (code, list) = cutver_json(root, &["workspace", "list", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(list["members"].as_array().unwrap().len(), 2);

    let (code, graph) = cutver_json(root, &["workspace", "graph", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(graph["edges"].as_array().unwrap().len(), 1);
    assert_eq!(graph["edges"][0]["from"], "pkg-b");
    assert_eq!(graph["edges"][0]["to"], "pkg-a");

    let (code, affected) = cutver_json(root, &["workspace", "affected", "--from", "v1.0.0", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(affected["directly_affected"], serde_json::json!(["pkg-a"]));
    assert_eq!(affected["affected"], serde_json::json!(["pkg-a", "pkg-b"]));
}

#[test]
fn manifest_list_check_set_and_doctor_fix_work_transactionally() {
    let dir = setup_workspace();
    let root = dir.path();

    let (code, list) = cutver_json(root, &["manifest", "list", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(list["manifests"].as_array().unwrap().len(), 2);

    let (code, dry) = cutver_json(root, &["manifest", "set", "1.2.0", "--dry-run", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(dry["dry_run"], true);
    assert!(
        fs::read_to_string(root.join("crates/a/Cargo.toml"))
            .unwrap()
            .contains("1.0.0")
    );

    // Create lockstep drift on pkg-b via explicit --path, then repair with doctor --fix.
    let (code, applied) = cutver_json(
        root,
        &["manifest", "set", "1.2.0", "--path", "crates/a/Cargo.toml", "--json"],
    );
    assert_eq!(code, 0);
    assert_eq!(applied["changed"].as_array().unwrap().len(), 1);

    let (code, check) = cutver_json(root, &["manifest", "check", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(check["ok"], false);

    let (code, fix_dry) = cutver_json(root, &["doctor", "--fix", "--dry-run", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(fix_dry["fixes"]["fixed"].as_array().unwrap().len(), 1);
    assert!(
        fs::read_to_string(root.join("crates/b/Cargo.toml"))
            .unwrap()
            .contains("1.0.0")
    );

    let (code, fix_real) = cutver_json(root, &["doctor", "--fix", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(fix_real["fixes"]["unfixed_count"], 0);
    assert!(
        fs::read_to_string(root.join("crates/b/Cargo.toml"))
            .unwrap()
            .contains("1.2.0")
    );
}

#[test]
fn doctor_dry_run_without_fix_fails_closed() {
    let dir = setup_workspace();
    let out = Command::new(bin())
        .current_dir(dir.path())
        .env_remove("GITHUB_ACTIONS")
        .args(["doctor", "--dry-run"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn release_status_commits_rollback_config_and_repo_info_work() {
    let dir = setup_workspace();
    let root = dir.path();

    let (code, status) = cutver_json(root, &["release", "status", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(status["version"], "1.0.0");
    assert_eq!(status["branch"], "main");
    assert_eq!(status["commits_since_tag"], 1);

    let (code, commits) = cutver_json(root, &["release", "commits", "--from", "v1.0.0", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(commits["commits"][0]["kind"], "feat");
    assert_eq!(commits["commits"][0]["scope"], "a");

    let (code, cfg_show) = cutver_json(root, &["config", "show", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(cfg_show["manifest_count"], 2);

    let (code, cfg_val) = cutver_json(root, &["config", "validate", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(cfg_val["ok"], true);

    let (code, info) = cutver_json(root, &["repo", "info", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(info["branch"], "main");
    assert_eq!(info["has_origin"], true);

    // Local-only rollback dry-run and execution against a reachable local bare remote.
    let remote = tempfile::tempdir().unwrap();
    run_git(remote.path(), &["init", "--bare", "-q"]);
    run_git(root, &["remote", "set-url", "origin", remote.path().to_str().unwrap()]);
    run_git(root, &["tag", "-a", "v1.0.1", "-m", "local tag"]);
    let (code, rb_dry) = cutver_json(root, &["release", "rollback", "--tag", "v1.0.1", "--dry-run", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(rb_dry["dry_run"], true);

    let (code, rb) = cutver_json(root, &["release", "rollback", "--tag", "v1.0.1", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(rb["tag_deleted"], "v1.0.1");
}

#[test]
fn release_rollback_refuses_pushed_commit() {
    let remote = tempfile::tempdir().unwrap();
    run_git(remote.path(), &["init", "--bare", "-q"]);
    let dir = setup_workspace();
    let root = dir.path();
    run_git(root, &["remote", "set-url", "origin", remote.path().to_str().unwrap()]);
    run_git(root, &["push", "-u", "origin", "main", "-q"]);

    let out = Command::new(bin())
        .current_dir(root)
        .args(["release", "rollback", "--json", "--no-ci"])
        .output()
        .expect("run cutver");
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    let err: Value = serde_json::from_str(stderr.trim())
        .unwrap_or_else(|e| panic!("JSON error envelope on stderr: {e}\nstderr:\n{stderr}"));
    assert!(err["error"]["message"].as_str().unwrap().contains("remote branch"));
}
