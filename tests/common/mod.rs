#![allow(dead_code)]

pub mod ci;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The three variables the CI output channel reads (#326 4A).
pub const CI_VARIABLES: [&str; 3] = ["GITHUB_ACTIONS", "GITHUB_OUTPUT", "GITHUB_STEP_SUMMARY"];

/// A `cutver` process for `dir` with the CI channel's inputs removed: the hermetic default.
///
/// A runner exports `GITHUB_ACTIONS`, `GITHUB_OUTPUT` and `GITHUB_STEP_SUMMARY` for its own steps,
/// so a suite that inherited them would annotate every expected failure and fill the runner's real
/// sinks from a test. Every suite spawns the binary through this helper; `tests/ci_output.rs` sets
/// the variables again on the returned command to prove what the channel does when they are there.
pub fn cutver_command(dir: impl AsRef<Path>) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cutver"));
    command.current_dir(dir.as_ref());
    for name in CI_VARIABLES {
        command.env_remove(name);
    }
    command
}

/// Runs `cutver` in the fixture's directory and parses the one JSON object it prints on stdout.
///
/// The argv arrives whole, so an invocation stays on the line the test wrote it on however many words
/// its noun and verb take: `tests/e2e_plan.rs` reads six documents whose call would otherwise have to
/// wrap, and that suite is at its recorded line budget (`tests/source_line_budget.rs`).
pub fn cutver_json(fixture: &Fixture, args: &[&str]) -> serde_json::Value {
    let output = cutver_command(&fixture.dir)
        .args(args)
        .output()
        .expect("failed to execute the cutver binary");
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.trim()).unwrap_or_else(|err| panic!("stdout must be one JSON object: {text:?}: {err}"))
}

/// A per-test working tree.
///
/// Pillar IV.1: each fixture owns a `tempfile::TempDir`, so two tests scheduled concurrently never
/// share a directory, cleanup is automatic, and nothing is named after the process id. `dir` stays a
/// plain `PathBuf` copy of the temp-dir path, because every helper takes absolute paths.
pub struct Fixture {
    pub dir: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Fixture {
    pub fn new(name: &str) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("cutver-e2e-{name}-"))
            .tempdir()
            .expect("failed to create a fixture temp dir");
        let dir = tmp.path().to_path_buf();
        fs::create_dir_all(&dir).unwrap();
        Self { dir, _tmp: tmp }
    }

    pub fn write(&self, path: impl AsRef<Path>, content: &str) {
        let path = self.dir.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    pub fn read(&self, path: impl AsRef<Path>) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap()
    }
}

pub struct FixtureGuard {
    fixture: Fixture,
}

/// The test-facing handle for a fixture.
///
/// It no longer switches the process CWD: that switch was process-global, so a test that resolved a
/// relative path could observe another test's directory. Everything a test needs is reachable from
/// `fixture()` as an absolute path.
impl FixtureGuard {
    pub fn new(name: &str) -> Self {
        Self {
            fixture: Fixture::new(name),
        }
    }

    pub fn fixture(&self) -> &Fixture {
        &self.fixture
    }
}

/// The release date every suite hands the bump pipeline (#288 S3).
///
/// A fixed value, deliberately not a second `SystemTime::now()`: the engine stamps the date it is
/// given, so a date assertion is equality against this constant. A regression that stamps the wall
/// clock fails it even though the bytes still look like a date.
pub const RELEASE_DATE: &str = "2031-07-04";

