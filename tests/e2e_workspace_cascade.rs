//! End-to-end tests for ADR-0017 Phase 2 ecosystem-agnostic atomic dependency cascade.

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

#[test]
fn heterogeneous_workspace_plan_and_bump_cascade_independent_dependent_preserving_comments() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);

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

[[manifest]]
path = "crates/app/Cargo.toml"
kind = "cargo-package"
versioning = "independent"

[changelog]
path = "CHANGELOG.md"
"#,
    );
    write(
        root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/core\", \"crates/app\"]\n\n[workspace.package]\nversion = \"1.0.0\" # shared root\nedition = \"2024\"\n",
    );
    write(
        root,
        "crates/core/Cargo.toml",
        "[package]\nname = \"core\"\nversion.workspace = true\nedition = \"2024\"\n",
    );
    write(
        root,
        "crates/app/Cargo.toml",
        concat!(
            "[package]\n",
            "name = \"app\"\n",
            "version = \"0.5.0\" # keep independent\n",
            "edition = \"2024\"\n\n",
            "[dependencies]\n",
            "core = { version = \"^1.0.0\", path = \"../core\" } # cascaded\n",
            "serde = \"1\" # untouched\n",
        ),
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let plan = run_cutver(root, &["release", "plan", "minor", "--json"]);
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", stderr(&plan));
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    let manifests = plan_json["manifests"].as_array().unwrap();
    assert!(
        manifests
            .iter()
            .any(|m| m["path"] == "Cargo.toml" && m["from"] == "1.0.0" && m["to"] == "1.1.0"),
        "{plan_json}"
    );
    assert!(
        manifests
            .iter()
            .any(|m| m["path"] == "crates/app/Cargo.toml" && m["from"] == "0.5.0" && m["to"] == "0.5.0"),
        "{plan_json}"
    );

    let bump = run_cutver(root, &["release", "bump", "minor"]);
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));

    let root_after = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(root_after.contains("version = \"1.1.0\" # shared root"), "{root_after}");

    let app_after = fs::read_to_string(root.join("crates/app/Cargo.toml")).unwrap();
    assert!(
        app_after.contains("version = \"0.5.0\" # keep independent"),
        "{app_after}"
    );
    assert!(
        app_after.contains("core = { version = \"^1.1.0\", path = \"../core\" } # cascaded"),
        "{app_after}"
    );
    assert!(app_after.contains("serde = \"1\" # untouched"), "{app_after}");
}

#[test]
fn dev_only_cycle_cascades_both_sides_cleanly() {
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
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n\n[dependencies]\nb = { version = \"=1.0.0\", path = \"../b\" }\n",
    );
    write(
        root,
        "crates/b/Cargo.toml",
        "[package]\nname = \"b\"\nversion = \"1.0.0\"\n\n[dev-dependencies]\na = { version = \"~1.0.0\", path = \"../a\" }\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let bump = run_cutver(root, &["release", "bump", "minor"]);
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));

    let a_after = fs::read_to_string(root.join("crates/a/Cargo.toml")).unwrap();
    let b_after = fs::read_to_string(root.join("crates/b/Cargo.toml")).unwrap();
    assert!(a_after.contains("version = \"1.1.0\"") && a_after.contains("version = \"=1.1.0\""));
    assert!(b_after.contains("version = \"1.1.0\"") && b_after.contains("version = \"~1.1.0\""));
}

#[test]
fn failing_post_bump_hook_rolls_back_bumped_and_cascaded_manifests_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);

    let core_original = "[package]\nname = \"core\"\nversion = \"1.0.0\" # core\n";
    let app_original = "[package]\nname = \"app\"\nversion = \"0.2.0\" # indep\n\n[dependencies]\ncore = { version = \"1.0.0\", path = \"../core\" }\n";

    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "crates/core/Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/app/Cargo.toml"
kind = "cargo-package"
versioning = "independent"

[changelog]
path = "CHANGELOG.md"

[hooks]
post_bump = "exit 1"
"#,
    );
    write(root, "crates/core/Cargo.toml", core_original);
    write(root, "crates/app/Cargo.toml", app_original);
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let bump = run_cutver(root, &["release", "bump", "minor"]);
    assert_ne!(bump.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(root.join("crates/core/Cargo.toml")).unwrap(),
        core_original
    );
    assert_eq!(
        fs::read_to_string(root.join("crates/app/Cargo.toml")).unwrap(),
        app_original
    );
}

