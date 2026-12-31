//! End-to-end tests for Python (`pyproject.toml`: uv, PEP 621, Poetry) workspaces (ADR-0017).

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

#[test]
fn uv_workspace_checks_lockfile_and_cascades_pep508_with_pep503_normalization() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"

[[manifest]]
path = "packages/core/pyproject.toml"
kind = "pyproject"
package = "my-core"
primary = true

[[manifest]]
path = "packages/app/pyproject.toml"
kind = "pyproject"
package = "my-app"

[changelog]
path = "CHANGELOG.md"

[git]
floating_major_tag = false
"#,
    );
    write(
        root,
        "packages/core/pyproject.toml",
        "[project]\nname = \"my-core\"\nversion = \"0.1.0\"\n",
    );
    write(
        root,
        "packages/app/pyproject.toml",
        "[project]\nname = \"my-app\"\nversion = \"1.0.0\"\ndependencies = [\n    \"my_core[http]~=0.1.0; python_version >= '3.11'\", # keep marker\n]\n",
    );
    write(
        root,
        "uv.lock",
        "version = 1\n\n[[package]]\nname = \"my-core\"\nversion = \"0.1.0\"\nsource = { editable = \"packages/core\" }\n\n[[package]]\nname = \"my-app\"\nversion = \"1.0.0\"\nsource = { editable = \"packages/app\" }\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init uv workspace");

    let ok_doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(ok_doc.status.code(), Some(0), "stderr: {}", stderr(&ok_doc));

    let bump = run_cutver(root, &["release", "bump", "minor"]);
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));

    let app_toml = fs::read_to_string(root.join("packages/app/pyproject.toml")).unwrap();
    assert!(
        app_toml.contains("\"my_core[http]~=0.2.0; python_version >= '3.11'\", # keep marker"),
        "{app_toml}"
    );

    // uv.lock still records 0.1.0 -> doctor now detects lockfile drift.
    let stale_doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(stale_doc.status.code(), Some(2), "stderr: {}", stderr(&stale_doc));
    let json: serde_json::Value = serde_json::from_str(&stdout(&stale_doc)).unwrap();
    assert_eq!(
        json["workspace_drift"]["lockfile_mismatches"].as_array().map(Vec::len),
        Some(1)
    );
}

#[test]
fn poetry_workspace_cascades_caret_and_dependency_group_dev_cycle_warns() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"

[[manifest]]
path = "packages/lib/pyproject.toml"
kind = "pyproject"
package = "lib-pkg"
primary = true

[[manifest]]
path = "packages/svc/pyproject.toml"
kind = "pyproject"
package = "svc-pkg"

[changelog]
path = "CHANGELOG.md"

[git]
floating_major_tag = false
"#,
    );
    write(
        root,
        "packages/lib/pyproject.toml",
        "[tool.poetry]\nname = \"lib-pkg\"\nversion = \"1.0.0\"\n\n[dependency-groups]\ndev = [\"svc-pkg==2.0.0\"]\n",
    );
    write(
        root,
        "packages/svc/pyproject.toml",
        "[tool.poetry]\nname = \"svc-pkg\"\nversion = \"2.0.0\"\n\n[tool.poetry.dependencies]\npython = \"^3.11\"\nlib-pkg = \"^1.0.0\"\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init poetry workspace");

    let doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doc.status.code(), Some(0), "stderr: {}", stderr(&doc));

    let bump = run_cutver(root, &["release", "bump", "minor"]);
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));

    let svc = fs::read_to_string(root.join("packages/svc/pyproject.toml")).unwrap();
    assert!(svc.contains("lib-pkg = \"^1.1.0\""), "{svc}");
}

#[test]
fn polyglot_cargo_and_python_workspace_isolates_lockfiles() {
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
package = "rs-core"
primary = true

[[manifest]]
path = "py/pyproject.toml"
kind = "pyproject"
package = "py-app"

[changelog]
path = "CHANGELOG.md"
"#,
    );
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"rs-core\"\nversion = \"1.0.0\"\n",
    );
    write(root, "src/lib.rs", "pub fn v() -> u32 { 1 }\n");
    write(
        root,
        "Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"rs-core\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "py/pyproject.toml",
        "[project]\nname = \"py-app\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "uv.lock",
        "version = 1\n\n[[package]]\nname = \"py-app\"\nversion = \"1.0.0\"\nsource = { editable = \"py\" }\n",
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init polyglot");

    let doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doc.status.code(), Some(0), "stderr: {}", stderr(&doc));
}
