//! Behaviour tests for the release-notes drift check.
//!
//! Two rules, both blocking by decision ("Bloquear ambos huecos antes del bump"): every tag at or above
//! the configured floor has a non-blank notes file, and every commit the breaking classifier marks in a
//! tag's range is named in that tag's notes as `#PR` or as its 7-character short hash.

mod common;

use common::{Fixture, FixtureGuard, base_cutver_toml, git_available, load_config, run_git, run_git_ok, write_fixture};
use cutver::bump::doctor_notes;

/// A repository with one commit, `cutver.toml`, and the manifests the fixture needs.
fn repo(name: &str) -> Option<FixtureGuard> {
    if !git_available() {
        return None;
    }
    let guard = FixtureGuard::new(name);
    write_fixture(&guard, "");
    Some(guard)
}

fn commit(fixture: &Fixture, message: &str) -> String {
    fixture.write("work.txt", message);
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-m", message, "-q"]);
    let out = run_git(&fixture.dir, &["rev-parse", "--short=7", "HEAD"]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn notes(fixture: &Fixture, tag: &str, body: &str) {
    fixture.write(format!(".github/releases/{tag}.md"), body);
}

#[test]
fn a_tag_without_a_notes_file_is_drift() {
    let Some(guard) = repo("notes-missing") else { return };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert_eq!(drift.missing_files, vec!["v1.0.0".to_string()]);
}

#[test]
fn a_whitespace_only_notes_file_is_drift() {
    let Some(guard) = repo("notes-blank") else { return };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    notes(&fixture, "v1.0.0", "  \n\t\n");

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert_eq!(drift.missing_files, vec!["v1.0.0".to_string()]);
}

#[test]
fn a_blank_notes_file_is_owned_by_the_same_tag_that_the_drift_names() {
    let Some(guard) = repo("notes-two-tags") else { return };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    notes(&fixture, "v1.0.0", "notes for the first tag\n");
    commit(&fixture, "feat(cli): add a flag (#5)");
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    notes(&fixture, "v1.1.0", "\n   \n");

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert_eq!(drift.missing_files, vec!["v1.1.0".to_string()]);
}

#[test]
fn a_breaking_commit_the_notes_never_name_is_drift() {
    let Some(guard) = repo("notes-breaking-unreferenced") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    notes(&fixture, "v1.0.0", "first notes\n");

    let hash = commit(&fixture, "feat(cli)!: drop the legacy flag (#7)");
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    notes(
        &fixture,
        "v1.1.0",
        "A release that changed configuration.\n\n- Fixed the cache (#9).\n",
    );

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert!(
        drift.missing_files.is_empty(),
        "both tags have notes: {:?}",
        drift.missing_files
    );
    assert_eq!(
        drift.unreferenced_breaking.len(),
        1,
        "{:?}",
        drift.unreferenced_breaking
    );
    assert_eq!(drift.unreferenced_breaking[0].tag, "v1.1.0");
    assert_eq!(drift.unreferenced_breaking[0].short_hash, hash);
}

#[test]
fn naming_the_pull_request_clears_the_breaking_drift() {
    let Some(guard) = repo("notes-breaking-pr") else { return };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    notes(&fixture, "v1.0.0", "first notes\n");
    commit(&fixture, "feat(cli)!: drop the legacy flag (#7)");
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    notes(
        &fixture,
        "v1.1.0",
        "**The legacy flag is gone** ([#7](https://example.invalid/pull/7)).\n",
    );

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert!(drift.is_empty(), "expected no drift, got {drift:?}");
}

#[test]
fn naming_the_short_hash_clears_the_breaking_drift() {
    let Some(guard) = repo("notes-breaking-hash") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    notes(&fixture, "v1.0.0", "first notes\n");
    let hash = commit(&fixture, "feat(cli)!: drop the legacy flag");
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    notes(&fixture, "v1.1.0", &format!("The legacy flag is gone ({hash}).\n"));

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert!(drift.is_empty(), "expected no drift, got {drift:?}");
}

#[test]
fn a_pull_request_number_that_only_contains_the_digits_is_not_a_reference() {
    let Some(guard) = repo("notes-breaking-prefix") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    notes(&fixture, "v1.0.0", "first notes\n");
    commit(&fixture, "feat(cli)!: drop the legacy flag (#7)");
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    // `#70` must not satisfy `#7`: the boundary is the whole number, not a prefix of it.
    notes(
        &fixture,
        "v1.1.0",
        "Fixed something else entirely ([#70](https://example.invalid/pull/70)).\n",
    );

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert_eq!(
        drift.unreferenced_breaking.len(),
        1,
        "a longer number must not count as the reference: {:?}",
        drift.unreferenced_breaking
    );
}

#[test]
fn the_floor_puts_older_tags_out_of_scope() {
    let Some(guard) = repo("notes-floor") else { return };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    commit(&fixture, "feat(cli): add a flag (#5)");
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    notes(&fixture, "v1.1.0", "only the newer tag has notes\n");
    fixture.write(
        "cutver.toml",
        &base_cutver_toml("").replace("[changelog]", "[release_notes]\nsince = \"v1.1.0\"\n\n[changelog]"),
    );

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert!(
        drift.missing_files.is_empty(),
        "v1.0.0 predates the floor and is history, not debt: {:?}",
        drift.missing_files
    );
}

#[test]
fn a_floating_major_tag_is_not_required_to_have_notes() {
    let Some(guard) = repo("notes-floating") else { return };
    let fixture = guard.fixture();
    run_git_ok(&fixture.dir, &["tag", "v1.0.0"]);
    notes(&fixture, "v1.0.0", "first notes\n");
    run_git_ok(&fixture.dir, &["tag", "v2"]);

    let drift = doctor_notes(&load_config(&fixture)).expect("the check must read a healthy repository");
    assert!(
        drift.missing_files.is_empty(),
        "a floating major tag points at a release, it is not one: {:?}",
        drift.missing_files
    );
}
