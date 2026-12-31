//! Integration tests for ADR-0015 (`check.v1`) and ADR-0016 (`publish.v1`).

mod common;

use std::fs;
use std::path::Path;

use common::{FixtureGuard, cutver_command, git_available, init_git_repo, initial_commit};
use serde_json::Value;

fn write_mock_plugin(dir: &Path, name: &str, response_json: &str) -> String {
    #[cfg(windows)]
    {
        let path = dir.join(format!("{name}.cmd"));
        let script = format!("@echo off\r\necho {response_json}\r\n");
        fs::write(&path, script).expect("write mock cmd plugin");
        path.to_string_lossy().replace('\\', "/")
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(format!("{name}.sh"));
        let script = format!("#!/bin/sh\ncat >/dev/null\nprintf '%s\\n' '{response_json}'\n");
        fs::write(&path, script).expect("write mock sh plugin");
        let mut perms = fs::metadata(&path).expect("metadata").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).expect("chmod");
        path.to_string_lossy().replace('\\', "/")
    }
}

fn write_stateful_publisher(dir: &Path, name: &str, log_name: &str) -> (String, std::path::PathBuf) {
    let log_path = dir.join(log_name);
    #[cfg(windows)]
    {
        let path = dir.join(format!("{name}.cmd"));
        let log_win = log_path.to_string_lossy().to_string();
        let script = format!(
            "@echo off\r\n\
             setlocal enabledelayedexpansion\r\n\
             set \"line=\"\r\n\
             set /p \"line=\"\r\n\
             echo !line!>>\"{log_win}\"\r\n\
             echo !line! | findstr /C:\"\\\"operation\\\":\\\"publish\\\"\" >nul && (\r\n\
               echo {{\"registry\":\"crates.io\",\"package\":\"demo\",\"version\":\"1.0.0\",\"status\":\"published\",\"url\":\"https://crates.io/crates/demo/1.0.0\"}}\r\n\
               exit /b 0\r\n\
             )\r\n\
             echo {{\"registry\":\"crates.io\",\"package\":\"demo\",\"version\":\"1.0.0\",\"status\":\"dry_run_ok\"}}\r\n"
        );
        fs::write(&path, script).expect("write stateful cmd publisher");
        (path.to_string_lossy().replace('\\', "/"), log_path)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(format!("{name}.sh"));
        let log_unix = log_path.to_string_lossy().replace('\\', "/");
        let script = format!(
            "#!/bin/sh\n\
             INPUT=$(cat)\n\
             printf '%s\\n' \"$INPUT\" >> \"{log_unix}\"\n\
             case \"$INPUT\" in\n\
               *'\"operation\":\"publish\"'*)\n\
                 printf '%s\\n' '{{\"registry\":\"crates.io\",\"package\":\"demo\",\"version\":\"1.0.0\",\"status\":\"published\",\"url\":\"https://crates.io/crates/demo/1.0.0\"}}'\n\
                 ;;\n\
               *)\n\
                 printf '%s\\n' '{{\"registry\":\"crates.io\",\"package\":\"demo\",\"version\":\"1.0.0\",\"status\":\"dry_run_ok\"}}'\n\
                 ;;\n\
             esac\n"
        );
        fs::write(&path, script).expect("write stateful sh publisher");
        let mut perms = fs::metadata(&path).expect("metadata").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).expect("chmod");
        (path.to_string_lossy().replace('\\', "/"), log_path)
    }
}

fn base_config(extra: &str) -> String {
    format!(
        r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"

[git]
require_clean_tree = false
floating_major_tag = false

[publish]
push = false

{extra}"#
    )
}

