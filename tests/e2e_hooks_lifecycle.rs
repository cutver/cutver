//! End-to-end tests for ADR-0019 (expanded shell `[hooks]` and `lifecycle.v1` events).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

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

fn init_repo(dir: &Path, config: &str, version: &str) {
    fs::create_dir_all(dir).expect("mkdir");
    fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = \"demo\"\nversion = \"{version}\"\nedition = \"2021\"\n"),
    )
    .expect("write Cargo.toml");
    fs::write(dir.join("cutver.toml"), config).expect("write cutver.toml");
    run_git(dir, &["init", "-b", "main"]);
    run_git(dir, &["config", "user.email", "ci@example.com"]);
    run_git(dir, &["config", "user.name", "CI"]);
    run_git(dir, &["add", "."]);
    run_git(dir, &["-c", "commit.gpgsign=false", "commit", "-m", "chore: initial"]);
}

fn append_line_cmd(log_file: &str, label: &str) -> String {
    #[cfg(unix)]
    {
        format!("printf '%s\\n' '{label}' >> {log_file}")
    }
    #[cfg(windows)]
    {
        format!("echo {label}>> {log_file}")
    }
}

fn write_lifecycle_plugin(dir: &Path) -> String {
    let log_path = dir.join("plugin-events.jsonl");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join("life-plugin.sh");
        let content = format!(
            "#!/bin/sh\nBODY=$(cat)\nprintf '%s\\n' \"$BODY\" >> \"{}\"\ncase \"$BODY\" in *'\"on_pre_bump\"'*|*'\"on_pre_publish\"'*|*'\"on_pre_promote\"'*) printf '{{\"allow\":true}}\\n' ;; *) printf '{{}}\\n' ;; esac\n",
            log_path.display()
        );
        fs::write(&script, content).expect("write plugin");
        let mut perms = fs::metadata(&script).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).expect("chmod");
        "./life-plugin.sh".to_string()
    }
    #[cfg(windows)]
    {
        let wrapper = dir.join("life-plugin.cmd");
        let body = format!(
            "@echo off\r\nsetlocal\r\nset \"TMPIN=%TEMP%\\cutver-life-%RANDOM%-%RANDOM%.json\"\r\nmore > \"%TMPIN%\"\r\ntype \"%TMPIN%\" >> \"{}\"\r\nfindstr /C:\"\\\"on_pre_bump\\\"\" /C:\"\\\"on_pre_publish\\\"\" /C:\"\\\"on_pre_promote\\\"\" \"%TMPIN%\" >nul\r\nif errorlevel 1 (\r\n  echo {{}}\r\n) else (\r\n  echo {{\"allow\":true}}\r\n)\r\ndel /Q \"%TMPIN%\" >nul 2>&1\r\n",
            log_path.to_string_lossy()
        );
        fs::write(&wrapper, body).expect("write wrapper");
        wrapper.to_string_lossy().replace('\\', "/")
    }
}

