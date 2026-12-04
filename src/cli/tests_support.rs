//! Shared test fixture helpers for the CLI's unit tests, compiled only for tests.
//!
//! This is a copy of the engine's helper, not a re-export: the engine's lives behind `#[cfg(test)]`,
//! so it is not visible from this crate at all — `cargo test` compiles the two crates separately.
//! Publishing a fixture builder from `cutver-core` to save eleven lines would spend the published
//! API on something no consumer outside this repository can use.

use std::path::Path;
use std::process::Command;

/// Initializes a Git repository with signing disabled and a fixed identity, so every test that
/// needs a commit history starts from the same baseline.
pub fn init_test_repo(dir: impl AsRef<Path>) {
    let dir = dir.as_ref();
    let run = |args: &[&str]| {
        let status = Command::new("git")
            .current_dir(dir)
            .args(args)
            .status()
            .expect("failed to execute git");
        assert!(status.success(), "git command failed: {:?}", args);
    };
    run(&["init"]);
    run(&["config", "user.email", "test@example.com"]);
    run(&["config", "user.name", "Test User"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["config", "tag.gpgsign", "false"]);
}
