//! End-to-end tests for `[workspace]` versioning, `[[manifest]] glob`, and Cargo inheritance (ADR-0013).

use std::fs;
use std::path::Path;
use std::process::Command;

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

#[test]
fn virtual_cargo_workspace_init_doctor_plan_and_bump_preserve_member_inheritance() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);

    let member_a = "[package]\nname = \"alpha\"\nversion.workspace = true\nedition = \"2024\"\n";
    let member_b = "[package]\nname = \"beta\"\nversion = { workspace = true }\nedition = \"2024\"\n";
    write(
        root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"1.0.0\" # shared\nedition = \"2024\"\n",
    );
    write(root, "crates/alpha/Cargo.toml", member_a);
    write(root, "crates/beta/Cargo.toml", member_b);
    write(root, "CHANGELOG.md", "# Changelog\n");

    let init = Command::new(bin())
        .args(["config", "init"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    let generated = fs::read_to_string(root.join("cutver.toml")).unwrap();
    assert!(generated.contains("path = \"Cargo.toml\""), "{generated}");
    assert!(!generated.contains("crates/alpha/Cargo.toml"), "{generated}");
    assert!(!generated.contains("crates/beta/Cargo.toml"), "{generated}");

    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
glob = "crates/*/Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"

[git]
tag_prefix = "v"
require_clean_tree = true
require_branch = "main"
"#,
    );
    commit_all(root, "feat: initial workspace");

    let doctor = Command::new(bin()).args(["doctor"]).current_dir(root).output().unwrap();
    assert!(
        doctor.status.success(),
        "doctor failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&doctor.stdout),
        String::from_utf8_lossy(&doctor.stderr)
    );

    let plan = Command::new(bin())
        .args(["release", "plan", "patch", "--json"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        plan.status.success(),
        "plan failed: {}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let doc: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    assert_eq!(doc["next_version"], "1.0.1");
    assert_eq!(doc["manifests"].as_array().unwrap().len(), 1);
    assert!(doc.get("packages").is_none());

    let bump = Command::new(bin())
        .args(["release", "bump", "patch"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        bump.status.success(),
        "bump failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&bump.stdout),
        String::from_utf8_lossy(&bump.stderr)
    );

    let root_toml = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(root_toml.contains("version = \"1.0.1\" # shared"), "{root_toml}");
    assert_eq!(
        fs::read_to_string(root.join("crates/alpha/Cargo.toml")).unwrap(),
        member_a
    );
    assert_eq!(
        fs::read_to_string(root.join("crates/beta/Cargo.toml")).unwrap(),
        member_b
    );
}

#[test]
fn unversioned_virtual_workspace_is_still_skipped_by_init() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(
        root,
        "crates/core/Cargo.toml",
        "[package]\nname = \"core\"\nversion = \"0.1.0\"\n",
    );

    let init = Command::new(bin())
        .args(["config", "init"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    let generated = fs::read_to_string(root.join("cutver.toml")).unwrap();
    assert!(generated.contains("path = \"crates/core/Cargo.toml\""), "{generated}");
    assert!(!generated.contains("path = \"Cargo.toml\""), "{generated}");
}

#[test]
fn independent_members_pass_doctor_and_stay_untouched_while_changelog_groups_commits() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);

    let core_toml = "[package]\nname = \"my-core\"\nversion = \"0.8.0\"\nedition = \"2024\"\n";
    let pdk_toml = "[package]\nname = \"my-pdk\"\nversion = \"0.2.0\"\nedition = \"2024\"\n";
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"my-cli\"\nversion = \"2.2.0\"\nedition = \"2024\"\n",
    );
    write(root, "crates/core/Cargo.toml", core_toml);
    write(root, "crates/pdk/Cargo.toml", pdk_toml);
    write(root, "CHANGELOG.md", "# Changelog\n");
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
package = "my-cli"
primary = true

[[manifest]]
path = "crates/core/Cargo.toml"
kind = "cargo-package"
package = "my-core"

[[manifest]]
path = "crates/pdk/Cargo.toml"
kind = "cargo-package"
package = "my-pdk"

[changelog]
path = "CHANGELOG.md"

[git]
tag_prefix = "v"
require_clean_tree = true
require_branch = "main"
"#,
    );
    commit_all(root, "chore: initial commit");
    git(root, &["tag", "-a", "v2.2.0", "-m", "v2.2.0"]);

    write(root, "crates/core/src/lib.rs", "pub fn ok() -> bool { true }\n");
    commit_all(root, "fix(core): keep independent member valid");

    let doctor = Command::new(bin()).args(["doctor"]).current_dir(root).output().unwrap();
    assert!(
        doctor.status.success(),
        "doctor failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&doctor.stdout),
        String::from_utf8_lossy(&doctor.stderr)
    );

    let bump = Command::new(bin())
        .args(["release", "bump", "patch"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        bump.status.success(),
        "bump failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&bump.stdout),
        String::from_utf8_lossy(&bump.stderr)
    );

    assert!(
        fs::read_to_string(root.join("Cargo.toml"))
            .unwrap()
            .contains("version = \"2.2.1\"")
    );
    assert_eq!(
        fs::read_to_string(root.join("crates/core/Cargo.toml")).unwrap(),
        core_toml
    );
    assert_eq!(
        fs::read_to_string(root.join("crates/pdk/Cargo.toml")).unwrap(),
        pdk_toml
    );

    let changelog = fs::read_to_string(root.join("CHANGELOG.md")).unwrap();
    assert!(changelog.contains("### my-core"), "{changelog}");
    assert!(changelog.contains("keep independent member valid"), "{changelog}");
}

#[test]
fn corrupt_independent_member_and_missing_workspace_root_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"my-cli\"\nversion = \"2.2.0\"\nedition = \"2024\"\n",
    );
    write(
        root,
        "crates/broken/Cargo.toml",
        "[package]\nname = \"broken\"\nversion = \"not-semver\"\n",
    );
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/broken/Cargo.toml"
kind = "cargo-package"
"#,
    );

    let doctor = Command::new(bin()).args(["doctor"]).current_dir(root).output().unwrap();
    assert!(
        !doctor.status.success(),
        "doctor must fail on invalid independent manifest"
    );

    write(
        root,
        "crates/orphan/Cargo.toml",
        "[package]\nname = \"orphan\"\nversion.workspace = true\n",
    );
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/orphan/Cargo.toml"
kind = "cargo-package"
"#,
    );

    let doctor_orphan = Command::new(bin()).args(["doctor"]).current_dir(root).output().unwrap();
    assert!(
        !doctor_orphan.status.success(),
        "doctor must fail on missing [workspace.package]"
    );
    let stderr = String::from_utf8_lossy(&doctor_orphan.stderr);
    assert!(stderr.contains("version.workspace = true"), "{stderr}");
}
