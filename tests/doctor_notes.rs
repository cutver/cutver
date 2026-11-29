//! Behaviour tests for the release-notes drift check.
//!
//! Two rules, both blocking by decision ("Bloquear ambos huecos antes del bump"): every tag at or above
//! the configured floor has a non-blank notes file, and every commit the breaking classifier marks in a
//! tag's range is named in that tag's notes as `#PR` or as its 7-character short hash.

mod common;

use common::{
    Fixture, FixtureGuard, base_cutver_toml, cutver_command, git_available, load_config, run_git, run_git_ok,
    write_fixture,
};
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
    run_git_ok(fixture.dir.as_path(), &["add", "-A"]);
    run_git_ok(fixture.dir.as_path(), &["commit", "-m", message, "-q"]);
    let out = run_git(fixture.dir.as_path(), &["rev-parse", "--short=7", "HEAD"]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn notes(fixture: &Fixture, tag: &str, body: &str) {
    fixture.write(format!(".github/releases/{tag}.md"), body);
}

#[test]
fn a_tag_without_a_notes_file_is_drift() {
    let Some(guard) = repo("notes-missing") else { return };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert_eq!(drift.missing_files, vec!["v1.0.0".to_string()]);
}

#[test]
fn a_whitespace_only_notes_file_is_drift() {
    let Some(guard) = repo("notes-blank") else { return };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "  \n\t\n");

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert_eq!(drift.missing_files, vec!["v1.0.0".to_string()]);
}

#[test]
fn a_blank_notes_file_is_owned_by_the_same_tag_that_the_drift_names() {
    let Some(guard) = repo("notes-two-tags") else { return };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "notes for the first tag\n");
    commit(fixture, "feat(cli): add a flag (#5)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    notes(fixture, "v1.1.0", "\n   \n");

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert_eq!(drift.missing_files, vec!["v1.1.0".to_string()]);
}

#[test]
fn a_breaking_commit_the_notes_never_name_is_drift() {
    let Some(guard) = repo("notes-breaking-unreferenced") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "first notes\n");

    let hash = commit(fixture, "feat(cli)!: drop the legacy flag (#7)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    notes(
        fixture,
        "v1.1.0",
        "A release that changed configuration.\n\n- Fixed the cache (#9).\n",
    );

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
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
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "first notes\n");
    commit(fixture, "feat(cli)!: drop the legacy flag (#7)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    notes(
        fixture,
        "v1.1.0",
        "**The legacy flag is gone** ([#7](https://example.invalid/pull/7)).\n",
    );

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert!(drift.is_empty(), "expected no drift, got {drift:?}");
}

#[test]
fn naming_the_short_hash_clears_the_breaking_drift() {
    let Some(guard) = repo("notes-breaking-hash") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "first notes\n");
    let hash = commit(fixture, "feat(cli)!: drop the legacy flag");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    notes(fixture, "v1.1.0", &format!("The legacy flag is gone ({hash}).\n"));

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert!(drift.is_empty(), "expected no drift, got {drift:?}");
}

#[test]
fn a_pull_request_number_that_only_contains_the_digits_is_not_a_reference() {
    let Some(guard) = repo("notes-breaking-prefix") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "first notes\n");
    commit(fixture, "feat(cli)!: drop the legacy flag (#7)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    // `#70` must not satisfy `#7`: the boundary is the whole number, not a prefix of it.
    notes(
        fixture,
        "v1.1.0",
        "Fixed something else entirely ([#70](https://example.invalid/pull/70)).\n",
    );

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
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
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    commit(fixture, "feat(cli): add a flag (#5)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    notes(fixture, "v1.1.0", "only the newer tag has notes\n");
    fixture.write(
        "cutver.toml",
        &base_cutver_toml("").replace("[changelog]", "[release_notes]\nsince = \"v1.1.0\"\n\n[changelog]"),
    );

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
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
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "first notes\n");
    run_git_ok(fixture.dir.as_path(), &["tag", "v2"]);

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert!(
        drift.missing_files.is_empty(),
        "a floating major tag points at a release, it is not one: {:?}",
        drift.missing_files
    );
}

