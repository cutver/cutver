#![cfg(unix)]

mod common;

use common::*;
use cutver::bump::{run as bump_run, run_with_first_release};
use cutver::config;
use cutver::semver_bump::Bump;

#[test]
fn bump_minor_happy_path() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("happy");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let cfg = common::load_config(guard.fixture());
    let summary = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap();
    assert_eq!(summary.next.to_string(), "1.3.0");
    assert!(!summary.dry_run);
    let fixture = guard.fixture();
    assert_bumped(fixture, RELEASE_DATE);
    assert_eq!(commit_count(fixture), 2);
    assert_eq!(head_commit_message(fixture), "chore(release): v1.3.0");
    let mut files = head_commit_files(fixture);
    files.sort();
    assert_eq!(
        files,
        vec!["CHANGELOG.md", "Cargo.toml", "android/build.gradle.kts", "package.json"]
    );
    assert!(tag_exists(fixture, "v1.3.0"));
    assert!(is_annotated_tag(fixture, "v1.3.0"));
}

#[test]
fn bump_and_doctor_from_subdirectory() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("from-subdir");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();
    let sub = fixture.dir.join("src");
    std::fs::create_dir_all(&sub).unwrap();
    let cfg = config::discover(&sub).unwrap();
    bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap();
    assert!(fixture.read("package.json").contains("\"version\": \"1.3.0\""));
    assert!(fixture.read("Cargo.toml").contains("version = \"1.3.0\""));
    assert!(cutver::bump::doctor(&cfg).unwrap().0.is_empty());
}

#[test]
fn bump_aborts_when_preflight_fails() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("preflight-fail");
    write_fixture(
        &guard,
        r#"[preflight]
check = "false""#,
    );
    let cfg = common::load_config(guard.fixture());
    assert!(bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).is_err());
    assert_versions_at_123(guard.fixture());
    assert_eq!(commit_count(guard.fixture()), 1);
    assert!(!tag_exists(guard.fixture(), "v1.3.0"));
}

#[test]
fn bump_dry_run_performs_no_mutation() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("dry-run");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let cfg = common::load_config(guard.fixture());
    let summary = bump_run(&cfg, Bump::Minor, true, &[], None, RELEASE_DATE).unwrap();
    assert!(summary.dry_run);
    assert_versions_at_123(guard.fixture());
    assert_eq!(commit_count(guard.fixture()), 1);
    assert!(!tag_exists(guard.fixture(), "v1.3.0"));

    // Verify workspace-relative paths in CLI dry-run output
    let output = cutver_command(&guard.fixture().dir)
        .args(["release", "bump", "minor", "--dry-run"])
        .output()
        .expect("failed to execute cutver bump --dry-run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let abs_prefix = guard.fixture().dir.to_string_lossy();
    assert!(
        !stdout.contains(&*abs_prefix),
        "CLI output should not contain absolute path '{abs_prefix}', got:\n{stdout}"
    );
    assert!(stdout.contains("Cargo.toml (1.2.3 -> 1.3.0)"));
    assert!(stdout.contains("CHANGELOG.md (prepends 1.3.0)"));
}

#[test]
fn bump_aborts_when_release_tag_exists_elsewhere() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("tag-conflict");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();
    fixture.write("extra.txt", "x");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-m", "second", "-q"]);
    let first = String::from_utf8_lossy(&run_git(&fixture.dir, &["rev-list", "--max-parents=0", "HEAD"]).stdout)
        .trim()
        .to_string();
    run_git_ok(&fixture.dir, &["tag", "v1.3.0", &first]);
    let cfg = common::load_config(guard.fixture());
    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap_err();
    assert!(err.to_string().contains("v1.3.0"));
    assert_versions_at_123(fixture);
    assert_eq!(commit_count(fixture), 2);
    assert!(!tag_exists(fixture, "v1.4.0"));
}

