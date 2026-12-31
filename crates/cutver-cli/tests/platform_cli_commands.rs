//! Integration tests for ADR-0023 platform CLI verbs (manifest diff, release apply/verify, gate inspect/trust, config schema).

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cutver")
}

fn run_git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .expect("git must be installed");
    assert!(status.success(), "git {args:?} failed with {status}");
}

fn git_stdout(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git must be installed");
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn cutver_json(dir: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(bin())
        .current_dir(dir)
        .env_remove("GITHUB_ACTIONS")
        .args(args)
        .output()
        .expect("run cutver");
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!(
            "expected JSON stdout for {args:?} (exit {code}): {e}\nstdout:\n{stdout}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (code, parsed)
}

fn setup_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run_git(root, &["init", "-b", "main", "-q"]);
    run_git(root, &["config", "user.name", "Alice"]);
    run_git(root, &["config", "user.email", "alice@example.com"]);

    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    fs::write(root.join("CHANGELOG.md"), "# Changelog\n\n## v1.0.0\n\n- init\n").unwrap();
    fs::write(
        root.join("cutver.toml"),
        "[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\nprimary = true\n\n[changelog]\npath = \"CHANGELOG.md\"\n\n[git]\ntag_prefix = \"v\"\nrequire_clean_tree = true\n\n[gates]\nrequire = [\"ci\"]\n",
    )
    .unwrap();
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "chore: init", "-q"]);
    run_git(root, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);

    fs::write(root.join("lib.rs"), "pub fn run() {}\n").unwrap();
    run_git(root, &["add", "lib.rs"]);
    run_git(
        root,
        &[
            "commit",
            "-m",
            "feat: add run\n\nNO-BREAKING-CHANGE: purely additive API",
            "-q",
        ],
    );
    dir
}

