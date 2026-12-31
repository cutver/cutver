#![cfg(unix)]

mod common;

use common::*;

#[test]
fn test_style_no_color_suppresses_ansi_sequences() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("style-no-color");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#;
    fixture.write("cutver.toml", cutver_toml);
    fixture.write("package.json", r#"{"version": "1.0.0"}"#);
    init_git_repo(fixture);
    initial_commit(fixture);

    // Run bump dry-run with NO_COLOR=1
    let output = cutver_command(&fixture.dir)
        .env("NO_COLOR", "1")
        .args(["release", "bump", "patch", "--dry-run"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\x1b["),
        "stdout contains ANSI escape sequences under NO_COLOR=1: {stdout}"
    );
    assert!(stdout.contains("SIMULATION MODE"));
    assert!(stdout.contains("No files, commits, or git tags will be modified."));
    assert!(stdout.contains("Release Plan:"));

    // Run doctor with NO_COLOR=1
    let output = cutver_command(&fixture.dir)
        .env("NO_COLOR", "1")
        .args(["doctor"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\x1b["),
        "stdout contains ANSI escape sequences under NO_COLOR=1: {stdout}"
    );
    assert!(stdout.contains("✔ cutver.toml is valid"));
}

#[test]
fn test_style_clicolor_force_emits_ansi_sequences() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("style-clicolor-force");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#;
    fixture.write("cutver.toml", cutver_toml);
    fixture.write("package.json", r#"{"version": "1.0.0"}"#);
    init_git_repo(fixture);
    initial_commit(fixture);

    // Run bump dry-run with CLICOLOR_FORCE=1 and no truecolor env -> Ansi16 fallback
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .env_remove("COLORTERM")
        .env_remove("WT_SESSION")
        .env_remove("TERM_PROGRAM")
        .args(["release", "bump", "patch", "--dry-run"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\x1b["),
        "stdout expected ANSI escape sequences under CLICOLOR_FORCE=1: {stdout}"
    );
    // Verify yellow info icon "\x1b[33mℹ\x1b[0m" and bold simulation mode
    assert!(stdout.contains("\x1b[33mℹ\x1b[0m"));
    assert!(stdout.contains("\x1b[1mSIMULATION MODE\x1b[0m"));

    // Run doctor with CLICOLOR_FORCE=1 and no truecolor env -> Ansi16 fallback
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .env_remove("COLORTERM")
        .env_remove("WT_SESSION")
        .env_remove("TERM_PROGRAM")
        .args(["doctor"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\x1b["),
        "stdout expected ANSI escape sequences under CLICOLOR_FORCE=1: {stdout}"
    );
    // Verify green checkmark "\x1b[32m✔\x1b[0m"
    assert!(stdout.contains("\x1b[32m✔\x1b[0m"));
}

#[test]
fn test_style_error_output_with_clicolor_force_and_no_color() {
    let guard = FixtureGuard::new("style-error");
    let fixture = guard.fixture();

    // 1. Error with CLICOLOR_FORCE=1 and no truecolor env -> Ansi16 fallback
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .env_remove("COLORTERM")
        .env_remove("WT_SESSION")
        .env_remove("TERM_PROGRAM")
        .args(["doctor"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("\x1b[31mError:\x1b[0m") || stderr.contains("\x1b[31mError loading config:\x1b[0m"));

    // 2. Error with NO_COLOR=1
    let output = cutver_command(&fixture.dir)
        .env("NO_COLOR", "1")
        .args(["doctor"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("\x1b["),
        "stderr contains ANSI escape sequences under NO_COLOR=1: {stderr}"
    );
    assert!(stderr.contains("Error: ") || stderr.contains("Error loading config: "));
}

#[test]
fn test_style_changelog_commands_with_clicolor_force_and_no_color() {
    let guard = FixtureGuard::new("style-changelog");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
"#;
    fixture.write("cutver.toml", cutver_toml);
    fixture.write("package.json", r#"{"version": "1.2.0"}"#);
    let changelog_content = r#"# Changelog

## [1.2.0] - 2026-03-01

### Features
- **cli**: add changelog styling (#72)
"#;
    fixture.write("CHANGELOG.md", changelog_content);

    // 1. With CLICOLOR_FORCE=1 and no truecolor env -> Ansi16 fallback emitted
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .env_remove("COLORTERM")
        .env_remove("WT_SESSION")
        .env_remove("TERM_PROGRAM")
        .args(["changelog", "latest", "-H"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\x1b["),
        "stdout expected ANSI escape sequences under CLICOLOR_FORCE=1: {stdout}"
    );
    // Cyan bold version heading
    assert!(stdout.contains("\x1b[36m\x1b[1m[1.2.0] - 2026-03-01\x1b[0m\x1b[0m"));
    // Bold category heading
    assert!(stdout.contains("\x1b[1mFeatures\x1b[0m"));
    // Styled scope and dimmed issue ref
    assert!(stdout.contains("\x1b[36m\x1b[1mcli\x1b[0m\x1b[0m"));
    assert!(stdout.contains("\x1b[90m(#72)\x1b[0m"));

    // 2. With NO_COLOR=1 -> Zero ANSI escape codes, pristine raw Markdown
    let output = cutver_command(&fixture.dir)
        .env("NO_COLOR", "1")
        .args(["changelog", "latest", "-H"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\x1b["),
        "stdout contains ANSI escape sequences under NO_COLOR=1: {stdout}"
    );
    assert!(stdout.contains("## [1.2.0] - 2026-03-01"));
    assert!(stdout.contains("### Features"));
    assert!(stdout.contains("- **cli**: add changelog styling (#72)"));

    // 3. Default piped output without CLICOLOR_FORCE -> Zero ANSI escape codes
    let output = cutver_command(&fixture.dir)
        .args(["changelog", "latest", "-H"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\x1b["),
        "piped stdout contains ANSI escape sequences without TTY or CLICOLOR_FORCE: {stdout}"
    );
    assert!(stdout.contains("## [1.2.0] - 2026-03-01"));
    assert!(stdout.contains("### Features"));
    assert!(stdout.contains("- **cli**: add changelog styling (#72)"));
}

#[test]
fn test_style_changelog_osc8_links_and_footnotes() {
    let guard = FixtureGuard::new("style-changelog-links");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
"#;
    fixture.write("cutver.toml", cutver_toml);
    fixture.write("package.json", r#"{"version": "1.2.0"}"#);
    let changelog_content = r#"# Changelog

## [1.2.0] - 2026-03-01

### Features
- **cli**: add links in [#85](https://github.com/Row0902/cutver/pull/85) ([abc1234](https://github.com/Row0902/cutver/commit/abc1234))
"#;
    fixture.write("CHANGELOG.md", changelog_content);

    // With CLICOLOR_FORCE=1: OSC 8 hyperlinks and accessible footnotes rendered
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .args(["changelog", "latest", "-H"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\x1b]8;;https://github.com/Row0902/cutver/pull/85\x1b\\#85\x1b]8;;\x1b\\[^1]"),
        "stdout missing OSC 8 PR link: {stdout}"
    );
    assert!(
        stdout.contains("\x1b]8;;https://github.com/Row0902/cutver/commit/abc1234\x1b\\abc1234\x1b]8;;\x1b\\[^2]"),
        "stdout missing OSC 8 commit link: {stdout}"
    );
    assert!(
        stdout.contains("[^1]: https://github.com/Row0902/cutver/pull/85"),
        "stdout missing PR footnote: {stdout}"
    );
    assert!(
        stdout.contains("[^2]: https://github.com/Row0902/cutver/commit/abc1234"),
        "stdout missing commit footnote: {stdout}"
    );

    // With NO_COLOR=1: pristine raw markdown, zero OSC 8 sequences, zero footnotes
    let output_no_color = cutver_command(&fixture.dir)
        .env("NO_COLOR", "1")
        .args(["changelog", "latest", "-H"])
        .output()
        .expect("failed to execute cutver binary");

    assert!(output_no_color.status.success());
    let stdout_nc = String::from_utf8_lossy(&output_no_color.stdout);
    assert!(!stdout_nc.contains("\x1b]8;;"));
    assert!(!stdout_nc.contains("[^1]:"));
    assert!(stdout_nc.contains("in [#85](https://github.com/Row0902/cutver/pull/85)"));
}

#[test]
fn test_style_larimar_truecolor_palette() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("style-larimar-truecolor");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
"#;
    fixture.write("cutver.toml", cutver_toml);
    fixture.write("package.json", r#"{"version": "1.2.0"}"#);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.2.0] - 2026-03-01\n\n### Features\n- **cli**: larimar theme (#1)\n",
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    // release bump --dry-run emits Amber info icon and Larimar accent/muted truecolor SGR codes.
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .env("COLORTERM", "truecolor")
        .args(["release", "bump", "patch", "--dry-run"])
        .output()
        .expect("failed to execute cutver binary");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\x1b[38;2;240;180;41mℹ\x1b[0m"), "{stdout}");
    assert!(stdout.contains("\x1b[38;2;56;198;214m"), "{stdout}");
    assert!(stdout.contains("\x1b[38;2;126;143;150m"), "{stdout}");

    // doctor emits Mineral Jade success checkmark.
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .env("COLORTERM", "truecolor")
        .args(["doctor"])
        .output()
        .expect("failed to execute cutver binary");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\x1b[38;2;92;196;137m✔\x1b[0m"), "{stdout}");

    // changelog latest -H emits Larimar accent heading and Basalt muted issue ref.
    let output = cutver_command(&fixture.dir)
        .env("CLICOLOR_FORCE", "1")
        .env("COLORTERM", "truecolor")
        .args(["changelog", "latest", "-H"])
        .output()
        .expect("failed to execute cutver binary");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\x1b[38;2;56;198;214m\x1b[1m[1.2.0] - 2026-03-01\x1b[0m\x1b[0m"),
        "{stdout}"
    );
    assert!(stdout.contains("\x1b[38;2;126;143;150m(#1)\x1b[0m"), "{stdout}");

    // Error output emits Coral danger color.
    let missing_dir = FixtureGuard::new("style-larimar-err");
    let output = cutver_command(&missing_dir.fixture().dir)
        .env("CLICOLOR_FORCE", "1")
        .env("COLORTERM", "truecolor")
        .args(["doctor"])
        .output()
        .expect("failed to execute cutver binary");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("\x1b[38;2;248;113;113m"), "{stderr}");
}