#[test]
fn bump_aborts_when_preflight_times_out() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("preflight-timeout");
    write_fixture(
        &guard,
        r#"[preflight]
check = { command = "sleep 30", timeout = 2 }"#,
    );
    let cfg = common::load_config(guard.fixture());
    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap_err();
    assert!(
        err.to_string().contains("timed out"),
        "expected timeout error, got {err}"
    );
    assert_versions_at_123(guard.fixture());
    assert_eq!(commit_count(guard.fixture()), 1);
    assert!(!tag_exists(guard.fixture(), "v1.3.0"));
}

#[test]
fn bump_dry_run_aborts_when_release_tag_exists() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("dry-run-tag-conflict");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.3.0", "HEAD"]);
    let cfg = common::load_config(guard.fixture());
    let err = bump_run(&cfg, Bump::Minor, true, &[], None, RELEASE_DATE).unwrap_err();
    assert!(
        matches!(err, cutver::bump::Error::TagExists { .. }),
        "expected TagExists error, got {err:?}"
    );
    assert!(err.to_string().contains("v1.3.0"));
    assert_versions_at_123(fixture);
    assert_eq!(commit_count(fixture), 1);
}

#[test]
fn bump_aborts_when_release_tag_exists_remotely() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("remote-tag-conflict");
    write_fixture(
        &guard,
        r#"[publish]
push = true
"#,
    );
    let fixture = guard.fixture();

    let remote_tmp = tempfile::tempdir().unwrap();
    let remote_dir = remote_tmp.path().to_path_buf();
    assert!(
        std::process::Command::new("git")
            .current_dir(&remote_dir)
            .args(["init", "--bare", "-q"])
            .status()
            .unwrap()
            .success()
    );
    run_git_ok(&fixture.dir, &["remote", "add", "origin", remote_dir.to_str().unwrap()]);

    // Create v1.3.0 tag locally, push to remote, then delete locally
    run_git_ok(&fixture.dir, &["tag", "v1.3.0"]);
    run_git_ok(&fixture.dir, &["push", "origin", "v1.3.0"]);
    run_git_ok(&fixture.dir, &["tag", "-d", "v1.3.0"]);

    // Verify tag does not exist locally
    assert!(!tag_exists(fixture, "v1.3.0"));

    let cfg = common::load_config(guard.fixture());
    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap_err();

    assert!(
        matches!(err, cutver::bump::Error::RemoteTagExists { .. }),
        "expected RemoteTagExists error, got {err:?}"
    );
    let err_msg = err.to_string();
    assert!(err_msg.contains("v1.3.0"), "expected tag in error message: {err_msg}");
    assert!(
        err_msg.contains("origin"),
        "expected remote in error message: {err_msg}"
    );
    assert!(
        err_msg.contains("already exists remotely"),
        "expected remote collision text: {err_msg}"
    );

    // Manifests must not be mutated
    assert_versions_at_123(fixture);
    assert_eq!(commit_count(fixture), 1);

    let _ = std::fs::remove_dir_all(&remote_dir);
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn bump_rolls_back_manifests_when_commit_fails() {
    use std::os::unix::fs::PermissionsExt;

    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("commit-fail-rollback");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();

    let hook_path = fixture.dir.join(".git/hooks/pre-commit");
    std::fs::write(&hook_path, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook_path, std::fs::Permissions::from_mode(0o755)).unwrap();

    let cfg = common::load_config(guard.fixture());
    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap_err();
    assert!(
        matches!(err, cutver::bump::Error::Commit(_)),
        "expected Commit error, got {err:?}"
    );
    assert_versions_at_123(fixture);
    assert_eq!(commit_count(fixture), 1);
    assert!(!tag_exists(fixture, "v1.3.0"));
    let status = run_git(&fixture.dir, &["status", "--porcelain"]);
    assert!(
        status.stdout.is_empty(),
        "expected empty git status --porcelain, got: {}",
        String::from_utf8_lossy(&status.stdout)
    );
}

