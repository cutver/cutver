//! End-to-end tests for ADR-0017 Phase 3 independent per-package release units (`--package`).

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

fn setup_independent_workspace(root: &Path) {
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"
release_units = "independent"

[[manifest]]
path = "crates/core/Cargo.toml"
kind = "cargo-package"
package = "core"
primary = true
changelog = "crates/core/CHANGELOG.md"

[[manifest]]
path = "crates/app/Cargo.toml"
kind = "cargo-package"
package = "app"
changelog = "crates/app/CHANGELOG.md"

[changelog]
path = "CHANGELOG.md"

[git]
require_clean_tree = true
floating_major_tag = false
"#,
    );
    write(
        root,
        "crates/core/Cargo.toml",
        "[package]\nname = \"core\"\nversion = \"0.1.0\"\n",
    );
    write(root, "crates/core/src/lib.rs", "pub fn core_v() -> u32 { 1 }\n");
    write(root, "crates/core/CHANGELOG.md", "# Core Changelog\n");
    write(
        root,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[dependencies]\ncore = { version = \"^0.1.0\", path = \"../core\" }\n",
    );
    write(root, "crates/app/src/lib.rs", "pub fn app_v() -> u32 { 1 }\n");
    write(root, "crates/app/CHANGELOG.md", "# App Changelog\n");
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init workspace");
    git(root, &["tag", "-a", "core-v0.1.0", "-m", "core-v0.1.0"]);
    git(root, &["tag", "-a", "app-v1.0.0", "-m", "app-v1.0.0"]);
}

#[test]
fn plan_without_package_lists_all_independent_packages_with_per_package_baselines() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup_independent_workspace(root);

    write(root, "crates/core/src/lib.rs", "pub fn core_v() -> u32 { 2 }\n");
    commit_all(root, "feat(core): add feature");
    write(root, "crates/app/src/lib.rs", "pub fn app_v() -> u32 { 2 }\n");
    commit_all(root, "fix(app): patch bug");

    let plan = run_cutver(root, &["release", "plan", "--json"]);
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", stderr(&plan));
    let json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert_eq!(json["releasable"], true);
    let packages = json["packages"].as_array().unwrap();
    assert_eq!(packages.len(), 2);
    assert_eq!(packages[0]["name"], "core");
    assert_eq!(packages[0]["from"], "0.1.0");
    assert_eq!(packages[0]["to"], "0.2.0");
    assert_eq!(packages[0]["tag"], "core-v0.2.0");
    assert_eq!(packages[1]["name"], "app");
    assert_eq!(packages[1]["from"], "1.0.0");
    assert_eq!(packages[1]["to"], "1.0.1");
    assert_eq!(packages[1]["tag"], "app-v1.0.1");
}

#[test]
fn plan_without_package_human_renders_full_workspace_tree() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup_independent_workspace(root);

    write(root, "crates/core/src/lib.rs", "pub fn core_v() -> u32 { 2 }\n");
    commit_all(root, "feat(core): add feature");
    write(root, "crates/app/src/lib.rs", "pub fn app_v() -> u32 { 2 }\n");
    commit_all(root, "fix(app): patch bug");

    let plan = run_cutver(root, &["release", "plan"]);
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", stderr(&plan));
    let out = stdout(&plan);
    assert!(
        out.contains("Workspace Release Plan: 2 package(s) (2 releasable)"),
        "{out}"
    );
    assert!(
        out.contains("core 0.1.0 -> 0.2.0 (core-v0.2.0) [crates/core/Cargo.toml]"),
        "{out}"
    );
    assert!(
        out.contains("app 1.0.0 -> 1.0.1 (app-v1.0.1) [crates/app/Cargo.toml]"),
        "{out}"
    );
    assert!(!out.contains("├── No-op"), "{out}");
    assert!(!out.contains("[SKIPPED]"), "{out}");
}

#[test]
fn bump_single_package_cascades_dependents_routes_changelog_and_tags_independently() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup_independent_workspace(root);

    write(root, "crates/core/src/lib.rs", "pub fn core_v() -> u32 { 2 }\n");
    commit_all(root, "feat(core): new api\n\nNO-BREAKING-CHANGE: additive core API");
    write(root, "crates/app/src/lib.rs", "pub fn app_v() -> u32 { 2 }\n");
    commit_all(root, "fix(app): unrelated fix");

    let plan = run_cutver(root, &["release", "plan", "minor", "--package", "core", "--json"]);
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", stderr(&plan));
    let plan_json: serde_json::Value = serde_json::from_str(&stdout(&plan)).unwrap();
    assert_eq!(plan_json["tag"], "core-v0.2.0");
    assert_eq!(plan_json["packages"][0]["name"], "core");
    assert_eq!(plan_json["changelog"]["path"], "crates/core/CHANGELOG.md");

    let bump_core = run_cutver(root, &["release", "bump", "minor", "--package", "core"]);
    assert_eq!(bump_core.status.code(), Some(0), "stderr: {}", stderr(&bump_core));

    let core_toml = fs::read_to_string(root.join("crates/core/Cargo.toml")).unwrap();
    let app_toml = fs::read_to_string(root.join("crates/app/Cargo.toml")).unwrap();
    assert!(core_toml.contains("version = \"0.2.0\""), "{core_toml}");
    assert!(app_toml.contains("version = \"1.0.0\""), "{app_toml}");
    assert!(app_toml.contains("version = \"^0.2.0\""), "{app_toml}");

    let core_cl = fs::read_to_string(root.join("crates/core/CHANGELOG.md")).unwrap();
    assert!(
        core_cl.contains("core-v0.2.0") && core_cl.contains("new api"),
        "{core_cl}"
    );
    assert!(!core_cl.contains("unrelated fix"), "{core_cl}");

    let tags = git(root, &["tag", "-l"]);
    assert!(tags.lines().any(|t| t == "core-v0.2.0"), "{tags}");
    assert!(!tags.lines().any(|t| t.starts_with('v')), "{tags}");

    // Second independent package release does not interfere with core history.
    let bump_app = run_cutver(root, &["release", "bump", "patch", "--package", "app"]);
    assert_eq!(bump_app.status.code(), Some(0), "stderr: {}", stderr(&bump_app));
    let app_toml_after = fs::read_to_string(root.join("crates/app/Cargo.toml")).unwrap();
    assert!(app_toml_after.contains("version = \"1.0.1\""), "{app_toml_after}");
    let tags_after = git(root, &["tag", "-l"]);
    assert!(tags_after.lines().any(|t| t == "app-v1.0.1"), "{tags_after}");
}

