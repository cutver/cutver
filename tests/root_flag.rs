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
        .args(["init", "--root"])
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
        .args(["init"])
        .output()
        .expect("failed to run cutver");
    assert!(without.status.success(), "{}", String::from_utf8_lossy(&without.stderr));
    assert!(
        Path::new(&nowhere.dir).join("cutver.toml").is_file(),
        "without --root, `init` still initializes the process working directory"
    );
}