#[test]
fn bump_rolls_back_manifests_when_stage_fails() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("stage-fail-rollback");
    let fixture = guard.fixture();
    // The lock has to be named by absolute path. A preflight step runs in the repository root since
    // #295, so a relative `.git/index.lock` would now resolve into the fixture — but naming it
    // absolutely keeps this test about the rollback instead of about the step's directory, which
    // `tests/preflight_root.rs` owns. The directory comes from `crates/cutver-core/src/proc.rs::spawn_group`, the one
    // place where the preflight shell, the hooks and the publish commands all get theirs.
    let index_lock = fixture.dir.join(".git/index.lock");
    write_fixture(
        &guard,
        &format!("[preflight]\ncheck = \"touch '{}'\"", index_lock.display()),
    );
    let cfg = common::load_config(fixture);
    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap_err();
    assert!(
        matches!(err, cutver::bump::Error::Stage(_)),
        "expected Stage error, got {err:?}"
    );

    let _ = std::fs::remove_file(&index_lock);
    assert_versions_at_123(fixture);
    assert_eq!(commit_count(fixture), 1);
    assert!(!tag_exists(fixture, "v1.3.0"));
}

#[test]
fn discover_stops_at_git_boundary_without_cutver_toml() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("boundary-stop");
    let fixture = guard.fixture();
    fixture.write(
        "cutver.toml",
        &base_cutver_toml(
            r#"[preflight]
check = "true""#,
        ),
    );
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("android/build.gradle.kts", GRADLE_KTS);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);

    let inner_repo = fixture.dir.join("inner_repo");
    std::fs::create_dir_all(&inner_repo).unwrap();
    run_git_ok(&inner_repo, &["init"]);
    let sub = inner_repo.join("src").join("nested");
    std::fs::create_dir_all(&sub).unwrap();

    let err = config::discover(&sub).unwrap_err();
    assert!(
        matches!(err, config::ConfigError::NotFound(_)),
        "expected NotFound error stopping at .git boundary, got {err:?}"
    );
}

#[test]
fn discover_from_deep_subdirectory_finds_cutver_toml() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("deep-subdir-discover");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();
    let deep = fixture.dir.join("nested").join("deep").join("child");
    std::fs::create_dir_all(&deep).unwrap();
    let cfg = config::discover(&deep).unwrap();
    let expected_root = std::fs::canonicalize(&fixture.dir).unwrap();
    assert_eq!(cfg.root_dir, expected_root);
}

#[test]
fn bump_minor_with_canonical_cutver_toml_deduction() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("cutver-deduction");
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("android/build.gradle.kts", GRADLE_KTS);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[[manifest]]
path = "android/build.gradle.kts"
kind = "gradle"
version_name_field = "versionName"
version_code_field = "versionCode"

[preflight]
check = "true"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "v"
require_clean_tree = true
"#,
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    let cfg = config::discover(&fixture.dir).unwrap();
    assert!(cfg.version.current_source.ends_with("package.json"));
    let summary = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap();
    assert_eq!(summary.next.to_string(), "1.3.0");
    assert_bumped(fixture, RELEASE_DATE);
}

#[test]
fn discover_fails_when_only_legacy_release_toml_present_e2e() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("legacy-release-toml-fails");
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("android/build.gradle.kts", GRADLE_KTS);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "release.toml",
        &base_cutver_toml(
            r#"[preflight]
check = "true""#,
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    let sub = fixture.dir.join("nested");
    std::fs::create_dir_all(&sub).unwrap();
    let err = config::discover(&sub).unwrap_err();
    assert!(matches!(err, config::ConfigError::NotFound(_)));
}

