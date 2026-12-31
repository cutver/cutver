//! End-to-end tests for ADR-0017 Phase 1 workspace graph and deterministic read-only guards.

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

fn git(root: &Path, args: &[&str]) {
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

fn write_cargo_config(root: &Path) {
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/core/Cargo.toml"
kind = "cargo-package"
versioning = "independent"

[changelog]
path = "CHANGELOG.md"
"#,
    );
}

#[test]
fn valid_cargo_workspace_with_matching_lockfile_passes_doctor_and_plan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write_cargo_config(root);
    write(
        root,
        "Cargo.toml",
        r#"[package]
name = "app"
version = "2.0.0"

[workspace]
members = ["crates/core"]

[dependencies]
core = { version = "0.9.0", path = "crates/core" }
"#,
    );
    write(
        root,
        "crates/core/Cargo.toml",
        r#"[package]
name = "core"
version = "0.9.0"
"#,
    );
    write(
        root,
        "Cargo.lock",
        r#"version = 4

[[package]]
name = "app"
version = "2.0.0"

[[package]]
name = "core"
version = "0.9.0"
"#,
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let doctor = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doctor.status.code(), Some(0), "stderr: {}", stderr(&doctor));
    let json: serde_json::Value = serde_json::from_str(&stdout(&doctor)).unwrap();
    assert_eq!(json["ok"], true);
    assert!(json.get("workspace_drift").is_none(), "{json}");

    let plan = run_cutver(root, &["release", "plan", "patch", "--json"]);
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", stderr(&plan));
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert_eq!(plan_json["blockers"], serde_json::json!([]));
}

#[test]
fn constraint_mismatch_fails_doctor_reports_plan_blocker_and_blocks_bump() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write_cargo_config(root);
    let root_manifest = r#"[package]
name = "app"
version = "2.0.0"

[workspace]
members = ["crates/core"]

[dependencies]
core = { version = "0.8.0", path = "crates/core" }
"#;
    write(root, "Cargo.toml", root_manifest);
    write(
        root,
        "crates/core/Cargo.toml",
        r#"[package]
name = "core"
version = "0.9.0"
"#,
    );
    write(
        root,
        "Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"2.0.0\"\n\n[[package]]\nname = \"core\"\nversion = \"0.9.0\"\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let doctor_json = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doctor_json.status.code(), Some(2), "stderr: {}", stderr(&doctor_json));
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&doctor_json)).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(
        parsed["workspace_drift"]["constraint_mismatches"][0]["to"], "core",
        "{parsed}"
    );

    let doctor_human = run_cutver(root, &["doctor"]);
    assert_eq!(doctor_human.status.code(), Some(2));
    assert!(stderr(&doctor_human).contains("Workspace graph drift detected:"));

    let plan = run_cutver(root, &["release", "plan", "patch", "--json"]);
    assert_eq!(plan.status.code(), Some(0));
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert!(
        plan_json["blockers"]
            .as_array()
            .is_some_and(|b| b.iter().any(|v| v.as_str().unwrap_or("").contains("requires '0.8.0'"))),
        "{plan_json}"
    );

    let bump = run_cutver(root, &["release", "bump", "patch"]);
    assert_ne!(bump.status.code(), Some(0));
    assert_eq!(fs::read_to_string(root.join("Cargo.toml")).unwrap(), root_manifest);
}

#[test]
fn normal_dependency_cycle_fails_doctor_plan_and_bump() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "crates/a/Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/b/Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"
"#,
    );
    write(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n\n[dependencies]\nb = { version = \"1.0.0\", path = \"../b\" }\n",
    );
    write(
        root,
        "crates/b/Cargo.toml",
        "[package]\nname = \"b\"\nversion = \"1.0.0\"\n\n[build-dependencies]\na = { version = \"1.0.0\", path = \"../a\" }\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let doctor = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doctor.status.code(), Some(2));
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&doctor)).unwrap();
    assert_eq!(
        parsed["workspace_drift"]["blocking_cycles"][0]["nodes"],
        serde_json::json!(["a", "b"])
    );

    let plan = run_cutver(root, &["release", "plan", "patch", "--json"]);
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert!(
        plan_json["blockers"]
            .as_array()
            .is_some_and(|b| b.iter().any(|v| v.as_str().unwrap_or("").contains("cycle detected"))),
        "{plan_json}"
    );

    let bump = run_cutver(root, &["release", "bump", "patch"]);
    assert_ne!(bump.status.code(), Some(0));
}