pub fn git_available() -> bool {
    Command::new("git")
        .args(["--version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn run_git(repo: impl AsRef<Path>, args: &[&str]) -> Output {
    Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .expect("git command failed to run")
}

pub fn run_git_ok(repo: impl AsRef<Path>, args: &[&str]) {
    let out = run_git(repo, args);
    assert!(
        out.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
}

pub fn init_git_repo(fixture: &Fixture) {
    let dir = &fixture.dir;
    run_git_ok(dir, &["init"]);
    run_git_ok(dir, &["config", "user.email", "test@example.com"]);
    run_git_ok(dir, &["config", "user.name", "Test User"]);
    run_git_ok(dir, &["config", "commit.gpgsign", "false"]);
    run_git_ok(dir, &["config", "tag.gpgsign", "false"]);
    // Keep the fixture quiescent. `git commit` triggers automatic maintenance, and on macOS it detaches
    // (`maintenance.autoDetach` defaults to true there, while Windows git does not): the background process
    // holds `.git/objects/maintenance.lock` and removes it moments later. Any test that snapshots the
    // workspace right after `initial_commit` would race it, and the delta would look like a mutation.
    run_git_ok(dir, &["config", "maintenance.autoDetach", "false"]);
    run_git_ok(dir, &["config", "gc.auto", "0"]);
}

pub fn initial_commit(fixture: &Fixture) {
    run_git_ok(&fixture.dir, &["add", "-A"]);
    // `init` is deliberately not a conventional commit. #307 asks a `minor` or `major` release to
    // declare what it does about compatibility, but a range starts at the previous tag, so this
    // commit is never inside a tagged range and a declaration here would buy nothing — while a
    // conventional message would render a section ("chore" renders Maintenance) in every fixture
    // whose range does include it, changing what those tests read. A fixture that tags and then
    // bumps over feature commits declares in those commits; `tests/breaking_change_declaration.rs`
    // is the only suite that exercises the guard itself.
    run_git_ok(&fixture.dir, &["commit", "-m", "init", "-q"]);
}

pub fn commit_count(fixture: &Fixture) -> usize {
    let out = run_git(&fixture.dir, &["rev-list", "--count", "HEAD"]);
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
}

pub fn tag_exists(fixture: &Fixture, tag: &str) -> bool {
    let out = run_git(&fixture.dir, &["tag", "-l", tag]);
    !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

pub fn is_annotated_tag(fixture: &Fixture, tag: &str) -> bool {
    let out = run_git(
        &fixture.dir,
        &["for-each-ref", "--format=%(objecttype)", &format!("refs/tags/{tag}")],
    );
    String::from_utf8_lossy(&out.stdout).trim() == "tag"
}

pub fn head_commit_message(fixture: &Fixture) -> String {
    let out = run_git(&fixture.dir, &["log", "-1", "--pretty=%s"]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn head_commit_files(fixture: &Fixture) -> Vec<String> {
    let out = run_git(
        &fixture.dir,
        &["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"],
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub const PACKAGE_JSON: &str = r#"{
  "name": "cutver-e2e",
  "version": "1.2.3"
}
"#;

pub const CARGO_TOML: &str = r#"[package]
name = "cutver-e2e"
version = "1.2.3"
edition = "2024"
"#;

pub const CARGO_LOCK: &str = r#"version = 4

[[package]]
name = "cutver-e2e"
version = "1.2.3"
"#;

pub const BUN_LOCK: &str = r#"{
  "lockfileVersion": 1,
  "workspaces": {
    "": { "name": "cutver-e2e", "version": "1.2.3" }
  }
}
"#;

pub const UV_LOCK: &str = r#"version = 1

[[package]]
name = "cutver-e2e"
version = "1.2.3"
source = { editable = "." }
"#;

pub const GRADLE_KTS: &str = r#"plugins {
    id("com.android.application")
}

android {
    defaultConfig {
        versionName "1.2.3"
        versionCode 42
        applicationId = "com.example.app"
    }
}
"#;

pub const CHANGELOG_MD: &str = r#"# Changelog

All notable changes to this project will be documented in this file.
"#;

pub fn base_cutver_toml(preflight: &str) -> String {
    format!(
        r#"[version]
current_source = "package.json"

[[manifest]]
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

{preflight}

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "v"
require_clean_tree = true
"#
    )
}

pub fn write_fixture(guard: &FixtureGuard, preflight: &str) {
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("android/build.gradle.kts", GRADLE_KTS);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write("cutver.toml", &base_cutver_toml(preflight));
    init_git_repo(fixture);
    initial_commit(fixture);
}

/// Load the fixture's `cutver.toml` by absolute path.
///
/// The process CWD is never a fixture, so a relative path here would resolve against whatever
/// directory the test binary inherited.
pub fn load_config(fixture: &Fixture) -> cutver::config::Config {
    cutver::config::load(fixture.dir.join("cutver.toml"))
        .unwrap_or_else(|e| panic!("fixture cutver.toml did not load: {e}"))
}

pub fn assert_versions_at_123(fixture: &Fixture) {
    assert!(fixture.read("package.json").contains("\"version\": \"1.2.3\""));
    assert!(fixture.read("Cargo.toml").contains("version = \"1.2.3\""));
    let gradle = fixture.read("android/build.gradle.kts");
    assert!(gradle.contains("versionName \"1.2.3\"") && gradle.contains("versionCode 42"));
}

pub fn assert_bumped(fixture: &Fixture, release_date: &str) {
    assert!(fixture.read("package.json").contains("\"version\": \"1.3.0\""));
    assert!(fixture.read("Cargo.toml").contains("version = \"1.3.0\""));
    let gradle = fixture.read("android/build.gradle.kts");
    assert!(gradle.contains("versionName \"1.3.0\"") && gradle.contains("versionCode 43"));
    let changelog = fixture.read("CHANGELOG.md");
    assert_release_heading(&changelog, "v1.3.0", release_date);
}

/// Assert the changelog carries a release heading for `version` dated the day the run supplied.
///
/// Equality against the value the test handed the pipeline (#288 S5), never against a second
/// `SystemTime::now()` read — two reads can straddle midnight and fail a render that was correct —
/// and never against the shape of a date: a run that stamps the wrong day still renders a plausible
/// `YYYY-MM-DD`, which is exactly the regression #259 shipped once.
pub fn assert_release_heading(changelog: &str, version: &str, release_date: &str) {
    assert_eq!(
        release_heading_date(changelog, version),
        release_date,
        "the release heading must carry the date the run was given:\n{changelog}"
    );
}

/// The date the render wrote into the release heading for `version`.
///
/// Read back from the rendered bytes: the heading is where a release's date is observable, and
/// [`assert_release_heading`] compares it with the value the test supplied.
pub fn release_heading_date<'a>(changelog: &'a str, version: &str) -> &'a str {
    let prefix = format!("## [{version}] - ");
    let line = changelog
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no `{prefix}<date>` heading in the rendered changelog:\n{changelog}"));
    let date = line[prefix.len()..].trim();
    assert!(
        is_iso_date(date),
        "release heading date `{date}` is not YYYY-MM-DD:\n{changelog}"
    );
    date
}

pub fn is_iso_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
}

/// The keys the release context carries on `cutver changelog latest|show --json`.
///
/// Source of truth: `ReleaseContext`'s hand-written `Serialize` (`crates/cutver-core/src/changelog/context/release.rs`),
/// which registers every key, and the page that enumerates them,
/// `docs/internals/machine-contract-surfaces.md` § `changelog latest --json`
/// (`tests/changelog_context_docs.rs` keeps the two in step, in both directions).
///
/// Three pairs are deliberate aliases for templates (`owner`/`repo_owner`, `repo`/`repo_name`,
/// `project`/`project_name`), so `owner`, `repo` and `project` are pinned even though they duplicate
/// a value: a template that reads them breaks if they go.
///
/// `schemaVersion` is not listed here because every surface carries it first; the documentation test
/// expects it in the same table, so the page is checked for all 37 keys the object emits.
pub const CHANGELOG_CONTEXT_KEYS: [&str; 36] = [
    "version",
    "previous_version",
    "tag",
    "previous_tag",
    "date",
    "compare_url",
    "repository",
    "features",
    "fixes",
    "breaking",
    "perf",
    "refactor",
    "docs",
    "maintenance",
    "other",
    "all_changes",
    "commits",
    "sections",
    "contributors",
    "first_time_contributors",
    "major",
    "minor",
    "patch",
    "is_prerelease",
    "prerelease",
    "build",
    "year",
    "month",
    "day",
    "repo_owner",
    "owner",
    "repo_name",
    "repo",
    "forge",
    "project_name",
    "project",
];
