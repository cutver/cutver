//! End-to-end tests for `cutver release bump --defer-publish --no-push` (`#505` T1, S2, ADR-0011).
//!
//! Proves that:
//! 1. `--no-push` without `--defer-publish` fails closed (both human and `--json` error envelope)
//!    before modifying files, commits, or tags.
//! 2. `--defer-publish --no-push` runs `[preflight]`, `[hooks]`, manifest rewrites, changelog, and
//!    creates the local release commit while emitting `--json` and `--report`, skips `[needs.push]`
//!    and pushes zero refs to `origin`, and leaves `cutver.toml`'s `[publish] push = true` intact so
//!    Phase B (`cutver release publish`) pushes the tag once the commit lands on `origin`.
//! 3. `--defer-publish --no-push` still enforces `[git] require_branch`.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempRepo {
    dir: PathBuf,
    remote: PathBuf,
}

impl TempRepo {
    fn new(label: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!("cutver-no-push-{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("work");
        let remote = base.join("origin.git");
        std::fs::create_dir_all(&dir).expect("create work dir");
        std::fs::create_dir_all(&remote).expect("create remote dir");
        let repo = Self { dir, remote };
        repo.init();
        repo
    }

    fn write(&self, rel: &str, content: &str) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(path, content).expect("write file");
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).expect("read file")
    }

    fn git_in(&self, cwd: &PathBuf, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(cwd)
            .args(args)
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.dir, args)
    }

    fn cutver(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_cutver"));
        cmd.arg("--root").arg(&self.dir).arg("--no-ci").args(args);
        cmd.env_remove("CUTVER_TEST_PUSH_TOKEN");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.output().expect("spawn cutver")
    }

    fn init(&self) {
        self.git_in(&self.remote, &["init", "--bare", "-q"]);
        self.write(
            "package.json",
            "{\n  \"name\": \"pr-demo\",\n  \"version\": \"1.2.3\"\n}\n",
        );
        self.write(
            "CHANGELOG.md",
            "# Changelog\n\n## [1.2.3] - 2026-01-01\n\n### Features\n\n- Initial release\n",
        );
        self.write(
            "cutver.toml",
            r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"

[git]
tag_prefix = "v"
require_clean_tree = true
require_branch = "main"

[publish]
push = true

[needs.push]
env = ["CUTVER_TEST_PUSH_TOKEN"]
"#,
        );
        self.git(&["init", "-q"]);
        self.git(&["config", "user.email", "release@example.com"]);
        self.git(&["config", "user.name", "Release Bot"]);
        self.git(&["checkout", "-B", "main"]);
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", "chore: initial commit"]);
        self.git(&["tag", "-a", "v1.2.3", "-m", "Release 1.2.3"]);
        self.git(&["remote", "add", "origin", &self.remote.to_string_lossy()]);
        self.git(&["push", "-q", "-u", "origin", "main", "--tags"]);

        self.write("README.md", "hello\n");
        self.git(&["add", "README.md"]);
        self.git(&[
            "commit",
            "-q",
            "-m",
            "feat(pr): add release-pr support",
            "-m",
            "NO-BREAKING-CHANGE: additive flag",
        ]);
        self.git(&["push", "-q", "origin", "main"]);
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        if let Some(base) = self.dir.parent() {
            let _ = std::fs::remove_dir_all(base);
        }
    }
}

#[test]
fn no_push_without_defer_publish_fails_closed_in_human_and_json_modes() {
    let repo = TempRepo::new("requires-defer");
    let head_before = repo.git(&["rev-parse", "HEAD"]);
    let remote_before = repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]);

    // 1. Human mode refuses with exit 1 and actionable message.
    let human = repo.cutver(&["release", "bump", "patch", "--no-push"], &[]);
    assert_eq!(human.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(
        stderr.contains("--no-push") && stderr.contains("--defer-publish"),
        "expected refusal naming both flags, got: {stderr}"
    );

    // 2. JSON mode emits the documented stderr error envelope and nothing on stdout.
    let machine = repo.cutver(&["release", "bump", "patch", "--no-push", "--json"], &[]);
    assert_eq!(machine.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&machine.stdout).trim().is_empty());
    let envelope: Value =
        serde_json::from_str(String::from_utf8_lossy(&machine.stderr).trim()).expect("valid JSON stderr");
    assert_eq!(envelope["schemaVersion"], 1);
    assert_eq!(envelope["error"]["code"], "bump");
    assert_eq!(envelope["error"]["exitCode"], 1);
    assert!(
        envelope["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("--defer-publish")
    );

    // Nothing was mutated locally or remotely.
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head_before);
    assert_eq!(
        repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]),
        remote_before
    );
    assert!(repo.git(&["tag", "--list", "v1.2.4"]).is_empty());
}