#[test]
fn bump_with_default_scaffolded_template() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-default-template");
    let fixture = guard.fixture();

    fixture.write(
        "Cargo.toml",
        r#"[package]
name = "test-pkg"
version = "0.1.0"
edition = "2024"
"#,
    );
    fixture.write("src/lib.rs", "// empty lib");

    init_git_repo(fixture);
    run_git_ok(&fixture.dir, &["checkout", "-B", "main"]);
    initial_commit(fixture);

    // Run cutver init to scaffold default config and template
    let init_out = cutver_command(&fixture.dir)
        .args(["config", "init"])
        .output()
        .expect("failed to execute cutver init");
    assert!(init_out.status.success());

    assert!(fixture.dir.join(".github/templates/cutver/RELEASE.md").is_file());

    run_git_ok(&fixture.dir, &["add", "."]);
    run_git_ok(&fixture.dir, &["commit", "-m", "chore: setup cutver"]);
    run_git_ok(&fixture.dir, &["tag", "v0.1.0"]);
    run_git_ok(
        &fixture.dir,
        &[
            "commit",
            "--allow-empty",
            "-m",
            "feat: exciting feature (#10)",
            "-m",
            "NO-BREAKING-CHANGE: the feature is additive and no released contract changes",
        ],
    );

    let bump_out = cutver_command(&fixture.dir)
        .args(["release", "bump", "minor"])
        .output()
        .expect("failed to execute cutver bump");
    assert!(
        bump_out.status.success(),
        "bump failed: {}",
        String::from_utf8_lossy(&bump_out.stderr)
    );

    let cl = fixture.read("CHANGELOG.md");
    assert!(cl.contains("## v0.2.0 — "));
    assert!(cl.contains("### ✨ Features"));
    assert!(cl.contains("exciting feature"));
}

#[test]
fn bump_fails_cleanly_when_only_release_toml_present() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-release-toml-not-found");
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("android/build.gradle.kts", GRADLE_KTS);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "release.toml",
        &base_cutver_toml(
            r#"[preflight]
check = "true""#,
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    let err = config::discover(&fixture.dir).unwrap_err();
    assert!(matches!(err, config::ConfigError::NotFound(_)));
}

#[test]
fn bump_pyproject_pep621_happy_path() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-pyproject-pep621");
    let fixture = guard.fixture();
    let pyproject = r#"[project]
name = "my-app"
version = "1.0.0" # current version
description = "Sample app"
"#;
    let cutver_toml = r#"[[manifest]]
path = "pyproject.toml"
kind = "pyproject"
"#;
    fixture.write("pyproject.toml", pyproject);
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);

    let cfg = common::load_config(guard.fixture());
    let summary = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap();
    assert_eq!(summary.next.to_string(), "1.1.0");
    assert!(
        fixture
            .read("pyproject.toml")
            .contains("version = \"1.1.0\" # current version")
    );
    assert!(tag_exists(fixture, "v1.1.0"));
}

#[test]
fn bump_pyproject_poetry_happy_path() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-pyproject-poetry");
    let fixture = guard.fixture();
    let pyproject = r#"[tool.poetry]
name = "my-poetry-app"
version = "2.0.0" # poetry version
description = "Poetry app"
"#;
    let cutver_toml = r#"[[manifest]]
path = "pyproject.toml"
kind = "pyproject"
"#;
    fixture.write("pyproject.toml", pyproject);
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);

    let cfg = common::load_config(guard.fixture());
    let summary = bump_run(&cfg, Bump::Patch, false, &[], None, RELEASE_DATE).unwrap();
    assert_eq!(summary.next.to_string(), "2.0.1");
    assert!(
        fixture
            .read("pyproject.toml")
            .contains("version = \"2.0.1\" # poetry version")
    );
}

#[test]
fn bump_first_release_preserves_version_and_tags_initial_version() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-first-release");
    let fixture = guard.fixture();
    let package_json = r#"{
  "name": "my-initial-pkg",
  "version": "0.1.0"
}
"#;
    let cargo_toml = r#"[package]
name = "my-initial-pkg"
version = "0.1.0"
edition = "2021"
"#;
    let changelog_md = r#"# Changelog
All notable changes to this project will be documented in this file.

"#;
    let cutver_toml = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"
mode = "conventional"