#[test]
fn dev_only_cycle_warns_without_blocking() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "crates/a/Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/b/Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"
"#,
    );
    write(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n\n[dependencies]\nb = { version = \"1.0.0\", path = \"../b\" }\n",
    );
    write(
        root,
        "crates/b/Cargo.toml",
        "[package]\nname = \"b\"\nversion = \"1.0.0\"\n\n[dev-dependencies]\na = { version = \"1.0.0\", path = \"../a\" }\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let doctor = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doctor.status.code(), Some(0), "stderr: {}", stderr(&doctor));
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&doctor)).unwrap();
    assert_eq!(parsed["ok"], true);
    assert!(parsed.get("workspace_drift").is_none());
    assert!(
        parsed["warnings"].as_array().is_some_and(|w| w
            .iter()
            .any(|v| v.as_str().unwrap_or("").contains("dev dependency cycle"))),
        "{parsed}"
    );

    let doctor_human = run_cutver(root, &["doctor"]);
    assert_eq!(doctor_human.status.code(), Some(0));
    assert!(stderr(&doctor_human).contains("warning: dev dependency cycle detected: a -> b -> a"));

    let plan = run_cutver(root, &["release", "plan", "patch", "--json"]);
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert_eq!(plan_json["blockers"], serde_json::json!([]));
}

#[test]
fn stale_cargo_lock_fails_doctor_plan_and_bump() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write_cargo_config(root);
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"2.0.0\"\n\n[workspace]\nmembers = [\"crates/core\"]\n",
    );
    write(
        root,
        "crates/core/Cargo.toml",
        "[package]\nname = \"core\"\nversion = \"0.9.0\"\n",
    );
    write(
        root,
        "Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"1.9.0\"\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let doctor = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doctor.status.code(), Some(2));
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&doctor)).unwrap();
    assert_eq!(
        parsed["workspace_drift"]["lockfile_mismatches"]
            .as_array()
            .map(Vec::len),
        Some(2),
        "{parsed}"
    );

    let plan = run_cutver(root, &["release", "plan", "patch", "--json"]);
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert!(
        plan_json["blockers"]
            .as_array()
            .is_some_and(|b| b.iter().any(|v| v.as_str().unwrap_or("").contains("Cargo.lock"))),
        "{plan_json}"
    );

    let bump = run_cutver(root, &["release", "bump", "patch"]);
    assert_ne!(bump.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn non_cargo_manifest_plugin_feeds_the_same_workspace_graph_guards() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);

    let script = r#"#!/bin/sh
INPUT=$(cat)
case "$INPUT" in
  *'"operation":"read_lockfile"'*)
    echo '{"entries":[{"package":"web","version":"1.0.0","local":true},{"package":"ui","version":"0.8.0","local":true}]}'
    ;;
  *'"operation":"read_dependencies"'*'"path":'*'packages/web/pkg.custom'*)
    echo '{"package_id":"web","dependencies":[{"name":"ui","requirement":"^0.8.0","kind":"normal","optional":false}]}'
    ;;
  *'"operation":"read_dependencies"'*'"path":'*'packages/ui/pkg.custom'*)
    echo '{"package_id":"ui","dependencies":[{"name":"web","requirement":"^1.0.0","kind":"normal","optional":false}]}'
    ;;
  *'"operation":"read"'*'"path":'*'packages/web/pkg.custom'*)
    echo '{"version":"1.0.0"}'
    ;;
  *'"operation":"read"'*'"path":'*'packages/ui/pkg.custom'*)
    echo '{"version":"0.9.0"}'
    ;;
  *)
    echo '{"error":"unexpected invocation"}'
    exit 1
    ;;
esac
"#;
    let plugin_path = root.join("custom_adapter.sh");
    write(root, "custom_adapter.sh", script);
    let mut perms = fs::metadata(&plugin_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&plugin_path, perms).unwrap();

    write(root, "packages/web/pkg.custom", "1.0.0\n");
    write(root, "packages/ui/pkg.custom", "0.9.0\n");
    write(root, "custom.lock", "lock\n");
    write(root, "CHANGELOG.md", "# Changelog\n");
    write(
        root,
        "cutver.toml",
        &format!(
            r#"
[[manifest]]
path = "packages/web/pkg.custom"
kind = "plugin"
primary = true

[[manifest]]
path = "packages/ui/pkg.custom"
kind = "plugin"
versioning = "independent"

[changelog]
path = "CHANGELOG.md"

[plugins.custom]
runtime = "process"
command = "{}"
capabilities = ["manifest.v1"]
operations = ["read", "write", "read_dependencies", "read_lockfile"]
lockfiles = ["custom.lock"]
manifest_match = ["**/packages/*/pkg.custom"]
"#,
            plugin_path.to_string_lossy().replace('\\', "/")
        ),
    );
    commit_all(root, "chore: init");

    let doctor = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doctor.status.code(), Some(2), "stderr: {}", stderr(&doctor));
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&doctor)).unwrap();
    let drift = &parsed["workspace_drift"];
    assert_eq!(drift["constraint_mismatches"].as_array().map(Vec::len), Some(1));
    assert_eq!(drift["blocking_cycles"].as_array().map(Vec::len), Some(1));
    assert_eq!(drift["lockfile_mismatches"].as_array().map(Vec::len), Some(1));
}