#[test]
fn defer_publish_no_push_cuts_locally_without_pushing_and_phase_b_still_pushes_tag() {
    let repo = TempRepo::new("local-cut");
    let remote_head_before = repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]);
    let report_path = repo.dir.parent().expect("parent").join("release-report.json");
    let report_str = report_path.to_string_lossy().to_string();

    // CUTVER_TEST_PUSH_TOKEN is deliberately unset: `--no-push` must not require `[needs.push]`.
    let out = repo.cutver(
        &[
            "release",
            "bump",
            "minor",
            "--defer-publish",
            "--no-push",
            "--json",
            "--report",
            &report_str,
        ],
        &[],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "bump --defer-publish --no-push failed: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );

    let stdout_json: Value =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).expect("valid JSON stdout");
    let report_json: Value = serde_json::from_str(std::fs::read_to_string(&report_path).expect("read report").trim())
        .expect("valid report JSON");
    assert_eq!(stdout_json, report_json);
    assert_eq!(stdout_json["schemaVersion"], 1);
    assert_eq!(stdout_json["released"], true);
    assert_eq!(stdout_json["deferred"], true);
    assert_eq!(stdout_json["version"], "1.3.0");
    assert_eq!(stdout_json["tag"], "v1.3.0");
    assert!(stdout_json["publish_push_command"].is_null());
    assert_eq!(stdout_json["manifests"][0]["from"], "1.2.3");
    assert_eq!(stdout_json["manifests"][0]["to"], "1.3.0");
    assert_eq!(stdout_json["changelog_path"], "CHANGELOG.md");

    // Local commit landed, manifest and changelog updated, ZERO refs pushed, ZERO tags created.
    let release_sha = repo.git(&["rev-parse", "HEAD"]);
    assert_ne!(release_sha, remote_head_before);
    assert_eq!(
        repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]),
        remote_head_before,
        "origin/main must remain untouched when --no-push is set"
    );
    assert!(repo.git(&["tag", "--list", "v1.3.0"]).is_empty());
    assert!(repo.read("package.json").contains("\"1.3.0\""));
    assert!(repo.read("CHANGELOG.md").contains("## [v1.3.0]"));
    assert!(
        repo.read("cutver.toml").contains("push = true"),
        "cutver.toml must keep `[publish] push = true` unchanged"
    );

    // Simulate Release PR merge onto main, then run Phase B `cutver release publish`.
    repo.git(&["push", "-q", "origin", "main"]);
    let pub_out = repo.cutver(
        &[
            "release",
            "publish",
            "--tag",
            "v1.3.0",
            "--commit",
            &release_sha,
            "--json",
        ],
        &[("CUTVER_TEST_PUSH_TOKEN", "present")],
    );
    assert_eq!(
        pub_out.status.code(),
        Some(0),
        "Phase B release publish failed: stderr={}",
        String::from_utf8_lossy(&pub_out.stderr)
    );
    assert_eq!(repo.git(&["tag", "--list", "v1.3.0"]), "v1.3.0");
    assert_eq!(repo.git_in(&repo.remote, &["tag", "--list", "v1.3.0"]), "v1.3.0");
}