[git]
tag_prefix = "v"
require_clean_tree = true
"#;
    fixture.write("package.json", package_json);
    fixture.write("Cargo.toml", cargo_toml);
    fixture.write("CHANGELOG.md", changelog_md);
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(
        &fixture.dir,
        &["commit", "--allow-empty", "-m", "feat: initial feature commit"],
    );

    let cfg = common::load_config(guard.fixture());
    let summary =
        run_with_first_release(&cfg, cutver::cli::BumpLevel::Auto, false, &[], true, None, RELEASE_DATE).unwrap();

    // Resulting version is still 0.1.0
    assert_eq!(summary.current.to_string(), "0.1.0");
    assert_eq!(summary.next.to_string(), "0.1.0");
    assert!(fixture.read("package.json").contains("\"version\": \"0.1.0\""));
    assert!(fixture.read("Cargo.toml").contains("version = \"0.1.0\""));

    // Tag v0.1.0 is created
    assert!(tag_exists(fixture, "v0.1.0"));
    assert!(is_annotated_tag(fixture, "v0.1.0"));

    // CHANGELOG.md has ## [0.1.0] with initial commits
    let cl = fixture.read("CHANGELOG.md");
    assert!(cl.contains("0.1.0"));
    assert!(cl.contains("### Features\n- initial feature commit"));
}

#[test]
fn bump_with_floating_major_tag_creates_and_updates_tag() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-floating-major-tag");
    let fixture = guard.fixture();
    let package_json = r#"{
  "name": "my-floating-pkg",
  "version": "1.0.0"
}
"#;
    let changelog_md = r#"# Changelog
All notable changes to this project will be documented in this file.

## [1.0.0] - 2026-01-01
- initial release
"#;
    let cutver_toml = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
mode = "conventional"

[git]
tag_prefix = "v"
floating_major_tag = true
require_clean_tree = true
"#;
    fixture.write("package.json", package_json);
    fixture.write("CHANGELOG.md", changelog_md);
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    run_git_ok(&fixture.dir, &["tag", "v1"]);

    // Make a commit to trigger minor bump
    fixture.write("feature.txt", "new feature");
    run_git_ok(&fixture.dir, &["add", "."]);
    run_git_ok(
        &fixture.dir,
        &[
            "commit",
            "-m",
            "feat: exciting new feature",
            "-m",
            "NO-BREAKING-CHANGE: the feature is additive and no released contract changes",
        ],
    );

    let cfg = common::load_config(guard.fixture());
    let summary = cutver::bump::run(&cfg, cutver::cli::BumpLevel::Auto, false, &[], None, RELEASE_DATE).unwrap();

    assert_eq!(summary.next.to_string(), "1.1.0");
    assert_eq!(summary.floating_tag, Some("v1".to_string()));

    // Verify both tags exist
    assert!(tag_exists(fixture, "v1.1.0"));
    assert!(tag_exists(fixture, "v1"));

    // Verify v1 points to the exact same commit as v1.1.0
    let v1_commit = cutver::git::rev_parse(&fixture.dir, "v1^{commit}").unwrap();
    let v1_1_0_commit = cutver::git::rev_parse(&fixture.dir, "v1.1.0^{commit}").unwrap();
    assert_eq!(v1_commit, v1_1_0_commit);

    // Verify latest_tag resolves v1.1.0, ignoring floating tag v1
    let latest = cutver::git::latest_tag(&fixture.dir, Some("v")).unwrap();
    assert_eq!(latest, Some("v1.1.0".to_string()));
}

#[test]
fn bump_evaluates_commit_message_with_minijinja_expression() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-commit-message-minijinja");
    let fixture = guard.fixture();
    let package_json = r#"{
  "name": "my-minijinja-commit-pkg",
  "version": "1.0.0"
}
"#;
    let cutver_toml = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[git]
commit_message = "chore(release): v{{ version }} [bump: {{ bump_level }}]{% if is_prerelease %} (pre){% endif %}"
require_clean_tree = false
"#;
    fixture.write("package.json", package_json);
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);

    let cfg = common::load_config(guard.fixture());
    let summary = cutver::bump::run(&cfg, cutver::cli::BumpLevel::Minor, false, &[], None, RELEASE_DATE).unwrap();
    assert_eq!(summary.next.to_string(), "1.1.0");
    assert_eq!(summary.commit_message, "chore(release): v1.1.0 [bump: minor]");
    assert_eq!(head_commit_message(fixture), "chore(release): v1.1.0 [bump: minor]");
}