#[test]
fn check_v1_doctor_reports_ok_drift_advisory_and_error() {
    let ok_guard = FixtureGuard::new("check-v1-ok");
    let ok_fx = ok_guard.fixture();
    let ok_cmd = write_mock_plugin(
        &ok_fx.dir,
        "check_ok",
        r#"{"check_id":"license","status":"ok","findings":[]}"#,
    );
    ok_fx.write("package.json", r#"{"version":"1.0.0"}"#);
    ok_fx.write("CHANGELOG.md", "# Changelog\n");
    ok_fx.write(
        "cutver.toml",
        &base_config(&format!(
            "[plugins.license]\nruntime = \"process\"\ncommand = \"{ok_cmd}\"\ncapabilities = [\"check.v1\"]\nphases = [\"doctor\"]\n"
        )),
    );
    let out = cutver_command(&ok_fx.dir).args(["doctor", "--json"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["plugin_checks"][0]["check_id"], "license");
    assert_eq!(json["plugin_checks"][0]["status"], "ok");

    let drift_guard = FixtureGuard::new("check-v1-drift");
    let drift_fx = drift_guard.fixture();
    let drift_cmd = write_mock_plugin(
        &drift_fx.dir,
        "check_drift",
        r#"{"check_id":"license","status":"drift","findings":[{"status":"drift","code":"license/missing-spdx","message":"missing header","subject_path":"src/lib.rs","remediation":"add SPDX header"}]}"#,
    );
    drift_fx.write("package.json", r#"{"version":"1.0.0"}"#);
    drift_fx.write("CHANGELOG.md", "# Changelog\n");
    drift_fx.write(
        "cutver.toml",
        &base_config(&format!(
            "[plugins.license]\nruntime = \"process\"\ncommand = \"{drift_cmd}\"\ncapabilities = [\"check.v1\"]\nphases = [\"doctor\"]\n"
        )),
    );
    let out = cutver_command(&drift_fx.dir)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["plugin_checks"][0]["findings"][0]["code"], "license/missing-spdx");

    // Same drift marked advisory = true exits 0 and keeps ok = true.
    drift_fx.write(
        "cutver.toml",
        &base_config(&format!(
            "[plugins.license]\nruntime = \"process\"\ncommand = \"{drift_cmd}\"\ncapabilities = [\"check.v1\"]\nphases = [\"doctor\"]\nadvisory = true\n"
        )),
    );
    let out = cutver_command(&drift_fx.dir)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["plugin_checks"][0]["advisory"], true);

    // Status "error" fails closed with exit 1.
    let err_guard = FixtureGuard::new("check-v1-err");
    let err_fx = err_guard.fixture();
    let err_cmd = write_mock_plugin(
        &err_fx.dir,
        "check_err",
        r#"{"check_id":"license","status":"error","findings":[{"status":"error","code":"license/io","message":"scanner failed"}]}"#,
    );
    err_fx.write("package.json", r#"{"version":"1.0.0"}"#);
    err_fx.write("CHANGELOG.md", "# Changelog\n");
    err_fx.write(
        "cutver.toml",
        &base_config(&format!(
            "[plugins.license]\nruntime = \"process\"\ncommand = \"{err_cmd}\"\ncapabilities = [\"check.v1\"]\nphases = [\"doctor\"]\n"
        )),
    );
    let out = cutver_command(&err_fx.dir).args(["doctor", "--json"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn check_v1_blocks_bump_phase_1_before_writing_manifest() {
    assert!(git_available());
    let guard = FixtureGuard::new("check-v1-pre-bump");
    let fx = guard.fixture();
    let cmd = write_mock_plugin(
        &fx.dir,
        "check_block",
        r#"{"check_id":"policy","status":"drift","findings":[{"status":"drift","code":"policy/blocked","message":"release frozen"}]}"#,
    );
    fx.write("package.json", r#"{"version":"1.0.0"}"#);
    fx.write("CHANGELOG.md", "# Changelog\n");
    fx.write(
        "cutver.toml",
        &base_config(&format!(
            "[plugins.policy]\nruntime = \"process\"\ncommand = \"{cmd}\"\ncapabilities = [\"check.v1\"]\nphases = [\"pre_bump\"]\n"
        )),
    );
    init_git_repo(fx);
    initial_commit(fx);

    let out = cutver_command(&fx.dir)
        .args(["release", "bump", "patch"])
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "expected non-zero exit when check.v1 blocks bump"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("policy/blocked"), "stderr: {stderr}");
    assert_eq!(
        fs::read_to_string(fx.dir.join("package.json")).unwrap(),
        r#"{"version":"1.0.0"}"#,
        "manifest must remain untouched when Phase 1 check.v1 rejects bump"
    );
}

#[test]
fn publish_v1_dry_run_publish_and_resume_skip_attested_publisher() {
    assert!(git_available());
    let guard = FixtureGuard::new("publish-v1-lifecycle");
    let fx = guard.fixture();
    let (pub_cmd, log_path) = write_stateful_publisher(&fx.dir, "mock_pub", "pub_invocations.log");
    fx.write("package.json", r#"{"version":"1.0.0"}"#);
    fx.write("CHANGELOG.md", "# Changelog\n\n## [1.0.0] - 2026-12-31\n\n- init\n");
    fx.write(
        "cutver.toml",
        &base_config(&format!(
            "[plugins.mock-pub]\nruntime = \"process\"\ncommand = \"{pub_cmd}\"\ncapabilities = [\"publish.v1\"]\n"
        )),
    );
    init_git_repo(fx);
    initial_commit(fx);
    let head = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&fx.dir)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();

    // 1. Dry run calls verify + dry_run, writes no attestation.
    let dry = cutver_command(&fx.dir)
        .args(["release", "publish", "--tag", "v1.0.0", "--dry-run", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        dry.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&dry.stderr)
    );
    let dry_json: Value = serde_json::from_slice(&dry.stdout).unwrap();
    assert_eq!(dry_json["publish_receipts"][0]["status"], "dry_run_ok");
    assert_eq!(dry_json["publish_receipts"][0]["resumed_skip"], false);
    assert!(
        !fx.dir
            .join(".cutver/attestations/publish-plugin-mock-pub.json")
            .exists(),
        "dry-run must not write publisher attestation"
    );
    let dry_log = fs::read_to_string(&log_path).unwrap();
    assert!(dry_log.contains("\"operation\":\"verify\""), "{dry_log}");
    assert!(dry_log.contains("\"operation\":\"dry_run\""), "{dry_log}");
    assert!(!dry_log.contains("\"operation\":\"publish\""), "{dry_log}");

    // 2. Real publish calls verify + publish and records attestation.
    let real = cutver_command(&fx.dir)
        .args(["release", "publish", "--tag", "v1.0.0", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        real.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&real.stderr)
    );
    let real_json: Value = serde_json::from_slice(&real.stdout).unwrap();
    assert_eq!(real_json["publish_receipts"][0]["status"], "published");
    assert_eq!(
        real_json["publish_receipts"][0]["url"],
        "https://crates.io/crates/demo/1.0.0"
    );
    assert!(
        fx.dir
            .join(".cutver/attestations/publish-plugin-mock-pub.json")
            .exists(),
        "publish must write publisher attestation"
    );

    // 3. Resume skips already-attested publisher without invoking it again.
    let calls_before = fs::read_to_string(&log_path).unwrap().lines().count();
    let resumed = cutver_command(&fx.dir)
        .args([
            "release",
            "publish",
            "--tag",
            "v1.0.0",
            "--resume",
            "--commit",
            head.trim(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(
        resumed.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&resumed.stderr)
    );
    let resumed_json: Value = serde_json::from_slice(&resumed.stdout).unwrap();
    assert_eq!(resumed_json["publish_receipts"][0]["resumed_skip"], true);
    assert_eq!(resumed_json["publish_receipts"][0]["status"], "already_published");
    let calls_after = fs::read_to_string(&log_path).unwrap().lines().count();
    assert_eq!(
        calls_after, calls_before,
        "resume must not re-invoke attested publisher"
    );
}
