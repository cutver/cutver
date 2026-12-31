//! #167 S7: an entry whose body starts at `###` is found again by both lookups that read it back.
//!
//! `cutver changelog show <version>` (#30) and `cutver changelog latest` (#25) do not parse the body
//! they print; they find the entry by its `## [<version>] - <date>` heading. The host writes that
//! heading for any body that does not declare one, which is why a plugin's categories belong at `###`
//! and not at `##`: a body that starts at `##` takes the heading over, the anchor is never written,
//! and the entry lands in the file and cannot be found again.
//!
//! The write half here is the host's own authority, `compute_update` — the same call
//! `bump::exec::changelog` makes with the body a `format = "plugin"` renderer returned. The read half
//! is the two CLI lookups against a plain file.
//!
//! Deliberately portable (no `#![cfg(unix)]`): neither half needs a process plugin or a git
//! repository. The suites that exercise a real plugin invocation (`tests/changelog_plugin.rs`) and a
//! real repository (`tests/e2e_changelog_cli.rs`) are `#![cfg(unix)]`, so a pin written there compiles
//! out on Windows and proves nothing on this host.

mod common;

use common::*;
use cutver::changelog::{ReleaseContext, compute_update};

/// The body `github-releases` renders once its categories sit at `###`: sections, no anchor.
const PLUGIN_BODY: &str = "### Features\n- add helm adapter\n\n### Bug Fixes\n- correct tag prefix";

const CONFIG: &str = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
format = "plugin"
plugin = "github-releases"
"#;

/// An older, already anchored entry, so the reads below have a neighbour to stay out of.
const PREVIOUS_ENTRY: &str = "# Changelog\n\n## [1.0.0] - 2026-04-01\n\n### Features\n- first release\n";

const NEW_HEADING: &str = "## [1.1.0] - 2026-05-04";

fn release_context() -> ReleaseContext {
    ReleaseContext {
        version: "1.1.0".to_string(),
        tag: "v1.1.0".to_string(),
        date: "2026-05-04".to_string(),
        ..Default::default()
    }
}

/// The document the host writes for a release whose body is plugin-rendered.
fn host_written_changelog() -> String {
    compute_update(PREVIOUS_ENTRY, "1.1.0", PLUGIN_BODY, false, None, &release_context())
        .expect("the update computes")
        .expect("a version the document does not carry yet prepends a section")
}

/// A fixture repository holding the document the host wrote.
fn fixture_with_host_written_entry(name: &str) -> FixtureGuard {
    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();
    fixture.write("cutver.toml", CONFIG);
    fixture.write("package.json", r#"{"version": "1.1.0"}"#);
    fixture.write("CHANGELOG.md", &host_written_changelog());
    guard
}

#[test]
fn the_host_anchors_a_body_that_starts_at_h3() {
    let document = host_written_changelog();

    assert_eq!(
        document.matches(NEW_HEADING).count(),
        1,
        "the host must stamp the version anchor once, above the plugin body:\n{document}"
    );
    assert!(
        document.contains(&format!("{NEW_HEADING}\n\n{PLUGIN_BODY}")),
        "the plugin body must follow the anchor unchanged, at the level the plugin wrote it:\n{document}"
    );
    assert!(
        document
            .lines()
            .filter(|line| line.starts_with("## "))
            .all(|line| line.starts_with("## [")),
        "every level-2 line must be a version anchor: a plugin body at `###` owns nothing, so its \
         categories must never be promoted to `##`:\n{document}"
    );
}

#[test]
fn changelog_show_finds_a_plugin_shaped_entry() {
    let guard = fixture_with_host_written_entry("plugin-lookup-show");

    let output = cutver_command(&guard.fixture().dir)
        .args(["changelog", "show", "1.1.0", "--include-header"])
        .output()
        .expect("failed to run cutver");
    assert!(
        output.status.success(),
        "`changelog show 1.1.0` must find the entry the host anchored, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(NEW_HEADING),
        "the lookup must read the entry back through its anchor, got: {stdout}"
    );
    assert!(
        stdout.contains(PLUGIN_BODY),
        "the lookup must print the plugin body it found, got: {stdout}"
    );
    assert!(
        !stdout.contains("first release"),
        "`show` must print the requested entry, not its neighbour, got: {stdout}"
    );
}

#[test]
fn changelog_latest_finds_a_plugin_shaped_entry() {
    let guard = fixture_with_host_written_entry("plugin-lookup-latest");

    let output = cutver_command(&guard.fixture().dir)
        .args(["changelog", "latest"])
        .output()
        .expect("failed to run cutver");
    assert!(
        output.status.success(),
        "`changelog latest` must find the newest entry the host anchored, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(PLUGIN_BODY),
        "the newest entry is the plugin-rendered one, got: {stdout}"
    );
    assert!(
        !stdout.contains("first release"),
        "`latest` must print the newest entry only, got: {stdout}"
    );
}
