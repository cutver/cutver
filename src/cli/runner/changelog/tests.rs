use super::super::test_support::quiet;
use super::*;
use std::process::Command;

/// A changelog workspace: an isolated temp dir holding a config, a manifest and the changelog.
struct Fixture {
    dir: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Fixture {
    fn new(name: &str, changelog: &str, tag_prefix: Option<&str>) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("cutver-cli-{name}-"))
            .tempdir()
            .expect("temp dir");
        let dir = tmp.path().to_path_buf();
        std::fs::write(dir.join("package.json"), r#"{"version": "1.2.0"}"#).unwrap();
        std::fs::write(dir.join("CHANGELOG.md"), changelog).unwrap();
        let mut config = String::from(
            "[version]\ncurrent_source = \"package.json\"\n\n[[manifest]]\npath = \"package.json\"\nkind = \"json\"\nfield = \"version\"\n\n[changelog]\npath = \"CHANGELOG.md\"\n",
        );
        if let Some(prefix) = tag_prefix {
            config.push_str(&format!("\n[git]\ntag_prefix = \"{prefix}\"\n"));
        }
        std::fs::write(dir.join("cutver.toml"), config).unwrap();
        Self { dir, _tmp: tmp }
    }

    fn config(&self) -> PathBuf {
        self.dir.join("cutver.toml")
    }

    fn changelog(&self) -> PathBuf {
        self.dir.join("CHANGELOG.md")
    }
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["commit", "--allow-empty", "-q", "-m", message]);
}

const RELEASE_PREFIXED: &str = "# Changelog\n\n## release-1.2.0\n- new work\n\n## release-1.1.0\n- older work\n";

/// `[git] tag_prefix` names the tags, so it also says what the heading carries: with
/// `release-`, the entry for `1.2.0` is `## release-1.2.0`.
#[test]
fn show_matches_the_heading_of_a_configured_prefix() {
    let fixture = Fixture::new("show-prefix", RELEASE_PREFIXED, Some("release-"));
    let code = run_changelog_show(
        &quiet(),
        None,
        Some(&fixture.config()),
        &fixture.changelog(),
        "1.2.0",
        ChangelogFormat::Markdown { include_header: false },
    );
    assert_eq!(code, 0);
}

#[test]
fn latest_matches_the_heading_of_a_configured_prefix() {
    let fixture = Fixture::new("latest-prefix", RELEASE_PREFIXED, Some("release-"));
    let code = run_changelog_latest(
        &quiet(),
        None,
        Some(&fixture.config()),
        &fixture.changelog(),
        ChangelogFormat::Markdown { include_header: true },
    );
    assert_eq!(code, 0);
}

/// A machine reading `"commits": []` cannot tell "no commits" from "git was unavailable",
/// so `--json` must fail closed instead of reporting an empty range as success.
#[test]
fn latest_json_fails_closed_when_git_history_is_unreadable() {
    let fixture = Fixture::new(
        "latest-json-no-git",
        "## [1.2.0]\n- new work\n\n## [1.1.0]\n- older work\n",
        None,
    );
    // A repository with no commit to answer `v1.1.0..HEAD`.
    crate::cli::tests_support::init_test_repo(&fixture.dir);
    assert_eq!(
        run_changelog_latest(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            ChangelogFormat::Json
        ),
        1
    );
}

#[test]
fn show_json_fails_closed_when_the_git_range_is_unreadable() {
    let fixture = Fixture::new(
        "show-json-no-git",
        "## [1.2.0]\n- new work\n\n## [1.1.0]\n- older work\n\n## [1.0.0]\n- first work\n",
        None,
    );
    crate::cli::tests_support::init_test_repo(&fixture.dir);
    git(&fixture.dir, &["add", "."]);
    commit(&fixture.dir, "chore: initial");
    // The tags the range names do not exist, so git cannot answer `v1.0.0..v1.1.0`.
    assert_eq!(
        run_changelog_show(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            "1.1.0",
            ChangelogFormat::Json
        ),
        1
    );
}

/// Failing closed must not cost the working read: a readable range still exits `0`.
#[test]
fn latest_json_succeeds_when_the_git_range_reads() {
    let fixture = Fixture::new(
        "latest-json-git",
        "## [1.2.0]\n- new work\n\n## [1.1.0]\n- older work\n",
        None,
    );
    crate::cli::tests_support::init_test_repo(&fixture.dir);
    git(&fixture.dir, &["add", "."]);
    commit(&fixture.dir, "chore: initial");
    git(&fixture.dir, &["tag", "v1.1.0"]);
    commit(&fixture.dir, "feat: new work");
    assert_eq!(
        run_changelog_latest(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            ChangelogFormat::Json
        ),
        0
    );
}

/// Template rendering keeps its long-standing degradation: it reports the changelog body and
/// simply has no commit data to iterate over.
#[test]
fn latest_template_keeps_its_degradation_when_git_is_unreadable() {
    let fixture = Fixture::new(
        "latest-template-no-git",
        "## [1.2.0]\n- new work\n\n## [1.1.0]\n- older work\n",
        None,
    );
    let template = fixture.dir.join("notes.j2");
    std::fs::write(&template, "Release {{ version }}").unwrap();
    assert_eq!(
        run_changelog_latest(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            ChangelogFormat::Template(template)
        ),
        0
    );
}