#[test]
fn unsatisfied_compound_constraint_fails_closed_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);

    let core_original = "[package]\nname = \"core\"\nversion = \"1.0.0\"\n";
    let app_original = "[package]\nname = \"app\"\nversion = \"0.2.0\"\n\n[dependencies]\ncore = { version = \">=1.0.0, <2.0.0\", path = \"../core\" }\n";

    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "crates/core/Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/app/Cargo.toml"
kind = "cargo-package"
versioning = "independent"

[changelog]
path = "CHANGELOG.md"
"#,
    );
    write(root, "crates/core/Cargo.toml", core_original);
    write(root, "crates/app/Cargo.toml", app_original);
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    let bump = run_cutver(root, &["release", "bump", "major"]);
    assert_ne!(bump.status.code(), Some(0));
    assert!(stderr(&bump).contains(">=1.0.0, <2.0.0"), "stderr: {}", stderr(&bump));
    assert_eq!(
        fs::read_to_string(root.join("crates/core/Cargo.toml")).unwrap(),
        core_original
    );
    assert_eq!(
        fs::read_to_string(root.join("crates/app/Cargo.toml")).unwrap(),
        app_original
    );
}

#[cfg(unix)]
#[test]
fn non_cargo_manifest_plugin_receives_cascade_dependency_rewrite() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);

    let script = r#"#!/bin/sh
INPUT=$(cat)
case "$INPUT" in
  *'"operation":"write_dependency_requirement"'*)
    printf '%s\n' '{"content":"{\"name\":\"web\",\"version\":\"0.5.0\",\"deps\":{\"ui\":\"^1.1.0\"}}\n"}'
    ;;
  *'"operation":"read_dependencies"'*'"path":'*'packages/web/pkg.custom'*)
    echo '{"package_id":"web","dependencies":[{"name":"ui","requirement":"^1.0.0","kind":"normal","optional":false}]}'
    ;;
  *'"operation":"read_dependencies"'*'"path":'*'packages/ui/pkg.custom'*)
    echo '{"package_id":"ui","dependencies":[]}'
    ;;
  *'"operation":"write"'*'"path":'*'packages/ui/pkg.custom'*)
    printf '%s\n' '{"content":"{\"name\":\"ui\",\"version\":\"1.1.0\"}\n"}'
    ;;
  *'"operation":"read"'*'"path":'*'packages/web/pkg.custom'*)
    echo '{"version":"0.5.0"}'
    ;;
  *'"operation":"read"'*'"path":'*'packages/ui/pkg.custom'*)
    echo '{"version":"1.0.0"}'
    ;;
  *)
    echo '{"error":"unexpected invocation"}'
    exit 1
    ;;
esac
"#;
    let plugin_path = root.join("cascade_adapter.sh");
    write(root, "cascade_adapter.sh", script);
    let mut perms = fs::metadata(&plugin_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&plugin_path, perms).unwrap();

    write(
        root,
        "packages/ui/pkg.custom",
        "{\"name\":\"ui\",\"version\":\"1.0.0\"}\n",
    );
    write(
        root,
        "packages/web/pkg.custom",
        "{\"name\":\"web\",\"version\":\"0.5.0\",\"deps\":{\"ui\":\"^1.0.0\"}}\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    write(
        root,
        "cutver.toml",
        &format!(
            r#"
[[manifest]]
path = "packages/ui/pkg.custom"
kind = "plugin"
primary = true

[[manifest]]
path = "packages/web/pkg.custom"
kind = "plugin"
versioning = "independent"

[changelog]
path = "CHANGELOG.md"

[plugins.custom]
runtime = "process"
command = "{}"
capabilities = ["manifest.v1"]
operations = ["read", "write", "read_dependencies", "write_dependency_requirement"]
manifest_match = ["**/packages/*/pkg.custom"]
"#,
            plugin_path.to_string_lossy().replace('\\', "/")
        ),
    );
    commit_all(root, "chore: init");

    let bump = run_cutver(root, &["release", "bump", "minor"]);
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));
    assert!(
        fs::read_to_string(root.join("packages/ui/pkg.custom"))
            .unwrap()
            .contains("\"1.1.0\"")
    );
    assert!(
        fs::read_to_string(root.join("packages/web/pkg.custom"))
            .unwrap()
            .contains("\"^1.1.0\"")
    );
}
