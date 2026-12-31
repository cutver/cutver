//! S9-S11 of `odd/tasks/release-notes-gates.md`: the tag a bump is about to cut is gated too.
//!
//! Before this, both notes rules only saw tags that already existed, so a dispatch could cut a brand-new
//! tag with no notes file at all and fall back to rendering the template (L10). The gate now lives in the
//! bump pipeline: after the plan knows the tag, and before the `[preflight]` commands, the plugin
//! `on_pre_bump` hook and the `pre_bump` hook run. Declaring `[release_notes]` is what turns it on, so a
//! configuration without the table keeps bumping exactly as it did.

mod common;

use std::path::Path;

use common::{
    Fixture, FixtureGuard, base_cutver_toml, cutver_command, git_available, run_git, run_git_ok, write_fixture,
};

/// `base_cutver_toml` plus the table that opts the fixture into the gate.
fn gated_toml(preflight: &str, table: &str) -> String {
    format!("{}\n[release_notes]\n{table}", base_cutver_toml(preflight))
}

fn repo(name: &str, toml: &str, preflight: &str) -> Option<FixtureGuard> {
    if !git_available() {
        return None;
    }
    let guard = FixtureGuard::new(name);
    write_fixture(&guard, preflight);
    let fixture = guard.fixture();
    fixture.write("cutver.toml", toml);
    run_git_ok(fixture.dir.as_path(), &["add", "-A"]);
    // The ungated fixture already carries the base file, so there is often nothing to commit.
    let clean = run_git(fixture.dir.as_path(), &["diff", "--cached", "--quiet"]);
    if !clean.status.success() {
        run_git_ok(
            fixture.dir.as_path(),
            &["commit", "-m", "chore: configure the release", "-q"],
        );
    }
    Some(guard)
}

fn commit(fixture: &Fixture, message: &str) -> String {
    fixture.write("work.txt", message);
    run_git_ok(fixture.dir.as_path(), &["add", "-A"]);
    run_git_ok(fixture.dir.as_path(), &["commit", "-m", message, "-q"]);
    short_hash(fixture)
}