#[test]
fn deferred_publish_and_resume_scope_attestations_by_package_and_commit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup_independent_workspace(root);
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"
release_units = "independent"

[[manifest]]
path = "crates/core/Cargo.toml"
kind = "cargo-package"
package = "core"
primary = true

[[manifest]]
path = "crates/app/Cargo.toml"
kind = "cargo-package"
package = "app"

[publish]
push = false
commands = ["echo published-{version}"]
"#,
    );
    commit_all(root, "chore: add publish command");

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
    let head = git(root, &["rev-parse", "HEAD"]);

    let publish = run_cutver(
        root,
        &[
            "release",
            "publish",
            "--package",
            "core",
            "--tag",
            "core-v0.2.0",
            "--commit",
            &head,
            "--json",
        ],
    );
    assert_eq!(publish.status.code(), Some(0), "stderr: {}", stderr(&publish));

    let att_path = root.join(".cutver/attestations/core-publish-1.json");
    assert!(att_path.is_file(), "expected scoped attestation at {:?}", att_path);
    let att: serde_json::Value = serde_json::from_str(&fs::read_to_string(&att_path).unwrap()).unwrap();
    assert_eq!(att["package"], "core");
    assert_eq!(att["commit"], head);

    let resume = run_cutver(
        root,
        &[
            "release",
            "publish",
            "--package",
            "core",
            "--tag",
            "core-v0.2.0",
            "--commit",
            &head,
            "--resume",
            "--json",
        ],
    );
    assert_eq!(resume.status.code(), Some(0), "stderr: {}", stderr(&resume));
    let resume_json: serde_json::Value = serde_json::from_str(&stdout(&resume)).unwrap();
    assert_eq!(resume_json["tag_skipped"], true, "{resume_json}");
    assert!(
        resume_json["publish_commands"][0]["exit_code"].is_null(),
        "{resume_json}"
    );
}

#[test]
fn package_guardrails_reject_invalid_modes_and_unknown_packages() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        "[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\n[changelog]\npath = \"CHANGELOG.md\"\n",
    );
    write(root, "Cargo.toml", "[package]\nname = \"solo\"\nversion = \"1.0.0\"\n");
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init");

    // Lockstep default omits `packages` and rejects `--package`.
    let lockstep_plan = run_cutver(root, &["release", "plan", "patch", "--json"]);
    assert_eq!(lockstep_plan.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_str(&stdout(&lockstep_plan)).unwrap();
    assert!(json.get("packages").is_none(), "{json}");

    let rejected = run_cutver(root, &["release", "plan", "patch", "--package", "solo", "--json"]);
    assert_ne!(rejected.status.code(), Some(0));
    let err_stderr = stderr(&rejected);
    let json_line = err_stderr
        .lines()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or(&err_stderr);
    let err_json: serde_json::Value = serde_json::from_str(json_line).unwrap();
    assert!(
        err_json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("release_units = \"independent\""),
        "{err_json}"
    );

    // Independent mode requires `--package` on bump/publish and lists available packages on unknown name.
    let dir2 = tempfile::tempdir().unwrap();
    let root2 = dir2.path();
    setup_independent_workspace(root2);

    let missing_bump = run_cutver(root2, &["release", "bump", "patch"]);
    assert_ne!(missing_bump.status.code(), Some(0));
    assert!(stderr(&missing_bump).contains("--package"));

    let missing_publish = run_cutver(root2, &["release", "publish", "--tag", "core-v0.1.0"]);
    assert_ne!(missing_publish.status.code(), Some(0));
    assert!(stderr(&missing_publish).contains("--package"));

    let unknown_pkg = run_cutver(root2, &["release", "plan", "patch", "--package", "nope"]);
    assert_ne!(unknown_pkg.status.code(), Some(0));
    let err_text = stderr(&unknown_pkg);
    assert!(
        err_text.contains("core") && err_text.contains("app"),
        "expected available packages in error: {err_text}"
    );
}