/// `open` does not read the changelog: it builds the release URL from `[git] tag_prefix`, which it
/// already did before this slice. This pins that the tag it names is the one the heading carries.
#[test]
fn open_targets_the_tag_of_a_configured_prefix() {
    let fixture = Fixture::new("open-prefix", RELEASE_PREFIXED, Some("release-"));
    crate::cli::tests_support::init_test_repo(&fixture.dir);
    git(
        &fixture.dir,
        &["remote", "add", "origin", "https://github.com/acme/widget"],
    );
    let captured = fixture.dir.join("captured-url.txt");
    let browser = write_capture_script(&fixture.dir);
    let code = run_open(
        &quiet(),
        None,
        Some(&fixture.config()),
        Some("1.2.0"),
        false,
        Some(&browser.to_string_lossy()),
    );
    assert_eq!(code, 0);
    let url = std::fs::read_to_string(&captured).expect("the launcher received the URL");
    assert_eq!(url.trim(), "https://github.com/acme/widget/releases/tag/release-1.2.0");
}

/// Plain markdown output is a file read, so it never touches git: no repository is required.
#[test]
fn latest_markdown_does_not_need_a_repository() {
    let fixture = Fixture::new("latest-markdown-no-repo", "## [1.2.0] - 2026-03-01\n- new work\n", None);
    // No `git init` here on purpose: anything that reads history would fail.
    assert_eq!(
        run_changelog_latest(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            ChangelogFormat::Markdown { include_header: true }
        ),
        0
    );
}

/// A version the changelog does not carry is a user error with its own exit code, not an
/// unreadable range.
#[test]
fn show_json_reports_a_missing_version_as_exit_1() {
    let fixture = Fixture::new("show-json-missing", "## [1.2.0] - 2026-03-01\n- new work\n", None);
    crate::cli::tests_support::init_test_repo(&fixture.dir);
    git(&fixture.dir, &["add", "."]);
    commit(&fixture.dir, "chore: initial");
    assert_eq!(
        run_changelog_show(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            "9.9.9",
            ChangelogFormat::Json
        ),
        1
    );
}

/// A heading that carries the default `v` marker is still read when the project's own prefix is
/// something else: the prefix decides first, the legacy marker is the fallback.
#[test]
fn a_legacy_v_heading_is_found_under_another_prefix() {
    let fixture = Fixture::new(
        "legacy-v-heading",
        "## [v1.2.0] - 2026-03-01\n- new work\n\n## [v1.1.0] - 2026-02-01\n- older work\n",
        Some("release-"),
    );
    assert_eq!(
        run_changelog_show(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            "1.2.0",
            ChangelogFormat::Markdown { include_header: false }
        ),
        0
    );
    assert_eq!(
        run_changelog_latest(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            ChangelogFormat::Markdown { include_header: false }
        ),
        0
    );
}

/// S4: the requested version is compared exactly; surrounding whitespace is not silently
/// accepted (baseline behaviour on the context path). The exact spelling is the control that
/// proves exit `0` is reachable here.
#[test]
fn show_does_not_accept_a_padded_version() {
    let fixture = Fixture::new("show-padded", "## [1.2.0] - 2026-03-01\n- new work\n", None);
    crate::cli::tests_support::init_test_repo(&fixture.dir);
    git(&fixture.dir, &["add", "."]);
    commit(&fixture.dir, "chore: initial");
    // The single release entry reads `git log v1.2.0`, so the tag has to exist for exit `0` to
    // be reachable.
    git(&fixture.dir, &["tag", "v1.2.0"]);

    assert_eq!(
        run_changelog_show(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            " 1.2.0 ",
            ChangelogFormat::Json
        ),
        1
    );
    assert_eq!(
        run_changelog_show(
            &quiet(),
            None,
            Some(&fixture.config()),
            &fixture.changelog(),
            "1.2.0",
            ChangelogFormat::Json
        ),
        0
    );
}

/// The fail-closed path names the read that failed *and* what to do about it.
#[test]
fn the_git_failure_message_names_the_failed_read() {
    let err = crate::git::Error::Command {
        command: "log".to_string(),
        source: std::io::Error::other("git is not installed"),
    };
    let message = git_history_error(&err);
    assert!(
        message.starts_with("failed to read the release commit range from git: git command 'log' failed"),
        "the sentence names the read that failed: {message}"
    );
    assert!(
        message.contains("\n  Where: ") && message.contains("\n  Fix: "),
        "and what to do: {message}"
    );
}

/// The browser override receives the URL as its only argument; the script writes it to
/// `captured-url.txt` next to itself.
#[cfg(windows)]
fn write_capture_script(dir: &Path) -> PathBuf {
    let path = dir.join("capture-url.cmd");
    std::fs::write(&path, "@echo %1>\"%~dp0captured-url.txt\"\r\n").unwrap();
    path
}

#[cfg(unix)]
fn write_capture_script(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("capture-url.sh");
    std::fs::write(
        &path,
        "#!/bin/sh\nprintf '%s' \"$1\" > \"$(dirname \"$0\")/captured-url.txt\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A relative `--path` is answered as the user spelled it; `--root` is what makes it absolute.
///
/// The read prints the path it resolved in its failures, so absolutizing the spelling here would
/// rewrite a message nobody asked to change. This pins the no-root half, which predates `--root` and
/// must not move with `--config`'s resolution (which was always absolute).
#[test]
fn a_relative_path_keeps_its_spelling_unless_a_root_is_named() {
    let warnings = quiet();
    let given = PathBuf::from("NOPE.md");

    assert_eq!(
        super::resolve_changelog_path(&warnings, None, None, Some(given.clone()))
            .expect("a named --path is answered without touching the filesystem"),
        given,
        "with no --root, a relative --path keeps the spelling the user wrote"
    );

    let resolved = super::resolve_changelog_path(&warnings, Some(Path::new("nested")), None, Some(given))
        .expect("a named --path is answered without touching the filesystem");
    assert!(
        resolved.is_absolute() && resolved.ends_with(Path::new("nested/NOPE.md")),
        "with --root, a relative --path resolves against the repository the invocation named, got {}",
        resolved.display()
    );
}
