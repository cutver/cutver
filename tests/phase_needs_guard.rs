//! The guard behind `[needs.<phase>]` (#326 gap 8, S6-S8): an unmet declaration refuses before the
//! first irreversible step of the phase it was declared for, and a project that declares nothing — or
//! whose declarations are met — behaves exactly as it did before the table existed.
//!
//! Every test drives the binary, because the contract is the child's: its exit code, what stderr says,
//! and the repository state the run left behind. The two variables below are named in full and removed
//! from every child before they are set, so no host variable decides an assertion, and the names are
//! ones no host exports.
//!
//! What is not reached from a command is said here instead of being invented: the pre-commit backstop
//! in `bump/exec/pipeline.rs` re-asks the same question a few lines after `prepare()` did, and no
//! portable hook can unset a need between the two, so it is covered by construction rather than by a
//! test that would have to delete a file through a platform-specific shell.

mod common;

use std::path::Path;
use std::process::Output;

use common::{
    CHANGELOG_MD, Fixture, FixtureGuard, PACKAGE_JSON, commit_count, cutver_command, git_available,
    head_commit_message, init_git_repo, initial_commit, run_git, run_git_ok, tag_exists,
};

/// A variable no host exports, removed from every child before it is set: the need is unmet because it
/// is absent.
const UNSET_NEED: &str = "CUTVER_TEST_GUARD_UNSET_TOKEN";

/// A variable this suite always sets to a value: the same need, met.
const SET_NEED: &str = "CUTVER_TEST_GUARD_SET_TOKEN";

/// The two variables above, removed from every child so only the test decides them.
const NEED_VARIABLES: [&str; 2] = [UNSET_NEED, SET_NEED];

/// A `cutver.toml` with one JSON manifest, a changelog to render notes from, and `extra` verbatim —
/// the `[needs.<phase>]` and `[publish]` tables each test names.
fn cutver_toml(extra: &str) -> String {
    format!(
        r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

{extra}
"#
    )
}

/// A committed workspace at `1.2.3`, because a release reads Git: `HEAD`, the branch and the
/// clean-tree guard.
fn fixture(name: &str, extra: &str) -> FixtureGuard {
    assert!(
        git_available(),
        "the git CLI is required for the release commands but was not found in PATH"
    );
    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write("cutver.toml", &cutver_toml(extra));
    init_git_repo(fixture);
    initial_commit(fixture);
    guard
}