#[test]
fn defer_publish_no_push_still_enforces_require_branch() {
    let repo = TempRepo::new("branch-guard");
    repo.git(&["checkout", "-q", "-b", "feature/not-main"]);
    let head_before = repo.git(&["rev-parse", "HEAD"]);

    let out = repo.cutver(&["release", "bump", "patch", "--defer-publish", "--no-push"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head_before);
}

#[test]
fn defer_publish_no_push_enforces_release_notes_and_passes_when_phase_a_seeds_notes() {
    let repo = TempRepo::new("notes-seed");
    let mut cfg = repo.read("cutver.toml");
    cfg.push_str("\n[release_notes]\nsince = \"v1.2.3\"\n");
    repo.write("cutver.toml", &cfg);
    repo.write(".github/releases/v1.2.3.md", "## v1.2.3\n\nInitial release.\n");
    repo.git(&["add", "cutver.toml", ".github/releases/v1.2.3.md"]);
    repo.git(&["commit", "-q", "-m", "chore: enable release_notes gate"]);
    repo.git(&["push", "-q", "origin", "main"]);

    let remote_head_before = repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]);

    // 1. Without `.github/releases/v1.3.0.md`, `--defer-publish --no-push` fails closed (P3 / D2).
    let blocked = repo.cutver(
        &["release", "bump", "minor", "--defer-publish", "--no-push", "--json"],
        &[],
    );
    assert_eq!(blocked.status.code(), Some(1));
    let err_env: Value =
        serde_json::from_str(String::from_utf8_lossy(&blocked.stderr).trim()).expect("valid JSON error");
    assert_eq!(err_env["error"]["code"], "bump");
    assert!(
        err_env["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains(".github/releases/v1.3.0.md")
    );

    // 2. Phase A runs `release plan --json`, seeds `.github/releases/<tag>.md` from `plan.notes`,
    //    commits the draft notes so the tree stays clean, and re-runs `bump --defer-publish --no-push`.
    let plan_out = repo.cutver(&["release", "plan", "minor", "--json"], &[]);
    assert_eq!(plan_out.status.code(), Some(0));
    let plan: Value = serde_json::from_str(String::from_utf8_lossy(&plan_out.stdout).trim()).expect("plan JSON");
    let tag = plan["tag"].as_str().expect("tag");
    let notes = plan["notes"].as_str().expect("notes");
    assert_eq!(tag, "v1.3.0");
    assert!(!notes.trim().is_empty());

    let notes_rel = format!(".github/releases/{tag}.md");
    repo.write(&notes_rel, &format!("{notes}\n"));
    repo.git(&["add", &notes_rel]);
    repo.git(&["commit", "-q", "-m", &format!("chore(release): draft notes for {tag}")]);

    let bump_out = repo.cutver(
        &["release", "bump", "minor", "--defer-publish", "--no-push", "--json"],
        &[],
    );
    assert_eq!(
        bump_out.status.code(),
        Some(0),
        "seeded notes must pass bump --defer-publish --no-push: stderr={}",
        String::from_utf8_lossy(&bump_out.stderr)
    );
    let bump_json: Value = serde_json::from_str(String::from_utf8_lossy(&bump_out.stdout).trim()).expect("bump JSON");
    assert_eq!(bump_json["released"], true);
    assert_eq!(bump_json["deferred"], true);
    assert_eq!(bump_json["tag"], "v1.3.0");
    assert_eq!(
        repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]),
        remote_head_before,
        "origin/main must remain untouched before PR merge"
    );

    // 3. Simulate PR merge + Phase B `release publish` + `doctor --check-changelog --check-notes`.
    repo.git(&["push", "-q", "origin", "main"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let notes_abs = repo.dir.join(&notes_rel).to_string_lossy().to_string();
    let pub_out = repo.cutver(
        &[
            "release",
            "publish",
            "--tag",
            "v1.3.0",
            "--commit",
            &head,
            "--notes-file",
            &notes_abs,
            "--json",
        ],
        &[("CUTVER_TEST_PUSH_TOKEN", "present")],
    );
    assert_eq!(
        pub_out.status.code(),
        Some(0),
        "Phase B publish failed: stderr={}",
        String::from_utf8_lossy(&pub_out.stderr)
    );
    let doc_out = repo.cutver(&["doctor", "--check-changelog", "--check-notes", "--json"], &[]);
    assert_eq!(
        doc_out.status.code(),
        Some(0),
        "doctor after Phase B must be clean: stdout={} stderr={}",
        String::from_utf8_lossy(&doc_out.stdout),
        String::from_utf8_lossy(&doc_out.stderr)
    );
}

#[test]
fn defer_publish_no_push_still_enforces_minor_compatibility_declaration() {
    let repo = TempRepo::new("compat-guard");
    // Reset to v1.2.3 and add a `feat:` commit WITHOUT a `NO-BREAKING-CHANGE:` trailer.
    repo.git(&["reset", "--hard", "v1.2.3"]);
    repo.write("EXTRA.md", "new feature\n");
    repo.git(&["add", "EXTRA.md"]);
    repo.git(&["commit", "-q", "-m", "feat(core): undeclared compatibility"]);

    let out = repo.cutver(
        &["release", "bump", "minor", "--defer-publish", "--no-push", "--json"],
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    let err_env: Value = serde_json::from_str(String::from_utf8_lossy(&out.stderr).trim()).expect("valid JSON error");
    assert_eq!(err_env["error"]["code"], "bump");
    assert!(
        err_env["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("NO-BREAKING-CHANGE")
    );
}
