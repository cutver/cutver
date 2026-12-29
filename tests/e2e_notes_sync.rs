//! End-to-end tests for ADR-0014 (`[release_notes]` single source of truth, `forge.v1`, and
//! `cutver release notes-sync`) and #499 (`Summary.notes` in `bump --json`).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn run_git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn init_repo(dir: &Path, config: &str, cargo_version: &str) {
    fs::create_dir_all(dir).expect("create dir");
    fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = \"demo\"\nversion = \"{cargo_version}\"\nedition = \"2021\"\n"),
    )
    .expect("write Cargo.toml");
    fs::write(dir.join("cutver.toml"), config).expect("write cutver.toml");
    run_git(dir, &["init", "-b", "main"]);
    run_git(dir, &["config", "user.email", "ci@example.com"]);
    run_git(dir, &["config", "user.name", "CI"]);
    run_git(dir, &["add", "."]);
    run_git(dir, &["-c", "commit.gpgsign=false", "commit", "-m", "chore: initial"]);
}

fn write_forge_plugin(dir: &Path) -> String {
    let log_path = dir.join("forge-calls.jsonl");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join("forge-plugin.sh");
        let content = format!(
            "#!/bin/sh\nBODY=$(cat)\nprintf '%s\\n' \"$BODY\" >> \"{}\"\nDRY=false\ncase \"$BODY\" in *'\"dry_run\":true'*) DRY=true ;; esac\nprintf '{{\"release_id\":\"rel-42\",\"release_url\":\"https://example.com/releases/tag/v1.1.0\",\"changed\":true,\"dry_run\":%s}}\\n' \"$DRY\"\n",
            log_path.display()
        );
        fs::write(&script, content).expect("write plugin");
        let mut perms = fs::metadata(&script).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).expect("chmod");
        "./forge-plugin.sh".to_string()
    }
    #[cfg(windows)]
    {
        let script = dir.join("forge-plugin.ps1");
        let content = format!(
            "$inputText = [Console]::In.ReadToEnd()\nAdd-Content -Path '{}' -Value $inputText -Encoding UTF8\n$obj = $inputText | ConvertFrom-Json\n$dry = if ($obj.payload.dry_run) {{ 'true' }} else {{ 'false' }}\nWrite-Output ('{{\"release_id\":\"rel-42\",\"release_url\":\"https://example.com/releases/tag/' + $obj.payload.tag_name + '\",\"changed\":true,\"dry_run\":' + $dry + '}}')\n",
            log_path.to_string_lossy().replace('\'', "''")
        );
        fs::write(&script, content).expect("write plugin");
        let wrapper = dir.join("forge-plugin.cmd");
        let cmd_body = format!(
            "@echo off\r\npowershell -NoProfile -ExecutionPolicy Bypass -File \"{}\" \r\n",
            script.to_string_lossy()
        );
        fs::write(&wrapper, cmd_body).expect("write wrapper");
        wrapper.to_string_lossy().replace('\\', "/")
    }
}

fn write_lifecycle_plugin(dir: &Path) -> String {
    let log_path = dir.join("lifecycle-calls.jsonl");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join("lifecycle-plugin.sh");
        let content = format!(
            "#!/bin/sh\ncat >> \"{}\"\nprintf '\\n' >> \"{}\"\nprintf '{{}}\\n'\n",
            log_path.display(),
            log_path.display()
        );
        fs::write(&script, content).expect("write plugin");
        let mut perms = fs::metadata(&script).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).expect("chmod");
        "./lifecycle-plugin.sh".to_string()
    }
    #[cfg(windows)]
    {
        let script = dir.join("lifecycle-plugin.ps1");
        let content = format!(
            "$inputText = [Console]::In.ReadToEnd()\nAdd-Content -Path '{}' -Value $inputText -Encoding UTF8\nWrite-Output '{{}}'\n",
            log_path.to_string_lossy().replace('\'', "''")
        );
        fs::write(&script, content).expect("write plugin");
        let wrapper = dir.join("lifecycle-plugin.cmd");
        let cmd_body = format!(
            "@echo off\r\npowershell -NoProfile -ExecutionPolicy Bypass -File \"{}\" \r\n",
            script.to_string_lossy()
        );
        fs::write(&wrapper, cmd_body).expect("write wrapper");
        wrapper.to_string_lossy().replace('\\', "/")
    }
}

#[test]
fn release_notes_validation_rejects_escaping_dir_and_bad_since() {
    let fixture = common::Fixture::new("adr0014-validate");
    let tmp = &fixture.dir;
    init_repo(
        tmp,
        "[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\n\n[release_notes]\ndir = \"../outside\"\n",
        "1.0.0",
    );
    let out = common::cutver_command(tmp)
        .args(["doctor", "--json"])
        .output()
        .expect("run doctor");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("dir"));

    fs::write(
        tmp.join("cutver.toml"),
        "[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\n\n[release_notes]\ndir = \".github/releases\"\nsince = \"bogus\"\n",
    )
    .expect("rewrite config");
    let out = common::cutver_command(tmp)
        .args(["doctor", "--json"])
        .output()
        .expect("run doctor");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("since"));
}

