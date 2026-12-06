//! #288 S3: a bump stamps the release date its caller supplies, not the wall clock.
//!
//! Host-independent on purpose. The five `#![cfg(unix)]` suites assert the same property on the
//! rendered bytes, but they are compiled out on a non-unix host, so this file is what proves the
//! property everywhere. A shape regex cannot see the defect it pins: a bump that stamps *today*
//! renders a perfectly valid `YYYY-MM-DD`, and only equality against a value the test supplied can
//! tell the two apart.

mod common;

use common::*;
use cutver::bump::run as bump_run;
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