/// The CLI half of the file rule: `doctor --check-notes` fails the run with the drift exit code and
/// prints, on stderr, the block a maintainer reads — the heading that names the rule, and the tag
/// whose notes file is missing.
#[test]
fn doctor_check_notes_exits_two_and_prints_the_drift_block() {
    let Some(guard) = repo("cli-notes-missing") else { return };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);

    let output = cutver_command(fixture.dir.as_path())
        .args(["doctor", "--check-notes"])
        .output()
        .expect("failed to execute the cutver binary");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(2),
        "notes drift is drift: exit `2`, the same code version drift gets. stdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stderr.contains("Release notes drift detected:"),
        "the human block names the rule it broke; stderr: {stderr}"
    );
    assert!(
        stderr.contains("Tags in scope with no notes file:"),
        "the block says which half of the rule failed; stderr: {stderr}"
    );
    assert!(
        stderr.contains("v1.0.0"),
        "the tag to fix is named, or the reader has to search for it; stderr: {stderr}"
    );
    assert!(
        stdout.is_empty(),
        "a drifted run renders no dashboard: only a clean run has a diagnosis to print. stdout: {stdout}"
    );
}

/// The machine half of the same run: the outcome `ok` reports, the `notes` check in its documented
/// third position, and the tag to fix as `notes_drift.missing_files[0]` instead of a sentence.
#[test]
fn doctor_check_notes_json_carries_the_missing_file_under_the_pinned_key() {
    let Some(guard) = repo("cli-notes-json") else { return };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);

    let output = cutver_command(fixture.dir.as_path())
        .args(["doctor", "--check-notes", "--json"])
        .output()
        .expect("failed to execute the cutver binary");

    assert_eq!(
        output.status.code(),
        Some(2),
        "`--json` changes the channel, never the outcome; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let document: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|err| panic!("`doctor --check-notes --json` must write one object on stdout: {err}\n{stdout}"));
    assert_eq!(document["ok"], false, "drift is not ok: {stdout}");
    let notes = document["checks"]
        .as_array()
        .and_then(|checks| checks.get(2))
        .unwrap_or_else(|| panic!("`notes` is the third check, after `versions` and `changelog`: {stdout}"));
    assert_eq!(
        (notes["name"].as_str(), notes["status"].as_str()),
        (Some("notes"), Some("drift")),
        "the check that found the drift says so: {stdout}"
    );
    assert_eq!(
        document["notes_drift"]["missing_files"][0].as_str(),
        Some("v1.0.0"),
        "the tag to fix is the payload, not prose: {stdout}"
    );
    assert_eq!(
        document["notes_drift"]["unreferenced_breaking"],
        serde_json::json!([]),
        "an empty result is an empty array, never absent: {stdout}"
    );
}

#[test]
fn the_floor_narrows_which_tags_are_checked_not_which_commits_their_range_covers() {
    let Some(guard) = repo("notes-floor-range") else { return };
    let fixture = guard.fixture();
    // A breaking commit below the floor, named nowhere. It must not be attributed to a tag above
    // the floor: that tag's range starts at the immediately preceding tag, whether or not that tag
    // is itself in scope.
    commit(fixture, "feat(cli)!: drop the legacy flag (#3)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    commit(fixture, "feat(cli): add a flag (#4)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    notes(fixture, "v1.1.0", "Names nothing breaking (#4).\n");
    commit(fixture, "fix(cli): keep the cache warm (#5)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.2.0"]);
    notes(fixture, "v1.2.0", "Nothing breaking here (#5).\n");
    fixture.write(
        "cutver.toml",
        &base_cutver_toml("").replace("[changelog]", "[release_notes]\nsince = \"v1.1.0\"\n\n[changelog]"),
    );

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert!(
        drift.is_empty(),
        "the pre-floor commit belongs to no in-scope range: {drift:?}"
    );
}

#[test]
fn a_documentation_commit_that_quotes_the_breaking_token_is_not_a_break() {
    let Some(guard) = repo("notes-docs-quotes-token") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.0.0"]);
    notes(fixture, "v1.0.0", "first notes\n");
    // The v0.21.0 notes commit in cutver's own history: its body documents the rule, so it carries
    // the token the classifier looks for. Writing notes is not a compatibility break.
    commit(
        fixture,
        "docs(release): the v1.1.0 notes (#362)\n\nBREAKING CHANGE: a `minor` release now refuses to run when the range declares nothing.",
    );
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.1.0"]);
    // The notes name the change that shipped (#307), never the pull request that wrote them (#362).
    notes(
        fixture,
        "v1.1.0",
        "The range's one shape change (#307). Nothing else moves.\n",
    );

    let drift = doctor_notes(&load_config(fixture)).expect("the check must read a healthy repository");
    assert!(drift.is_empty(), "a docs commit cannot break a consumer: {drift:?}");
}