#[test]
fn shell_hooks_order_list_env_channel_filter_and_stage_paths() {
    let fixture = common::Fixture::new("adr0019-order");
    let tmp = &fixture.dir;
    let log = "hooks.log";
    let gen_cmd = if cfg!(windows) {
        "echo generated> generated.txt"
    } else {
        "printf 'generated\\n' > generated.txt"
    };
    let stray_cmd = if cfg!(windows) {
        "echo stray> stray.txt"
    } else {
        "printf 'stray\\n' > stray.txt"
    };
    let env_cmd = if cfg!(windows) {
        format!("echo pre_bump_%HOOK_ENV%>> {log}")
    } else {
        format!("printf 'pre_bump_%s\\n' $HOOK_ENV >> {log}")
    };
    let plugin_cmd = write_lifecycle_plugin(tmp);
    let config = format!(
        r#"[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[git]
tag_prefix = "v"
require_clean_tree = false

[publish]
push = false

[hooks]
stage_paths = ["generated.txt"]

[hooks.pre_bump]
commands = ["{env_cmd}"]
env = {{ HOOK_ENV = "ok" }}

[hooks.post_bump]
commands = ["{gen_cmd}", "{stray_cmd}", "{post_bump}"]

[hooks.post_commit]
command = "{post_commit}"

[hooks.pre_publish]
command = "{pre_publish}"
when = "stable_only"

[hooks.post_tag]
command = "{post_tag}"

[hooks.post_push]
command = "{post_push}"

[hooks.post_release]
command = "{post_release}"

[plugins.life]
runtime = "process"
command = "{plugin_cmd}"
capabilities = ["lifecycle.v1"]
timeout_seconds = 60
events = ["on_pre_bump", "on_post_bump", "on_post_commit", "on_pre_publish", "on_post_tag", "on_post_push", "on_post_release"]
"#,
        post_bump = append_line_cmd(log, "post_bump"),
        post_commit = append_line_cmd(log, "post_commit"),
        pre_publish = append_line_cmd(log, "pre_publish"),
        post_tag = append_line_cmd(log, "post_tag"),
        post_push = append_line_cmd(log, "post_push"),
        post_release = append_line_cmd(log, "post_release"),
    );
    init_repo(tmp, &config, "1.0.0");

    let out = common::cutver_command(tmp)
        .args(["release", "bump", "patch", "--json"])
        .output()
        .expect("run bump");
    assert!(
        out.status.success(),
        "bump failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let lines: Vec<String> = fs::read_to_string(tmp.join(log))
        .expect("read log")
        .lines()
        .map(|l| l.trim().to_string())
        .collect();
    assert_eq!(
        lines,
        vec![
            "pre_bump_ok",
            "post_bump",
            "post_commit",
            "pre_publish",
            "post_tag",
            "post_push",
            "post_release"
        ]
    );

    let committed = run_git(tmp, &["show", "--name-only", "--pretty=format:", "HEAD"]);
    assert!(committed.contains("generated.txt"), "generated.txt must be staged");
    assert!(!committed.contains("stray.txt"), "stray.txt must NOT be staged");

    let events: Vec<String> = fs::read_to_string(tmp.join("plugin-events.jsonl"))
        .expect("read plugin events")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            serde_json::from_str::<serde_json::Value>(l.trim_start_matches('\u{feff}')).expect("json")["operation"]
                .as_str()
                .expect("op")
                .to_string()
        })
        .collect();
    assert_eq!(
        events,
        vec![
            "on_pre_bump",
            "on_post_bump",
            "on_post_commit",
            "on_pre_publish",
            "on_post_tag",
            "on_post_push",
            "on_post_release"
        ]
    );
}

#[test]
fn on_rollback_and_on_publish_failed_are_best_effort() {
    let fixture = common::Fixture::new("adr0019-failure");
    let tmp = &fixture.dir;
    let fail_cmd = if cfg!(windows) { "exit /b 9" } else { "exit 9" };
    let rb_cmd = format!("{} && exit 7", append_line_cmd("fail.log", "rolled_back"));
    let config = format!(
        r#"[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[git]
tag_prefix = "v"
require_clean_tree = false

[publish]
push = false

[hooks]
post_bump = "{fail_cmd}"
on_rollback = "{rb_cmd}"
"#
    );
    init_repo(tmp, &config, "1.0.0");

    let out = common::cutver_command(tmp)
        .args(["release", "bump", "patch", "--json"])
        .output()
        .expect("run failing bump");
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("post_bump"), "causal error must be preserved: {stderr}");
    assert!(tmp.join("fail.log").is_file(), "on_rollback must have executed");
    assert!(
        fs::read_to_string(tmp.join("Cargo.toml"))
            .expect("read Cargo.toml")
            .contains("1.0.0"),
        "Cargo.toml must be rolled back"
    );

    let pub_fail_cmd = format!("{} && exit 5", append_line_cmd("pub-fail.log", "publish_failed"));
    let config2 = format!(
        r#"[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[git]
tag_prefix = "v"
require_clean_tree = false

[publish]
push = false
commands = ["{fail_cmd}"]

[hooks]
on_publish_failed = "{pub_fail_cmd}"
"#
    );
    fs::write(tmp.join("cutver.toml"), config2).expect("rewrite config");
    run_git(tmp, &["add", "cutver.toml"]);
    run_git(
        tmp,
        &["-c", "commit.gpgsign=false", "commit", "-m", "chore: test pub fail"],
    );

    let out2 = common::cutver_command(tmp)
        .args(["release", "bump", "patch", "--json"])
        .output()
        .expect("run publish fail");
    assert_eq!(out2.status.code(), Some(1));
    let stderr2 = String::from_utf8_lossy(&out2.stderr);
    assert!(stderr2.contains("exit"), "causal publish error preserved: {stderr2}");
    assert!(
        tmp.join("pub-fail.log").is_file(),
        "on_publish_failed must have executed"
    );
}