#[test]
fn bump_and_publish_share_declared_release_notes_and_emit_summary_notes() {
    let fixture = common::Fixture::new("adr0014-sot");
    let tmp = &fixture.dir;
    let lifecycle_cmd = write_lifecycle_plugin(tmp);
    let config = format!(
        r#"[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"

[release_notes]
dir = ".github/releases"
since = "v1.0.0"

[git]
tag_prefix = "v"

[publish]
push = false

[plugins.capture]
runtime = "process"
command = "{lifecycle_cmd}"
capabilities = ["lifecycle.v1"]
events = ["on_post_release"]
"#
    );
    init_repo(tmp, &config, "1.0.0");
    run_git(tmp, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);
    fs::create_dir_all(tmp.join(".github/releases")).expect("mkdir releases");
    let declared_body = "## v1.1.0\n\nCurated release body for ADR-0014.\n";
    fs::write(tmp.join(".github/releases/v1.1.0.md"), declared_body).expect("write notes");
    run_git(tmp, &["add", "."]);
    run_git(
        tmp,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            "feat: add curated release notes\n\nNO-BREAKING-CHANGE: additive notes file only",
        ],
    );

    let out = common::cutver_command(tmp)
        .args(["release", "bump", "minor", "--defer-publish", "--json"])
        .output()
        .expect("run bump");
    assert!(
        out.status.success(),
        "bump failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).expect("json");
    assert_eq!(parsed["notes"].as_str(), Some(declared_body));

    let pub_out = common::cutver_command(tmp)
        .args(["release", "publish", "--tag", "v1.1.0", "--json"])
        .output()
        .expect("run publish");
    assert!(
        pub_out.status.success(),
        "publish failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&pub_out.stdout),
        String::from_utf8_lossy(&pub_out.stderr)
    );

    let logged = fs::read_to_string(tmp.join("lifecycle-calls.jsonl")).expect("read lifecycle log");
    let first = logged.lines().next().expect("one call").trim_start_matches('\u{feff}');
    let call: Value = serde_json::from_str(first).expect("json");
    assert_eq!(call["payload"]["notes"].as_str(), Some(declared_body));
}

#[test]
fn notes_sync_validates_dispatches_forge_and_preserves_tag_and_attestations() {
    let fixture = common::Fixture::new("adr0014-sync");
    let tmp = &fixture.dir;
    let forge_cmd = write_forge_plugin(tmp);
    let config = format!(
        r#"[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[release_notes]
dir = ".github/releases"
since = "v1.0.0"

[git]
tag_prefix = "v"

[plugins.forge]
runtime = "process"
command = "{forge_cmd}"
capabilities = ["forge.v1"]
"#
    );
    init_repo(tmp, &config, "1.0.0");
    run_git(tmp, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);
    fs::create_dir_all(tmp.join(".github/releases")).expect("mkdir");
    let updated_body = "## v1.1.0\n\nFixes docs typo (#77) and breaking change abcdef0.\n";
    fs::write(tmp.join(".github/releases/v1.1.0.md"), updated_body).expect("write notes");
    fs::write(
        tmp.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.1.0\"\nedition = \"2021\"\n",
    )
    .expect("bump version");
    run_git(tmp, &["add", "."]);
    run_git(
        tmp,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            "feat!: breaking change (#77)",
        ],
    );
    run_git(tmp, &["tag", "-a", "v1.1.0", "-m", "v1.1.0"]);
    let tag_sha_before = run_git(tmp, &["rev-parse", "v1.1.0"]);

    let attest_out = common::cutver_command(tmp)
        .args([
            "gate",
            "attest",
            "post-release",
            "--commit",
            &run_git(tmp, &["rev-parse", "HEAD"]),
            "--conclusion",
            "success",
        ])
        .output()
        .expect("attest");
    assert!(
        attest_out.status.success(),
        "attest failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&attest_out.stdout),
        String::from_utf8_lossy(&attest_out.stderr)
    );
    let attest_path = tmp.join(".cutver/attestations/post-release.json");
    let attest_before = fs::read_to_string(&attest_path).expect("read attestation");

    let missing_tag = common::cutver_command(tmp)
        .args(["release", "notes-sync", "--tag", "v9.9.9", "--json"])
        .output()
        .expect("run missing tag");
    assert_eq!(missing_tag.status.code(), Some(1));

    let bad_notes = tmp.join("incomplete.md");
    fs::write(&bad_notes, "No PR or hash here.\n").expect("write incomplete notes");
    let unref = common::cutver_command(tmp)
        .args([
            "release",
            "notes-sync",
            "--tag",
            "v1.1.0",
            "--notes-file",
            "incomplete.md",
            "--json",
        ])
        .output()
        .expect("run unref breaking");
    assert_eq!(unref.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unref.stderr).contains("breaking commit"));

    let dry_out = common::cutver_command(tmp)
        .args(["release", "notes-sync", "--tag", "v1.1.0", "--dry-run", "--json"])
        .output()
        .expect("run dry notes-sync");
    assert!(
        dry_out.status.success(),
        "dry notes-sync failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&dry_out.stdout),
        String::from_utf8_lossy(&dry_out.stderr)
    );
    let dry_json: Value = serde_json::from_str(String::from_utf8_lossy(&dry_out.stdout).trim()).expect("json");
    assert_eq!(dry_json["dry_run"], true);
    assert_eq!(dry_json["plugin"], "forge");

    let real_out = common::cutver_command(tmp)
        .args(["release", "notes-sync", "--tag", "v1.1.0", "--json"])
        .output()
        .expect("run real notes-sync");
    assert!(
        real_out.status.success(),
        "real notes-sync failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&real_out.stdout),
        String::from_utf8_lossy(&real_out.stderr)
    );
    let real_json: Value = serde_json::from_str(String::from_utf8_lossy(&real_out.stdout).trim()).expect("json");
    assert_eq!(real_json["changed"], true);
    assert_eq!(real_json["release_id"], "rel-42");
    assert_eq!(real_json["source"], ".github/releases/v1.1.0.md");

    assert_eq!(run_git(tmp, &["rev-parse", "v1.1.0"]), tag_sha_before);
    assert_eq!(
        fs::read_to_string(&attest_path).expect("read attestation"),
        attest_before
    );
}