fn short_hash(fixture: &Fixture) -> String {
    let out = run_git(fixture.dir.as_path(), &["rev-parse", "--short=7", "HEAD"]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn head(fixture: &Fixture) -> String {
    let out = run_git(fixture.dir.as_path(), &["rev-parse", "HEAD"]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Writes the notes file and commits it: the convention is that notes are in the repository before the
/// release that publishes them, and the fixture's `require_clean_tree` enforces that they are.
fn notes(fixture: &Fixture, tag: &str, body: &str) {
    fixture.write(format!(".github/releases/{tag}.md"), body);
    run_git_ok(fixture.dir.as_path(), &["add", "-A"]);
    run_git_ok(
        fixture.dir.as_path(),
        &["commit", "-m", &format!("docs(release): the {tag} notes"), "-q"],
    );
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = cutver_command(dir)
        .args(args)
        .output()
        .expect("the cutver binary must run");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn tags(fixture: &Fixture) -> String {
    let out = run_git(fixture.dir.as_path(), &["tag", "--list"]);
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_release_without_its_own_notes_is_refused_before_anything_runs() {
    // The preflight command cannot exist: if the gate were ordered after it, the failure would be the
    // preflight's, not the notes refusal.
    let Some(guard) = repo(
        "bump-notes-missing",
        &gated_toml("[preflight]\ntests = \"cutver-definitely-not-a-real-command\"\n", ""),
        "[preflight]\ntests = \"cutver-definitely-not-a-real-command\"\n",
    ) else {
        return;
    };
    let fixture = guard.fixture();
    commit(fixture, "feat(cli): add a flag (#12)");
    let before = fixture.read("package.json");
    let head_before = head(fixture);

    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);

    assert_eq!(code, Some(1), "a missing notes file must fail the bump: {stderr}");
    assert!(
        stderr.contains(".github/releases/v1.2.4.md"),
        "the refusal names the file the tag needs: {stderr}"
    );
    assert!(
        !stderr.contains("cutver-definitely-not-a-real-command"),
        "the gate runs before the preflight suite: {stderr}"
    );
    assert!(stderr.contains("Fix:"), "the refusal says what to do: {stderr}");
    assert_eq!(fixture.read("package.json"), before, "no manifest may change");
    assert_eq!(head(fixture), head_before, "no commit may be made");
    assert_eq!(tags(fixture), "", "no tag may be cut");
}

#[test]
fn a_notes_file_that_is_only_whitespace_is_refused_like_a_missing_one() {
    let Some(guard) = repo("bump-notes-blank", &gated_toml("", ""), "") else {
        return;
    };
    let fixture = guard.fixture();
    commit(fixture, "feat(cli): add a flag (#12)");
    notes(fixture, "v1.2.4", "  \n\t\n");

    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);

    assert_eq!(code, Some(1), "a blank notes file must fail the bump: {stderr}");
    assert!(
        stderr.contains(".github/releases/v1.2.4.md"),
        "the refusal names the file: {stderr}"
    );
}

#[test]
fn the_release_passes_once_the_pending_notes_name_its_pull_request() {
    let Some(guard) = repo("bump-notes-named", &gated_toml("", ""), "") else {
        return;
    };
    let fixture = guard.fixture();
    commit(fixture, "feat(cli): add a flag (#12)");
    notes(fixture, "v1.2.4", "# v1.2.4\n\n- the flag (#12)\n");

    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);

    assert_eq!(code, Some(0), "named notes must let the release through: {stderr}");
    assert_eq!(tags(fixture), "v1.2.4\n", "the tag is cut");
}

#[test]
fn a_breaking_commit_the_pending_notes_never_name_is_refused_until_it_is_named() {
    let Some(guard) = repo("bump-notes-breaking", &gated_toml("", ""), "") else {
        return;
    };
    let fixture = guard.fixture();
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.2.3"]);
    let breaking = commit(fixture, "feat(api)!: drop the legacy endpoint (#20)");
    notes(fixture, "v1.2.4", "# v1.2.4\n\n- unrelated work\n");

    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);

    assert_eq!(code, Some(1), "an unnamed breaking commit must fail the bump: {stderr}");
    assert!(
        stderr.contains(&breaking),
        "the refusal names the commit's short hash ({breaking}): {stderr}"
    );

    // The same run passes once the notes name it, which is the whole fix the refusal asks for.
    notes(
        fixture,
        "v1.2.4",
        &format!("# v1.2.4\n\n- drop the legacy endpoint ({breaking})\n"),
    );
    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);
    assert_eq!(code, Some(0), "naming the commit releases it: {stderr}");
    assert_eq!(tags(fixture), "v1.2.3\nv1.2.4\n");
}

#[test]
fn the_pending_range_starts_at_the_previous_tag_and_not_at_the_first_commit() {
    let Some(guard) = repo("bump-notes-range", &gated_toml("", ""), "") else {
        return;
    };
    let fixture = guard.fixture();
    commit(fixture, "feat(api)!: drop the ancient endpoint (#9)");
    run_git_ok(fixture.dir.as_path(), &["tag", "v1.2.3"]);
    commit(fixture, "fix(cli): keep the output stable (#21)");
    notes(fixture, "v1.2.4", "# v1.2.4\n\n- keep the output stable (#21)\n");

    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);

    assert_eq!(
        code,
        Some(0),
        "a break that the previous tag already released is not this tag's debt: {stderr}"
    );
}

#[test]
fn a_pending_release_below_the_floor_is_out_of_scope() {
    let Some(guard) = repo("bump-notes-floor", &gated_toml("", "since = \"v2.0.0\"\n"), "") else {
        return;
    };
    let fixture = guard.fixture();
    commit(fixture, "feat(api)!: drop the legacy endpoint (#20)");

    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);

    assert_eq!(
        code,
        Some(0),
        "1.2.4 is below the v2.0.0 floor, so the gate does not hold it: {stderr}"
    );
}

#[test]
fn the_table_absent_keeps_bumping_as_before() {
    let Some(guard) = repo("bump-notes-absent", &base_cutver_toml(""), "") else {
        return;
    };
    let fixture = guard.fixture();
    commit(fixture, "feat(cli): add a flag (#12)");

    let (code, _stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch"]);

    assert_eq!(
        code,
        Some(0),
        "declaring [release_notes] is what opts a project into the gate: {stderr}"
    );
    assert_eq!(tags(fixture), "v1.2.4\n");
}

#[test]
fn the_dry_run_refuses_for_the_reason_the_release_would_refuse() {
    let Some(guard) = repo("bump-notes-dry-run", &gated_toml("", ""), "") else {
        return;
    };
    let fixture = guard.fixture();
    commit(fixture, "feat(cli): add a flag (#12)");
    let head_before = head(fixture);

    let (code, stdout, stderr) = run(&fixture.dir, &["release", "bump", "patch", "--dry-run", "--json"]);

    assert_eq!(
        code,
        Some(1),
        "a rehearsal that cannot fail for the release's own reason lies: stdout: {stdout}, stderr: {stderr}"
    );
    assert!(
        stderr.contains(".github/releases/v1.2.4.md"),
        "the rehearsal reports the same missing file: {stderr}"
    );
    assert!(!stdout.contains("\"tag\""), "no release summary is emitted: {stdout}");
    assert_eq!(head(fixture), head_before, "a dry run writes no commit");
    assert_eq!(tags(fixture), "");
}