#[test]
fn bump_evaluates_commit_message_with_legacy_token() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-commit-message-legacy");
    let fixture = guard.fixture();
    let package_json = r#"{
  "name": "my-legacy-commit-pkg",
  "version": "1.0.0"
}
"#;
    let cutver_toml = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[git]
commit_message = "chore(release): v{version} [skip ci]"
require_clean_tree = false
"#;
    fixture.write("package.json", package_json);
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);

    let cfg = common::load_config(guard.fixture());
    let summary = cutver::bump::run(&cfg, cutver::cli::BumpLevel::Patch, false, &[], None, RELEASE_DATE).unwrap();
    assert_eq!(summary.next.to_string(), "1.0.1");
    assert_eq!(summary.commit_message, "chore(release): v1.0.1 [skip ci]");
    assert_eq!(head_commit_message(fixture), "chore(release): v1.0.1 [skip ci]");
}

#[test]
fn bump_aborts_in_phase1_without_mutating_files_when_changelog_template_fails() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-changelog-syntax-fail");
    let fixture = guard.fixture();

    let package_json = r#"{
  "name": "template-fail-pkg",
  "version": "1.0.0"
}
"#;
    let cutver_toml = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
header_template = "{{ invalid syntax"

[git]
require_clean_tree = false
"#;
    fixture.write("package.json", package_json);
    fixture.write("cutver.toml", cutver_toml);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [v1.0.0] - 2026-01-01\n\n- Initial release\n",
    );

    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    run_git_ok(&fixture.dir, &["commit", "--allow-empty", "-m", "fix: small bug"]);

    let cfg = common::load_config(guard.fixture());
    let err = cutver::bump::run(&cfg, cutver::cli::BumpLevel::Patch, false, &[], None, RELEASE_DATE).unwrap_err();

    assert!(
        matches!(
            err,
            cutver::bump::Error::Changelog(cutver::changelog::Error::TemplateRender { .. })
        ),
        "expected Changelog(TemplateRender), got: {err:?}"
    );

    // Verify manifests and changelog remain 100% untouched
    let pkg_content = fixture.read("package.json");
    assert!(
        pkg_content.contains("\"version\": \"1.0.0\""),
        "package.json should remain at 1.0.0: {pkg_content}"
    );
    let cl_content = fixture.read("CHANGELOG.md");
    assert!(
        !cl_content.contains("v1.0.1"),
        "CHANGELOG.md must not have been updated: {cl_content}"
    );
    assert_eq!(commit_count(fixture), 2);
    assert!(!tag_exists(fixture, "v1.0.1"));
}

#[test]
fn bump_aborts_in_phase1_when_changelog_body_template_syntax_fails() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-body-tpl-syntax-fail");
    let fixture = guard.fixture();

    let package_json = r#"{
  "name": "syntax-fail",
  "version": "1.0.0"
}
"#;
    let cutver_toml = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
template = "{{ invalid syntax"

[git]
require_clean_tree = false
"#;
    fixture.write("package.json", package_json);
    fixture.write("cutver.toml", cutver_toml);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [v1.0.0] - 2026-01-01\n\n- Initial release\n",
    );

    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    run_git_ok(&fixture.dir, &["commit", "--allow-empty", "-m", "fix: small bug"]);

    let cfg = common::load_config(guard.fixture());
    let err = cutver::bump::run(&cfg, cutver::cli::BumpLevel::Patch, false, &[], None, RELEASE_DATE).unwrap_err();

    assert!(
        matches!(
            err,
            cutver::bump::Error::Changelog(cutver::changelog::Error::TemplateRender { .. })
        ),
        "expected Changelog(TemplateRender), got: {err:?}"
    );

    let pkg_content = fixture.read("package.json");
    assert!(
        pkg_content.contains("\"version\": \"1.0.0\""),
        "package.json should remain at 1.0.0: {pkg_content}"
    );
    let cl_content = fixture.read("CHANGELOG.md");
    assert!(
        !cl_content.contains("v1.0.1"),
        "CHANGELOG.md must not have been updated: {cl_content}"
    );
    assert_eq!(commit_count(fixture), 2);
    assert!(!tag_exists(fixture, "v1.0.1"));
}