#[test]
fn manifest_diff_and_config_schema_work_without_mutating_disk() {
    let dir = setup_repo();
    let root = dir.path();

    let (code, diff) = cutver_json(root, &["manifest", "diff", "1.2.0", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(diff["target"], "1.2.0");
    assert!(
        diff["diffs"][0]["unified"]
            .as_str()
            .unwrap()
            .contains("+version = \"1.2.0\"")
    );
    assert!(fs::read_to_string(root.join("Cargo.toml")).unwrap().contains("1.0.0"));

    let (code, schema) = cutver_json(root, &["config", "schema", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(schema["$schema"], "https://json-schema.org/draft/2020-12/schema");
    assert!(schema["$defs"]["EventEnvelope"].is_object());
}

#[test]
fn gate_inspect_trust_and_release_verify_work_end_to_end() {
    let dir = setup_repo();
    let root = dir.path();
    let head = git_stdout(root, &["rev-parse", "HEAD"]);

    // Missing required gate causes `release verify` to exit 1.
    let (code, before) = cutver_json(root, &["release", "verify", "--json"]);
    assert_eq!(code, 1);
    assert_eq!(before["ok"], false);
    assert_eq!(before["missing_gates"], serde_json::json!(["ci"]));

    let (code, _) = cutver_json(
        root,
        &[
            "gate",
            "attest",
            "ci",
            "--commit",
            &head,
            "--conclusion",
            "success",
            "--json",
        ],
    );
    assert_eq!(code, 0);

    let (code, inspected) = cutver_json(root, &["gate", "inspect", "ci", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(inspected["gate"], "ci");
    assert_eq!(inspected["conclusion"], "success");
    assert_eq!(inspected["signed"], false);

    let (code, trust) = cutver_json(root, &["gate", "trust", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(trust["configured"], false);

    let (code, after) = cutver_json(root, &["release", "verify", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(after["ok"], true);
    assert_eq!(after["missing_gates"], serde_json::json!([]));
}

#[test]
fn release_apply_refuses_wrong_digest_and_accepts_matching_digest_dry_run() {
    let dir = setup_repo();
    let root = dir.path();

    let wrong = "0".repeat(64);
    let out = Command::new(bin())
        .current_dir(root)
        .args([
            "release",
            "apply",
            "minor",
            "--digest",
            &wrong,
            "--dry-run",
            "--json",
            "--no-ci",
        ])
        .output()
        .expect("run cutver");
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    let err: Value = serde_json::from_str(stderr.trim())
        .unwrap_or_else(|e| panic!("JSON error envelope on stderr: {e}\nstderr:\n{stderr}"));
    assert!(err["error"]["message"].as_str().unwrap().contains("digest mismatch"));

    let cfg = cutver_core::config::load(root.join("cutver.toml")).expect("load config");
    let planned = cutver_core::engine::CutverEngine::system()
        .plan_release(&cfg, cutver_core::bump::BumpLevel::Minor, None, None, None)
        .expect("plan");
    let digest = planned.digest().to_string();

    let (code, applied) = cutver_json(
        root,
        &["release", "apply", "minor", "--digest", &digest, "--dry-run", "--json"],
    );
    assert_eq!(code, 0);
    assert_eq!(applied["version"], "1.1.0");
    assert_eq!(applied["released"], false);
}

#[test]
fn events_jsonl_config_migrate_completions_and_changelog_render_work() {
    let dir = setup_repo();
    let root = dir.path();

    // `--events jsonl` emits EventEnvelope lines on stderr while stdout remains pure JSON.
    let out = Command::new(bin())
        .current_dir(root)
        .env_remove("GITHUB_ACTIONS")
        .args(["release", "verify", "--json", "--events", "jsonl"])
        .output()
        .expect("run cutver");
    assert_eq!(out.status.code(), Some(1));
    let stdout_doc: Value =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).expect("pure JSON stdout");
    assert_eq!(stdout_doc["ok"], false);
    let stderr_lines: Vec<Value> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("valid JSONL event on stderr"))
        .collect();
    assert!(stderr_lines.len() >= 2);
    assert_eq!(stderr_lines[0]["event"]["kind"], "run_started");

    let (code, mig) = cutver_json(root, &["config", "migrate", "--dry-run", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(mig["clean"], true);
    assert_eq!(mig["dry_run"], true);

    let bash = Command::new(bin())
        .args(["config", "completions", "bash"])
        .output()
        .expect("completions bash");
    assert!(bash.status.success());
    assert!(String::from_utf8_lossy(&bash.stdout).contains("complete -F _cutver cutver"));

    let ps = Command::new(bin())
        .args(["config", "completions", "powershell"])
        .output()
        .expect("completions powershell");
    assert!(ps.status.success());
    assert!(String::from_utf8_lossy(&ps.stdout).contains("Register-ArgumentCompleter"));

    let (code, rendered) = cutver_json(root, &["changelog", "render", "1.1.0", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(rendered["version"], "1.1.0");
    assert_eq!(rendered["commit_count"], 1);
    assert!(rendered["rendered"].as_str().unwrap().contains("add run"));
    assert!(
        !fs::read_to_string(root.join("CHANGELOG.md")).unwrap().contains("1.1.0"),
        "changelog render must never write disk"
    );
}

#[test]
fn plugin_verify_and_check_match_feature_gate() {
    let dir = setup_repo();
    let root = dir.path();

    let out = Command::new(bin())
        .current_dir(root)
        .args(["plugin", "verify", "--json", "--no-ci"])
        .output()
        .expect("plugin verify");

    if cfg!(feature = "plugins") {
        assert_eq!(out.status.code(), Some(0));
        let doc: Value = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).expect("JSON stdout");
        assert_eq!(doc["ok"], true);
        assert_eq!(doc["checked"], 0);
    } else {
        assert_eq!(out.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&out.stderr);
        let err: Value = serde_json::from_str(stderr.trim()).expect("JSON error envelope");
        assert!(err["error"]["message"].as_str().unwrap().contains("plugins"));
    }

    let check = Command::new(bin())
        .current_dir(root)
        .args(["plugin", "check", "--json", "--no-ci"])
        .output()
        .expect("plugin check");
    if cfg!(feature = "plugins") {
        assert_eq!(check.status.code(), Some(0));
    } else {
        assert_eq!(check.status.code(), Some(1));
    }
}
