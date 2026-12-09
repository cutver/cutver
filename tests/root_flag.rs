//! The repository the invocation answers about is named, not inherited: `--root <PATH>`.
//!
//! Issue #346 block 3 (the transaction is complete), #326 phase 6 gap 9: until this flag existed, a program
//! driving cutver had to `cd` into the repository, so the root was process state rather than an argument.
//!
//! Every test here runs the binary from a directory that holds no `cutver.toml` and asserts that the command
//! answered about the repository the flag named; two of them then run the same command without the flag from
//! that same directory and assert it fails on discovery, so the flag is provably what made the difference.
//! That is the *No inherited ambient state* shape of `CONTRACT.md` Pillar IV.7.
//!
//! Deliberately portable (no `#![cfg(unix)]`): `gate list` and `init` read the configuration and the
//! filesystem only, so neither test needs a git repository and both run on every leg.

mod common;

use common::*;
use std::path::Path;

const TOML: &str = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[gates]
require = ["smoke"]
"#;

/// A repository with a configuration and one manifest, and a directory beside it that holds neither.
fn repository_and_elsewhere(name: &str) -> (FixtureGuard, Fixture, std::path::PathBuf) {
    let guard = FixtureGuard::new(&format!("{name}-repo"));
    let repo = guard.fixture();
    repo.write("cutver.toml", TOML);
    repo.write("package.json", r#"{"version": "1.2.3"}"#);
    let repo_dir = repo.dir.clone();
    let elsewhere = Fixture::new(&format!("{name}-elsewhere"));
    (guard, elsewhere, repo_dir)
}

fn assert_answered_about(stdout: &str) {
    assert!(
        stdout.contains("smoke"),
        "the report must name the gate the named repository declares, got: {stdout}"
    );
    assert!(
        stdout.contains("cutver.toml"),
        "the report must name the configuration it read, got: {stdout}"
    );
}

#[test]
fn a_root_flag_resolves_a_repository_the_process_does_not_stand_in() {
    let (_guard, elsewhere, repo_dir) = repository_and_elsewhere("root-flag");

    let output = cutver_command(&elsewhere.dir)
        .args(["gate", "list", "--root"])
        .arg(&repo_dir)
        .output()
        .expect("failed to run cutver");
    assert!(
        output.status.success(),
        "`gate list --root <repo>` from a directory with no cutver.toml must succeed, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_answered_about(&String::from_utf8_lossy(&output.stdout));

    // The same command, from the same directory, without the flag: discovery starts at the process
    // working directory, which holds nothing, so the invocation fails instead of answering.
    let without = cutver_command(&elsewhere.dir)
        .args(["gate", "list"])
        .output()
        .expect("failed to run cutver");
    assert_eq!(
        without.status.code(),
        Some(1),
        "without --root the same command must fail on discovery, got {:?}: {}",
        without.status.code(),
        String::from_utf8_lossy(&without.stdout)
    );
    let stderr = String::from_utf8_lossy(&without.stderr);
    assert!(
        stderr.contains("cutver.toml"),
        "the refusal must name what it looked for, got: {stderr}"
    );
    assert!(
        without.stdout.is_empty(),
        "a refusal writes nothing on stdout, got: {}",
        String::from_utf8_lossy(&without.stdout)
    );
}

#[test]
fn a_relative_root_resolves_against_the_process_working_directory() {
    let parent = Fixture::new("root-flag-relative");
    parent.write("repo/cutver.toml", TOML);
    parent.write("repo/package.json", r#"{"version": "1.2.3"}"#);

    let output = cutver_command(&parent.dir)
        .args(["gate", "list", "--root", "repo"])
        .output()
        .expect("failed to run cutver");
    assert!(
        output.status.success(),
        "a relative --root resolves against the working directory, as a relative --config does, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_answered_about(&String::from_utf8_lossy(&output.stdout));
}

#[test]
fn a_root_flag_names_the_directory_init_initializes() {
    let nowhere = Fixture::new("root-flag-init-cwd");
    let target = Fixture::new("root-flag-init-target");
    target.write("package.json", r#"{"version": "1.2.3"}"#);

    let output = cutver_command(&nowhere.dir)
        .args(["config", "init", "--root"])
        .arg(&target.dir)
        .output()
        .expect("failed to run cutver");
    assert!(
        output.status.success(),
        "`init --root <dir>` must initialize the named directory, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        Path::new(&target.dir).join("cutver.toml").is_file(),
        "the configuration must land in the named directory, stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        !Path::new(&nowhere.dir).join("cutver.toml").exists(),
        "nothing may be written to the process working directory"
    );

    // The same run without the flag initializes the working directory instead, which is what `init`
    // has always done: with no flag, no behaviour changes.
    let without = cutver_command(&nowhere.dir)
        .args(["config", "init"])
        .output()
        .expect("failed to run cutver");
    assert!(without.status.success(), "{}", String::from_utf8_lossy(&without.stderr));
    assert!(
        Path::new(&nowhere.dir).join("cutver.toml").is_file(),
        "without --root, `init` still initializes the process working directory"
    );
}

/// S1's "no behaviour change when it is absent", on the one value the flag moved without saying so.
///
/// A relative `--config` was always reported in its absolute spelling: `chapter_5` joined the process
/// working directory before anything read it. `--root` replaced that join with the root, and the
/// no-flag case kept the raw relative path — a silent change to every machine and human line that
/// prints the configuration it edited.
#[test]
fn a_relative_config_without_a_root_keeps_the_absolute_spelling() {
    let parent = Fixture::new("root-flag-config-spelling");
    parent.write("repo/cutver.toml", TOML);
    parent.write("repo/package.json", r#"{"version": "1.2.3"}"#);
    parent.write("elsewhere/unrelated.txt", "this directory holds no cutver.toml");

    let output = cutver_command(parent.dir.join("elsewhere"))
        .args([
            "gate",
            "add",
            "probe",
            "--config",
            "../repo/cutver.toml",
            "--json",
            "--dry-run",
        ])
        .output()
        .expect("failed to run cutver");
    assert!(
        output.status.success(),
        "`gate add --config <relative> --dry-run` must succeed from a sibling directory, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );

    let object: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the report is one JSON object on stdout");
    let reported = object["path"]
        .as_str()
        .expect("the object names the configuration it edits in `path`");
    assert!(
        Path::new(reported).is_absolute(),
        "with no --root, a relative --config keeps the absolute spelling it always had, got: {reported}"
    );
    assert_eq!(
        std::fs::canonicalize(reported).expect("the reported configuration exists"),
        std::fs::canonicalize(parent.dir.join("repo/cutver.toml")).expect("the override target exists"),
        "the reported path must name the configuration the relative --config resolved to"
    );
}

/// S7: `--config`'s relative resolution is one answer for every reader.
///
/// `doctor`, `gate`, `plugin`, `bump` and `plan` resolved a relative override against `--root`; the two
/// read surfaces that load a configuration through their own path — the changelog and `open` — kept
/// handing the raw relative path to the loader, so the same invocation succeeded on one command and
/// failed on the next with "the system cannot find the file specified".
#[test]
fn a_relative_config_resolves_against_the_root_for_the_changelog_too() {
    let parent = Fixture::new("root-flag-changelog-config");
    parent.write("repo/cutver.toml", TOML);
    parent.write("repo/package.json", r#"{"version": "1.2.3"}"#);
    parent.write(
        "repo/CHANGELOG.md",
        "## [1.2.3] - 2026-01-01\n\n### Features\n\n* a body the read must print\n\n## [1.2.2] - 2025-12-01\n\n* older\n",
    );

    let override_args = ["--root", "repo", "--config", "cutver.toml"];

    let output = cutver_command(&parent.dir)
        .args(["changelog", "latest"])
        .args(override_args)
        .output()
        .expect("failed to run cutver");
    assert!(
        output.status.success(),
        "`changelog latest --root repo --config cutver.toml` must resolve the override against the root, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("a body the read must print"),
        "the read must print the entry body, got: {stdout}"
    );

    // The same override on a command that already resolved it: one answer for every reader.
    let doctor = cutver_command(&parent.dir)
        .args(["doctor"])
        .args(override_args)
        .output()
        .expect("failed to run cutver");
    assert!(
        doctor.status.success(),
        "the override `doctor` already accepted must keep working, got {:?}: {}",
        doctor.status.code(),
        String::from_utf8_lossy(&doctor.stderr)
    );
}