#[test]
fn bump_aborts_in_phase1_when_changelog_template_file_missing() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-tpl-file-missing-fail");
    let fixture = guard.fixture();

    let package_json = r#"{
  "name": "missing-file-fail",
  "version": "1.0.0"
}
"#;
    let cutver_toml = r#"[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
template_file = "nonexistent/template.md"

[git]
require_clean_tree = false
"#;
    fixture.write("package.json", package_json);
    fixture.write("cutver.toml", cutver_toml);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [v1.0.0] - 2026-01-01\n\n- Initial release\n",
    );

    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    run_git_ok(&fixture.dir, &["commit", "--allow-empty", "-m", "fix: small bug"]);

    let cfg = common::load_config(guard.fixture());
    let err = cutver::bump::run(&cfg, cutver::cli::BumpLevel::Patch, false, &[], None, RELEASE_DATE).unwrap_err();

    assert!(
        matches!(
            err,
            cutver::bump::Error::Changelog(cutver::changelog::Error::TemplateFileRead { .. })
        ),
        "expected Changelog(TemplateFileRead), got: {err:?}"
    );

    let pkg_content = fixture.read("package.json");
    assert!(
        pkg_content.contains("\"version\": \"1.0.0\""),
        "package.json should remain at 1.0.0: {pkg_content}"
    );
    let cl_content = fixture.read("CHANGELOG.md");
    assert!(
        !cl_content.contains("v1.0.1"),
        "CHANGELOG.md must not have been updated: {cl_content}"
    );
    assert_eq!(commit_count(fixture), 2);
    assert!(!tag_exists(fixture, "v1.0.1"));
}

/// #261 AC2: when the post-write failure also breaks the restore, the operator must learn that the
/// tree no longer matches its committed content — the message reaches stderr through `print_error`.
#[test]
#[cfg_attr(not(unix), ignore)]
fn a_failed_restore_is_reported_with_its_path_and_the_risk() {
    use std::os::unix::fs::PermissionsExt;

    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("restore-fail-rollback");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();

    // The commit fails *and* replaces the manifest with a directory, so restoring its bytes cannot
    // succeed: the rollback failure has to be reported, not swallowed.
    let hook_path = fixture.dir.join(".git/hooks/pre-commit");
    std::fs::write(
        &hook_path,
        "#!/bin/sh\nrm -f package.json\nmkdir -p package.json\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook_path, std::fs::Permissions::from_mode(0o755)).unwrap();

    let cfg = common::load_config(fixture);
    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).unwrap_err();
    let message = err.to_string();

    assert!(
        matches!(err, cutver::bump::Error::RollbackFailed { .. }),
        "expected RollbackFailed, got {err:?}"
    );
    assert!(
        message.contains("package.json"),
        "the message must name the path that could not be restored: {message}"
    );
    assert!(
        message.contains("Rollback failed"),
        "the message must say the rollback failed: {message}"
    );
}