/// Runs the binary with this suite's variables removed first, so each test states the whole
/// environment its assertions rest on.
fn run(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = cutver_command(dir);
    for name in NEED_VARIABLES {
        command.env_remove(name);
    }
    for (key, value) in env {
        command.env(key, value);
    }
    command
        .args(args)
        .output()
        .expect("failed to execute the cutver binary")
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

/// `git status --porcelain`, so "the tree is unchanged" is Git's answer rather than a file list this
/// suite remembered to check.
fn porcelain(fixture: &Fixture) -> String {
    let out = run_git(&fixture.dir, &["status", "--porcelain"]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The commit `HEAD` names, so a refusal can be shown to have created none.
fn head_sha(fixture: &Fixture) -> String {
    let out = run_git(&fixture.dir, &["rev-parse", "HEAD"]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Every tag in the repository, sorted: one `!tag_exists(tag)` cannot see a tag the run named
/// something else.
fn tags(fixture: &Fixture) -> Vec<String> {
    let out = run_git(&fixture.dir, &["tag", "-l"]);
    let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| line.to_string())
        .filter(|line| !line.is_empty())
        .collect();
    names.sort();
    names
}

/// Replaces the fixture's own absolute path and every abbreviated commit id, so two runs in two
/// directories can be compared byte for byte without the directory or the sha of an otherwise
/// identical commit deciding the difference.
fn normalize(text: &str, fixture: &Fixture) -> String {
    let text = text
        .replace(&fixture.dir.to_string_lossy().to_string(), "<root>")
        .replace('\\', "/");
    text.split_whitespace()
        .map(|token| {
            let bare = token.trim_matches(|c: char| !c.is_ascii_hexdigit());
            if bare.len() >= 7 && bare.chars().all(|c| c.is_ascii_hexdigit()) {
                token.replace(bare, "<sha>")
            } else {
                token.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// S6, S7: `bump` refuses an unmet `[needs.bump] env` before anything irreversible — no commit, no tag,
/// no manifest rewrite — and the refusal names the need, its kind, the declaring table and the remedy.
#[test]
fn bump_refuses_an_unmet_env_need_before_anything_is_written() {
    let guard = fixture("guard-bump-env", &format!("[needs.bump]\nenv = [\"{UNSET_NEED}\"]\n"));
    let fixture = guard.fixture();
    let before = commit_count(fixture);

    let output = run(&fixture.dir, &["release", "bump", "patch"], &[]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    for expected in [
        UNSET_NEED,
        "[needs.bump]",
        "cutver.toml",
        "env",
        "absent or empty",
        "Where:",
        "Fix:",
    ] {
        assert!(stderr.contains(expected), "the refusal names `{expected}`: {stderr}");
    }
    assert!(
        stdout_of(&output).is_empty(),
        "a refused release prints no report: {}",
        stdout_of(&output)
    );

    assert_eq!(commit_count(fixture), before, "no release commit was created");
    assert_eq!(tags(fixture), Vec::<String>::new(), "no tag was created");
    assert_eq!(porcelain(fixture), "", "the working tree is unchanged");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.2.3\""),
        "the manifest was not rewritten"
    );
    assert_eq!(
        fixture.read("CHANGELOG.md"),
        CHANGELOG_MD,
        "the changelog was not rewritten"
    );
}

/// S7, S8: the same bump, with the variable present and non-empty, proceeds exactly as a bump with no
/// declaration does — the guard refuses nothing it was not asked about.
#[test]
fn a_met_env_need_lets_the_same_bump_proceed() {
    let guard = fixture(
        "guard-bump-env-met",
        &format!("[needs.bump]\nenv = [\"{UNSET_NEED}\"]\n"),
    );
    let fixture = guard.fixture();
    let before = commit_count(fixture);

    let output = run(&fixture.dir, &["release", "bump", "patch"], &[(UNSET_NEED, "a-token")]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    assert_eq!(commit_count(fixture), before + 1, "the release commit was created");
    assert!(tag_exists(fixture, "v1.2.4"), "the release tag was created");
    assert_eq!(head_commit_message(fixture), "chore(release): v1.2.4");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.2.4\""),
        "the manifest was bumped"
    );
    assert!(
        fixture.read("CHANGELOG.md").contains("## [v1.2.4]"),
        "the changelog entry was prepended"
    );
    assert_eq!(porcelain(fixture), "", "the run left a clean tree");
}

/// S7: `bump --defer-publish` refuses an unmet `[needs.push]` before the tag exists, because the push
/// is the irreversible step that declaration guards — the defect the guard exists for is a bump that
/// tags first and cannot push afterwards.
#[test]
fn a_deferred_bump_refuses_an_unmet_push_need_before_the_tag_exists() {
    let guard = fixture(
        "guard-defer-push",
        &format!("[publish]\npush = true\n\n[needs.push]\nenv = [\"{UNSET_NEED}\"]\n"),
    );
    let fixture = guard.fixture();
    let before = commit_count(fixture);

    let output = run(&fixture.dir, &["release", "bump", "patch", "--defer-publish"], &[]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    for expected in [UNSET_NEED, "[needs.push]", "before the branch"] {
        assert!(stderr.contains(expected), "the refusal names `{expected}`: {stderr}");
    }
    assert_eq!(commit_count(fixture), before, "no release commit was created");
    assert_eq!(
        tags(fixture),
        Vec::<String>::new(),
        "no tag exists for the refusal to leave behind"
    );
    assert_eq!(porcelain(fixture), "", "the working tree is unchanged");
    assert!(fixture.read("package.json").contains("\"version\": \"1.2.3\""));
}

/// S7: `cutver publish` is the other entry point, reached without a plan, and it refuses an unmet
/// `[needs.publish]` before `create_tag` — the first irreversible step of the closing phase.
#[test]
fn publish_refuses_an_unmet_publish_need_without_creating_the_tag() {
    let guard = fixture(
        "guard-publish-env",
        &format!("[needs.publish]\nenv = [\"{UNSET_NEED}\"]\n"),
    );
    let fixture = guard.fixture();

    // The release is prepared with the need met: the deferred bump commits and stops before the tag.
    let prepared = run(
        &fixture.dir,
        &["release", "bump", "patch", "--defer-publish"],
        &[(UNSET_NEED, "a-token")],
    );
    assert_eq!(
        prepared.status.code(),
        Some(0),
        "the prepare phase must succeed before the closing phase is exercised: {}",
        stderr_of(&prepared)
    );
    assert!(
        !tag_exists(fixture, "v1.2.4"),
        "a deferred bump creates no tag, so the closing phase owns it"
    );
    let head = head_sha(fixture);

    let output = run(
        &fixture.dir,
        &["release", "publish", "--tag", "v1.2.4", "--commit", &head],
        &[],
    );

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    for expected in [UNSET_NEED, "[needs.publish]", "before the tag"] {
        assert!(stderr.contains(expected), "the refusal names `{expected}`: {stderr}");
    }
    assert!(
        !tag_exists(fixture, "v1.2.4"),
        "the tag is created after the guard, so a refusal leaves none: {:?}",
        tags(fixture)
    );
    assert_eq!(porcelain(fixture), "", "the working tree is unchanged");

    // S7: a dry run tags nothing, so the same closing phase rehearses without the need — the one
    // exception the guard is given, pinned here so it cannot silently become a refusal.
    let rehearsal = run(
        &fixture.dir,
        &["release", "publish", "--tag", "v1.2.4", "--commit", &head, "--dry-run"],
        &[],
    );
    assert_eq!(
        rehearsal.status.code(),
        Some(0),
        "a dry run refuses no declared need: {}",
        stderr_of(&rehearsal)
    );
    assert!(!tag_exists(fixture, "v1.2.4"), "a rehearsal tags nothing");

    // S8: the same command with the need met publishes exactly as it always did.
    let published = run(
        &fixture.dir,
        &["release", "publish", "--tag", "v1.2.4", "--commit", &head],
        &[(UNSET_NEED, "a-token")],
    );
    assert_eq!(
        published.status.code(),
        Some(0),
        "a met declaration refuses nothing: {}",
        stderr_of(&published)
    );
    assert!(tag_exists(fixture, "v1.2.4"), "the closing phase created the tag");
}

/// S7: `publish` is the other entry point, and it runs the closing phase — including the push when
/// `[publish] push` is on. An unmet `[needs.push]` must refuse there, before `create_tag`, or the tag
/// would exist and the push would be the step that discovers the missing grant.
#[test]
fn publish_refuses_an_unmet_push_need_before_the_tag_exists() {
    let guard = fixture(
        "guard-publish-push",
        &format!(
            "[publish]
push = true

[needs.push]
env = [\"{UNSET_NEED}\"]
"
        ),
    );
    let fixture = guard.fixture();

    // `[publish] push` is on, so the prepare phase pushes the branch: a workspace that declares a push
    // need without a remote to push to is not the case under test.
    let remote = Fixture::new("guard-publish-push-remote");
    run_git_ok(&remote.dir, &["init", "--bare", "-q"]);
    run_git_ok(
        &fixture.dir,
        &["remote", "add", "origin", &remote.dir.to_string_lossy()],
    );
    run_git_ok(&fixture.dir, &["push", "-q", "-u", "origin", "HEAD:refs/heads/main"]);

    let prepared = run(
        &fixture.dir,
        &["release", "bump", "patch", "--defer-publish"],
        &[(UNSET_NEED, "a-token")],
    );
    assert_eq!(
        prepared.status.code(),
        Some(0),
        "the prepare phase must succeed before the closing phase is exercised: {}",
        stderr_of(&prepared)
    );
    let head = head_sha(fixture);

    let output = run(
        &fixture.dir,
        &["release", "publish", "--tag", "v1.2.4", "--commit", &head],
        &[],
    );

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    for expected in [UNSET_NEED, "[needs.push]", "before the branch"] {
        assert!(stderr.contains(expected), "the refusal names `{expected}`: {stderr}");
    }
    assert!(
        !tag_exists(fixture, "v1.2.4"),
        "the push need is asked before the tag, so a refusal leaves none: {:?}",
        tags(fixture)
    );
    assert!(
        !stderr.contains("commit and tag"),
        "this boundary is before the tag, so the refusal cannot name one: {stderr}"
    );
    assert_eq!(porcelain(fixture), "", "the working tree is unchanged");
}

/// S6, S7: a `push` need is answered at two different boundaries, and a refusal may only claim what
/// its own boundary had already done. `cutver bump` asks it in `prepare()`, before the release commit
/// exists, so the refusal cannot say a commit and a tag "already exist locally": `HEAD` and
/// `git tag -l` are the proof that they do not.
#[test]
fn a_bump_refusal_of_an_unmet_push_need_claims_no_commit_or_tag() {
    let guard = fixture(
        "guard-bump-push-clause",
        &format!("[publish]\npush = true\n\n[needs.push]\nenv = [\"{UNSET_NEED}\"]\n"),
    );
    let fixture = guard.fixture();
    let head = head_sha(fixture);
    let before = commit_count(fixture);

    let output = run(&fixture.dir, &["release", "bump", "patch"], &[]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    assert!(stderr.contains(UNSET_NEED), "the refusal names the need: {stderr}");
    assert!(
        !stderr.contains("already exist locally"),
        "a refusal raised before the release commit cannot claim a commit or tag exists: {stderr}"
    );
    assert!(
        stderr.contains("Nothing was committed, tagged, pushed or published"),
        "the refusal states what it really left undone: {stderr}"
    );

    assert_eq!(head_sha(fixture), head, "no release commit was created");
    assert_eq!(commit_count(fixture), before, "no release commit was created");
    assert_eq!(
        tags(fixture),
        Vec::<String>::new(),
        "no tag exists for the refusal to name"
    );
    assert_eq!(porcelain(fixture), "", "the working tree is unchanged");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.2.3\""),
        "the manifest was not rewritten"
    );
}

/// S7: a rehearsal performs none of the steps a need guards, so `bump --dry-run` keeps the exit code
/// it had even when the declaration cannot be met — the documented exception, on the path where every
/// phase's needs are asked.
#[test]
fn a_dry_run_refuses_no_declared_need() {
    let guard = fixture(
        "guard-dry-run",
        &format!("[needs.bump]\nenv = [\"{UNSET_NEED}\"]\n\n[needs.publish]\npath = [\"tokens/missing.txt\"]\n"),
    );
    let fixture = guard.fixture();
    let before = commit_count(fixture);

    let output = run(&fixture.dir, &["release", "bump", "patch", "--dry-run"], &[]);

    assert_eq!(
        output.status.code(),
        Some(0),
        "a dry run commits, tags and pushes nothing, so no need guards it: {}",
        stderr_of(&output)
    );
    assert_eq!(commit_count(fixture), before, "a rehearsal creates no commit");
    assert_eq!(tags(fixture), Vec::<String>::new(), "a rehearsal creates no tag");
}

/// S3, S6: a `path` need reports the spelling the document wrote, never a resolved path, because a
/// diagnosis reports declarations and a reader has to find the line again. With the file in place the
/// same bump proceeds.
#[test]
fn a_path_need_names_the_declared_spelling_and_never_the_resolved_path() {
    let guard = fixture("guard-path", "[needs.bump]\npath = [\"secrets/bump-token.txt\"]\n");
    let fixture = guard.fixture();

    let output = run(&fixture.dir, &["release", "bump", "patch"], &[]);

    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout_of(&output));
    let stderr = stderr_of(&output);
    for expected in ["secrets/bump-token.txt", "[needs.bump]", "path", "cutver.toml"] {
        assert!(stderr.contains(expected), "the refusal names `{expected}`: {stderr}");
    }
    assert!(
        !stderr.contains(&fixture.dir.to_string_lossy().to_string()),
        "the refusal names the declaration, not the path it resolves to: {stderr}"
    );
    assert_eq!(tags(fixture), Vec::<String>::new(), "no tag was created");

    // The same declaration, met: the file exists and is readable, so the bump runs.
    fixture.write("secrets/bump-token.txt", "a token the phase reads\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-m", "chore: add the secret", "-q"]);
    let output = run(&fixture.dir, &["release", "bump", "patch"], &[]);

    assert_eq!(
        output.status.code(),
        Some(0),
        "the met declaration refuses nothing: {}",
        stderr_of(&output)
    );
    assert!(tag_exists(fixture, "v1.2.4"), "the release tag was created");
}

/// S8: a project whose declarations the host meets behaves byte for byte like one that declares
/// nothing — same stdout, same stderr, same exit code, same repository.
///
/// The comparison is against a second fixture built alongside this one, so the two runs cannot differ
/// by a fixture or a day; only the `[needs]` table differs between them.
#[test]
fn a_met_declaration_changes_nothing_an_undeclared_project_does() {
    let declared = fixture(
        "guard-met-declared",
        &format!("[needs.bump]\nenv = [\"{SET_NEED}\"]\npath = [\"secrets/bump-token.txt\"]\n"),
    );
    let declared_fixture = declared.fixture();
    declared_fixture.write("secrets/bump-token.txt", "a token the phase reads\n");
    run_git_ok(&declared_fixture.dir, &["add", "-A"]);
    run_git_ok(&declared_fixture.dir, &["commit", "-m", "chore: add the secret", "-q"]);

    let undeclared = fixture("guard-met-undeclared", "");
    let undeclared_fixture = undeclared.fixture();
    undeclared_fixture.write("secrets/bump-token.txt", "a token the phase reads\n");
    run_git_ok(&undeclared_fixture.dir, &["add", "-A"]);
    run_git_ok(
        &undeclared_fixture.dir,
        &["commit", "-m", "chore: add the secret", "-q"],
    );

    let env = [(SET_NEED, "a-token")];
    let with_needs = run(&declared_fixture.dir, &["release", "bump", "patch"], &env);
    let without_needs = run(&undeclared_fixture.dir, &["release", "bump", "patch"], &env);

    assert_eq!(
        with_needs.status.code(),
        without_needs.status.code(),
        "a met declaration cannot change the exit code: {}",
        stderr_of(&with_needs)
    );
    assert_eq!(
        normalize(&stdout_of(&with_needs), declared_fixture),
        normalize(&stdout_of(&without_needs), undeclared_fixture),
        "a met declaration cannot change stdout"
    );
    assert_eq!(
        normalize(&stderr_of(&with_needs), declared_fixture),
        normalize(&stderr_of(&without_needs), undeclared_fixture),
        "a met declaration cannot change stderr"
    );

    assert_eq!(tags(declared_fixture), tags(undeclared_fixture), "the same tag");
    assert_eq!(
        commit_count(declared_fixture),
        commit_count(undeclared_fixture),
        "the same number of commits"
    );
    assert_eq!(
        declared_fixture.read("package.json"),
        undeclared_fixture.read("package.json")
    );
    assert_eq!(
        declared_fixture.read("CHANGELOG.md"),
        undeclared_fixture.read("CHANGELOG.md")
    );
    assert_eq!(
        head_commit_message(declared_fixture),
        head_commit_message(undeclared_fixture)
    );
    assert_eq!(porcelain(declared_fixture), porcelain(undeclared_fixture));
}

/// S6: the decision this guard answers with keeps the serialized shape every other `Policy` has —
/// the policy name, the outcome, and the three clauses a refusal carries.
///
/// `tests/policy_verdict.rs` enumerates the variants that existed when the skeleton landed, so the
/// sixth one is pinned here beside the guard that raises it, from outside the crate: `needs` is the
/// spelling, and a satisfied verdict stays two keys.
#[test]
fn the_needs_policy_keeps_the_serialized_shape_of_a_verdict() {
    use cutver_core::policy::{Policy, PolicyVerdict};

    assert_eq!(
        serde_json::to_value(PolicyVerdict::satisfied(Policy::Needs)).expect("a verdict is serializable"),
        serde_json::json!({ "policy": "needs", "outcome": "satisfied" }),
        "a satisfied verdict is the policy and the outcome, and nothing else"
    );
    let refused = PolicyVerdict::refused(Policy::Needs, "why")
        .with_site("where")
        .with_fix("fix");
    assert_eq!(
        serde_json::to_value(&refused).expect("a verdict is serializable"),
        serde_json::json!({
            "policy": "needs",
            "outcome": "refused",
            "reason": "why",
            "site": "where",
            "fix": "fix"
        })
    );
    assert_eq!(refused.abort_message(), "why\n  Where: where\n  Fix: fix");
    assert_eq!(refused.blocker(), "why; fix");
    let read: PolicyVerdict =
        serde_json::from_str(&serde_json::to_string(&refused).expect("serialized")).expect("deserialized");
    assert_eq!(read, refused, "a verdict round trips");
}

/// S4, S6: a plan is read-only, so it reports the refusal a real run would abort on as a blocker and
/// still exits `0` — the same decision, printed where a CI job preflights a release.
#[test]
fn plan_reports_an_unmet_need_as_a_blocker_and_still_exits_zero() {
    let guard = fixture(
        "guard-plan-blocker",
        &format!("[needs.bump]\nenv = [\"{UNSET_NEED}\"]\n"),
    );
    let fixture = guard.fixture();

    let output = run(&fixture.dir, &["release", "plan", "--json", "patch"], &[]);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr_of(&output));
    let document: serde_json::Value = serde_json::from_str(stdout_of(&output).trim())
        .unwrap_or_else(|err| panic!("stdout must be one JSON object: {err}: {}", stdout_of(&output)));
    let blockers = document["blockers"]
        .as_array()
        .unwrap_or_else(|| panic!("a plan carries blockers: {document}"));
    let blocker = blockers
        .iter()
        .map(|blocker| blocker.as_str().unwrap_or_default())
        .find(|blocker| blocker.contains(UNSET_NEED))
        .unwrap_or_else(|| panic!("the unmet need is a blocker: {blockers:?}"));
    assert!(!blocker.contains('\n'), "a blocker is one line: {blocker:?}");
    for expected in [
        "[needs.bump]",
        UNSET_NEED,
        "; put '",
        "Nothing was committed, tagged, pushed or published",
    ] {
        assert!(blocker.contains(expected), "the blocker names `{expected}`: {blocker}");
    }
}
