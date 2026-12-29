//! #288 S3: a bump stamps the release date its caller supplies, not the wall clock.
//!
//! Host-independent on purpose. The five `#![cfg(unix)]` suites assert the same property on the
//! rendered bytes, but they are compiled out on a non-unix host, so this file is what proves the
//! property everywhere. A shape regex cannot see the defect it pins: a bump that stamps *today*
//! renders a perfectly valid `YYYY-MM-DD`, and only equality against a value the test supplied can
//! tell the two apart.

mod common;

use common::*;
use cutver::bump::plan::read_only;
use cutver::bump::run as bump_run;
use cutver::bump::{BumpLevel, PublishRequest, run_publish};
use cutver::semver_bump::Bump;

/// A date no run of this suite can reach by reading the clock, so "today" is never the answer.
const RELEASE_DATE: &str = "2031-07-04";

#[test]
fn a_bump_stamps_the_release_date_its_caller_supplies() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-release-date");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();
    let cfg = load_config(fixture);

    bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).expect("a bump in a clean fixture must run");

    let changelog = fixture.read("CHANGELOG.md");
    assert_eq!(
        release_heading_date(&changelog, "v1.3.0"),
        RELEASE_DATE,
        "the bump must stamp the date its caller supplied, not the wall clock:\n{changelog}"
    );
    assert!(
        changelog.contains(&format!("## [v1.3.0] - {RELEASE_DATE}\n")),
        "the whole heading must carry the supplied date:\n{changelog}"
    );
}

/// Two dates no run of this suite can reach by reading the clock: the first is in the past and the
/// second in the future, so a run that falls back to `SystemTime::now()` fails one half or the
/// other, and a run that caches the first value fails the second.
const FIRST_DATE: &str = "1999-01-01";
const SECOND_DATE: &str = "2099-12-31";

#[test]
fn consecutive_bumps_stamp_the_date_each_run_supplies() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-release-date-twice");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();
    let cfg = load_config(fixture);

    bump_run(&cfg, Bump::Patch, false, &[], None, FIRST_DATE).expect("the first bump runs");
    bump_run(&cfg, Bump::Patch, false, &[], None, SECOND_DATE).expect("the second bump runs");

    let changelog = fixture.read("CHANGELOG.md");
    assert_eq!(
        release_heading_date(&changelog, "v1.2.4"),
        FIRST_DATE,
        "the first entry keeps the date its own run supplied:\n{changelog}"
    );
    assert_eq!(
        release_heading_date(&changelog, "v1.2.5"),
        SECOND_DATE,
        "the second entry carries the second supplied date, not the first and not today:\n{changelog}"
    );
}

#[test]
fn the_plan_preview_and_the_bump_stamp_the_date_each_call_supplies() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("bump-release-date-plan");
    write_fixture(
        &guard,
        r#"[preflight]
check = "true""#,
    );
    let fixture = guard.fixture();
    let cfg = load_config(fixture);

    let plan =
        read_only(&cfg, BumpLevel::Patch, &[], false, None, FIRST_DATE).expect("a read-only plan of a clean fixture");
    assert!(
        plan.notes.starts_with(&format!("## [v1.2.4] - {FIRST_DATE}\n")),
        "the preview must head the entry with the date it was given: {}",
        plan.notes
    );

    bump_run(&cfg, Bump::Patch, false, &[], None, SECOND_DATE).expect("the bump runs");
    let changelog = fixture.read("CHANGELOG.md");
    assert_eq!(
        release_heading_date(&changelog, "v1.2.4"),
        SECOND_DATE,
        "the bump stamps its own supplied date, not the preview's:\n{changelog}"
    );
}

#[test]
fn a_publish_interpolates_the_date_it_is_given() {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let guard = FixtureGuard::new("publish-release-date");
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"

[publish]
commands = ["echo release-date={{ date }}"]

[git]
tag_prefix = "v"
"#,
    );
    init_git_repo(fixture);
    initial_commit(fixture);
    let cfg = load_config(fixture);

    let summary = run_publish(
        &cfg,
        &PublishRequest {
            tag: "v1.2.3".to_string(),
            commit: None,
            notes_file: None,
            require_gate: Vec::new(),
            dry_run: true,
            resume: false,
            release_date: SECOND_DATE.to_string(),
            package: None,
        },
    )
    .expect("a dry-run publish of a declared version must plan");

    assert_eq!(
        summary.publish_commands,
        vec![format!("echo release-date={SECOND_DATE}")],
        "the closing phase interpolates the date its caller supplied, not the wall clock"
    );
}