/// S1: `--channel` reaches the release a `bump` cuts, not only the plan, and the dry run reports the
/// version a real run would tag — the same transition, said in words, as `cutver plan` renders.
#[test]
fn bump_dry_run_reports_the_channel_it_would_release_on() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("dry-run-channel");
    write_fixture(&guard, "[preflight]\ncheck = \"true\"");
    let fixture = guard.fixture();

    let output = cutver_command(&fixture.dir)
        .args(["release", "bump", "minor", "--dry-run", "--json", "--channel", "alpha"])
        .output()
        .expect("failed to execute cutver bump --dry-run --json");
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim()).expect("one JSON object");
    assert_eq!(report["version"], "1.3.0-alpha.1", "{report}");
    assert_eq!(report["tag"], "v1.3.0-alpha.1", "{report}");
    assert_eq!(report["released"], false, "a dry run publishes nothing: {report}");

    let tree = cutver_command(&fixture.dir)
        .args(["release", "bump", "minor", "--dry-run", "--channel", "alpha"])
        .output()
        .expect("failed to execute cutver bump --dry-run");
    let stdout = String::from_utf8_lossy(&tree.stdout);
    assert!(
        stdout.contains("Release Plan: 1.2.3 -> 1.3.0-alpha.1"),
        "the tree reports the version it would cut: {stdout}"
    );
    assert!(
        stdout.contains("channel: stable -> alpha"),
        "the tree names the transition: {stdout}"
    );
}

/// D1 and D1a: `--channel stable` with no level named, on a version that is already a release, asks
/// for the version the repository already carries. It is a reported no-op — exit `0`, no file, no
/// commit, no tag — on the rehearsal and on a real run alike, so the `stable` entry of a channel
/// matrix can be re-run without cutting a release nobody asked for.
#[test]
fn a_promotion_request_on_a_release_reports_a_no_op_and_writes_nothing() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("promotion-noop");
    write_fixture(&guard, "[preflight]\ncheck = \"true\"");
    let fixture = guard.fixture();

    let dry = cutver_command(&fixture.dir)
        .args(["release", "bump", "--dry-run", "--channel", "stable"])
        .output()
        .expect("failed to execute cutver bump --dry-run --channel stable");
    assert!(
        dry.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&dry.stderr)
    );
    let stdout = String::from_utf8_lossy(&dry.stdout);
    assert!(
        stdout.contains("Release Plan: 1.2.3 -> 1.2.3"),
        "the rehearsal reports the version it leaves the workspace on: {stdout}"
    );
    assert!(
        stdout.contains("No-op") && stdout.contains("nothing"),
        "the tree says nothing would be released: {stdout}"
    );

    let head_before = head_of(fixture);
    let real = cutver_command(&fixture.dir)
        .args(["release", "bump", "--channel", "stable"])
        .output()
        .expect("failed to execute cutver bump --channel stable");
    assert!(
        real.status.success(),
        "a no-op is not an error, because that would make every caller branch on the current \
         version; stderr:\n{}",
        String::from_utf8_lossy(&real.stderr)
    );
    let real_stdout = String::from_utf8_lossy(&real.stdout);
    assert!(
        real_stdout.contains("No-op") && real_stdout.contains("nothing"),
        "the real run says so too: {real_stdout}"
    );
    assert!(
        real_stdout.contains("tag: v1.2.3 [SKIPPED]"),
        "the tag it did not create is reported as skipped: {real_stdout}"
    );
    // The machine surface of the same run: it says it did not release, and reports the version, the
    // tag and the empty commit it really has (#326 D1a, one authority with the CI channel).
    let json = cutver_command(&fixture.dir)
        .args(["release", "bump", "--channel", "stable", "--json"])
        .output()
        .expect("failed to execute cutver bump --channel stable --json");
    assert!(
        json.status.success(),
        "stderr:
{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&json.stdout).trim()).expect("one JSON object");
    assert_eq!(report["released"], false, "a no-op published nothing: {report}");
    assert_eq!(report["version"], "1.2.3", "the version it already carries: {report}");
    assert_eq!(report["tag"], "v1.2.3", "{report}");
    assert_eq!(report["commit"], "", "no commit was created: {report}");

    assert_versions_at_123(fixture);
    assert_eq!(commit_count(fixture), 1, "no release commit was created");
    assert_eq!(head_of(fixture), head_before, "HEAD did not move");
    assert!(!tag_exists(fixture, "v1.2.3"), "no tag was created");
}

/// The commit `HEAD` names, as `git rev-parse` prints it.
fn head_of(fixture: &Fixture) -> String {
    String::from_utf8_lossy(&run_git(&fixture.dir, &["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string()
}
