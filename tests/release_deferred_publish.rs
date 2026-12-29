//! Two-phase release: `bump --defer-publish` prepares, `cutver publish` closes (issue #259).
//!
//! A release runs in two invocations so the irreversible steps can wait for verification: the
//! deferred bump commits, pushes the branch and stops; `cutver publish` then creates the tag, pushes
//! it, moves the floating major tag and runs `[publish].commands` — but only when the tag matches
//! what the manifests at HEAD declare.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::*;
use cutver::bump::{PublishRequest, run as bump_run, run_deferred_publish, run_publish};
use cutver::config;
use cutver::semver_bump::{Bump, Channel};

const TOML: &str = r#"[version]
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

[git]
tag_prefix = "v"
floating_major_tag = true
require_clean_tree = true
require_branch = "main"

[publish]
push = true
commands = ["echo published {version} > published.txt"]
"#;

fn rev(repo: &Path, reff: &str) -> String {
    let out = run_git(repo, &["rev-parse", reff]);
    assert!(
        out.status.success(),
        "git rev-parse {reff} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn remote_refs(remote: &Path) -> String {
    let out = run_git(remote, &["for-each-ref", "--format=%(refname)"]);
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// A repository at 1.2.3 on `main`, published to a bare remote, with the floating major tag `v1`
/// already pointing at the released commit — the state `cutver publish` closes from.
fn prepared_repo(name: &str) -> (FixtureGuard, Fixture, config::Config) {
    prepared_repo_with(name, TOML)
}

/// The same prepared state with its own `cutver.toml`, so a test can configure the
/// `[publish].commands` line it needs instead of sharing the fixture's one command.
fn prepared_repo_with(name: &str, toml: &str) -> (FixtureGuard, Fixture, config::Config) {
    assert!(
        git_available(),
        "git CLI is required for e2e tests but was not found in PATH"
    );
    let remote = Fixture::new(&format!("{name}-remote"));
    run_git_ok(&remote.dir, &["init", "--bare", "-q"]);

    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write("cutver.toml", toml);
    init_git_repo(fixture);
    run_git_ok(&fixture.dir, &["checkout", "-B", "main"]);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["remote", "add", "origin", remote.dir.to_str().unwrap()]);
    run_git_ok(&fixture.dir, &["push", "origin", "refs/heads/main"]);
    run_git_ok(&fixture.dir, &["tag", "-a", "v1", "-m", "v1"]);

    let cfg = common::load_config(guard.fixture());
    (guard, remote, cfg)
}

fn publish_request(tag: &str, commit: Option<String>) -> PublishRequest {
    PublishRequest {
        tag: tag.to_string(),
        commit,
        notes_file: None,
        require_gate: Vec::new(),
        dry_run: false,
        resume: false,
        release_date: RELEASE_DATE.to_string(),
        package: None,
    }
}

/// The invocation the release workflow runs, from inside the worktree: `--notes-file` is spelled the
/// way the job spells it, relative to the repository it runs in (#302).
fn publish_from_worktree(fixture: &Fixture, notes: &str, commit: &str) -> std::process::Output {
    cutver_command(&fixture.dir)
        .args([
            "release",
            "publish",
            "--tag",
            "v1.3.0",
            "--commit",
            commit,
            "--notes-file",
            notes,
        ])
        .output()
        .expect("failed to execute cutver publish")
}

/// The streamed invocation (#306): `--notes-file -` hands the notes over stdin, so nothing transient
/// has to exist in the worktree the clean-tree guard is checking.
fn publish_from_stdin(fixture: &Fixture, notes: &str, commit: &str) -> std::process::Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = cutver_command(&fixture.dir)
        .args([
            "release",
            "publish",
            "--tag",
            "v1.3.0",
            "--commit",
            commit,
            "--notes-file",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to execute cutver publish");
    child
        .stdin
        .as_mut()
        .expect("stdin must be piped to the child")
        .write_all(notes.as_bytes())
        .expect("failed to write the notes to the child");
    child.wait_with_output().expect("failed to wait for cutver publish")
}

/// What `git status --porcelain` reports, newline-normalised and without the trailing newline.
fn porcelain(fixture: &Fixture) -> String {
    let out = run_git(&fixture.dir, &["status", "--porcelain"]);
    String::from_utf8_lossy(&out.stdout)
        .replace("\r\n", "\n")
        .trim_end()
        .to_string()
}

/// The baseline order, restored for issue #259's review (finding R4-001): the release tag is created
/// before the branch is pushed, so a tag that cannot be created never leaves the release commit on
/// the remote without one.
#[test]
fn an_inline_run_creates_the_tag_before_it_pushes_the_branch() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-inline-order");
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");
    // A ref under the release tag's own path: `git tag -a v1.3.0` cannot lock a ref whose child
    // already exists, and `check_tag_collisions` does not see it because `v1.3.0` itself does not
    // exist. That makes tag creation fail after the release commit, which is the case the order
    // has to survive.
    run_git_ok(&fixture.dir, &["tag", "v1.3.0/blocker"]);

    let err =
        bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).expect_err("the release tag cannot be created");

    let head = rev(&fixture.dir, "HEAD");
    match &err {
        cutver::bump::Error::Tag { tag, commit, .. } => {
            assert_eq!(tag, "v1.3.0");
            assert_eq!(commit, &head, "the failure must name the release commit");
        }
        other => panic!("expected a tag failure, got: {other:?}"),
    }
    assert_ne!(head, before, "the release commit must have been created");
    assert!(
        err.to_string().contains("nothing was pushed"),
        "an inline tag failure keeps its original wording, which only holds while the tag comes \
         before every push: {err}"
    );
    assert_eq!(
        rev(&remote.dir, "refs/heads/main"),
        before,
        "the branch must not be pushed when the tag could not be created"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "no tag may be created");
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

#[test]
fn a_deferred_run_publishes_the_branch_and_leaves_the_tag_to_publish() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-prepare");
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");

    let summary = run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE)
        .expect("the prepare phase succeeds");

    let head = rev(&fixture.dir, "HEAD");
    assert_ne!(head, before, "the prepare phase must create the release commit");
    assert_eq!(
        rev(&remote.dir, "refs/heads/main"),
        head,
        "the prepare phase must publish the release commit so the build can smoke it"
    );
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "the tag must wait for the closing phase: {}",
        remote_refs(&remote.dir)
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "no release tag is created yet");
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "publish commands must wait for the closing phase"
    );
    assert!(summary.deferred, "the summary must report the deferral");
    assert!(
        summary.publish_commands.is_empty(),
        "a deferred run runs no publish command: {:?}",
        summary.publish_commands
    );
    assert_eq!(summary.tag, "v1.3.0");
    assert_eq!(summary.commit, head, "the summary must name the release commit");
}

#[test]
fn publish_creates_the_tag_pushes_it_and_runs_the_publish_commands() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-close");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let summary =
        run_publish(&cfg, &publish_request("v1.3.0", Some(head.clone()))).expect("the closing phase succeeds");

    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        head,
        "the closing phase must tag the release commit"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0^{commit}"),
        head,
        "the release tag must reach the remote"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1^{commit}"),
        head,
        "the floating major tag must move onto the release commit"
    );
    assert_eq!(
        fixture.read("published.txt").trim(),
        "published 1.3.0",
        "the publish commands must run with the release context"
    );
    assert_eq!(summary.commit, head);
    assert_eq!(summary.tag, "v1.3.0");
    assert_eq!(summary.floating_tag.as_deref(), Some("v1"));
    assert_eq!(summary.publish_commands, vec!["echo published 1.3.0 > published.txt"]);

    let command = summary
        .publish_push_command
        .as_deref()
        .expect("the summary must name the pushes it ran");
    assert_eq!(
        command,
        "git push origin refs/tags/v1.3.0 && git push origin +refs/tags/v1:refs/tags/v1"
    );
    let tag_push = command.find("refs/tags/v1.3.0").expect("the release tag push is named");
    let floating_push = command
        .find("+refs/tags/v1:refs/tags/v1")
        .expect("the forced floating refspec is named");
    assert!(
        tag_push < floating_push,
        "the release tag push must come before the floating refspec: {command}"
    );
}

/// `{{ previous_version }}` must render the same value in both entry points: the inline phase derives
/// it from the manifests it bumped, the closing phase from the previous release tag. Rendering the
/// new version there broke the one-authority invariant the two-phase split is built on (#259). The
/// token is the Jinja field `[publish].commands` interpolate against, not the legacy `{version}`
/// form, which `normalize_legacy_tokens` only accepts for `version` and `tag`.
#[test]
fn publish_renders_the_previous_version_from_the_previous_tag() {
    let toml = TOML.replace(
        r#"commands = ["echo published {version} > published.txt"]"#,
        r#"commands = ["echo {{ previous_version }} > previous.txt"]"#,
    );
    let (guard, _remote, cfg) = prepared_repo_with("deferred-publish-previous-version", &toml);
    let fixture = guard.fixture();
    // The shared fixture cuts no release tag, so this test cuts the previous release itself: `v1.2.3`
    // is the name of the released 1.2.3 state, and the closing phase has to read it back.
    run_git_ok(&fixture.dir, &["tag", "-a", "v1.2.3", "-m", "v1.2.3"]);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    run_publish(&cfg, &publish_request("v1.3.0", Some(head))).expect("the closing phase succeeds");

    let rendered = fixture.read("previous.txt");
    assert_eq!(
        rendered.trim(),
        "1.2.3",
        "the closing phase must render the version the previous tag names, not the one it publishes"
    );
    assert!(
        !rendered.contains("1.3.0"),
        "the closing phase must not report the new version as the previous one: {rendered}"
    );
}

#[test]
fn publish_renders_the_date_the_invocation_supplies() {
    // The closing phase dates `[publish].commands` with the day it runs, and that day is the value
    // the caller supplies (#288 S2). Reading the clock inside the engine instead made the same
    // invocation render a date no test could state: this one states it.
    let toml = TOML.replace(
        r#"commands = ["echo published {version} > published.txt"]"#,
        r#"commands = ["echo {{ date }} > date.txt"]"#,
    );
    let (guard, _remote, cfg) = prepared_repo_with("deferred-publish-date", &toml);
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    run_publish(&cfg, &publish_request("v1.3.0", Some(head))).expect("the closing phase succeeds");

    assert_eq!(
        fixture.read("date.txt").trim(),
        RELEASE_DATE,
        "the closing phase must interpolate the date the invocation supplied"
    );
}

#[test]
fn publish_refuses_a_dirty_working_tree() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-dirty-tree");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    // An uncommitted manifest edit: the declared version is read from the working tree, so the tree
    // must be the one the tag names before anything is tagged, pushed or published.
    fixture.write("package.json", &fixture.read("package.json").replace("1.3.0", "1.9.9"));

    let err = run_publish(&cfg, &publish_request("v1.3.0", Some(head)))
        .expect_err("a working tree that is not the tagged one must be refused");

    match &err {
        cutver::bump::Error::Git(cutver::git::Error::Guard { detail }) => {
            assert!(
                detail.contains("package.json"),
                "the guard must name the uncommitted file: {detail}"
            );
        }
        other => panic!("expected the clean-tree guard, got: {other:?}"),
    }
    assert!(!tag_exists(fixture, "v1.3.0"), "no tag may be created");
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "nothing may be pushed: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

/// The release workflow renders the notes inside the checkout and hands that file to
/// `cutver publish` (#302). Refusing it aborted release run 43564101364 before anything was written:
/// the command rejected its own declared input.
#[test]
fn publish_accepts_the_notes_file_the_workflow_hands_it() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-notes-file");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    // Exactly the state the release workflow leaves: the rendered notes are a new file in the
    // checkout that nothing has committed.
    fixture.write("RELEASE_NOTES.md", "# v1.3.0\n\n- accepted\n");
    assert_eq!(
        porcelain(fixture),
        "?? RELEASE_NOTES.md",
        "the notes file must be the untracked input this test is about"
    );

    let out = publish_from_worktree(fixture, "RELEASE_NOTES.md", &head);

    assert!(
        out.status.success(),
        "the declared notes file is this run's own input, so the guard must accept it; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        head,
        "the closing phase must tag the release commit"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0^{commit}"),
        head,
        "the release tag must reach the remote"
    );
    assert_eq!(
        fixture.read("published.txt").trim(),
        "published 1.3.0",
        "the publish commands must run"
    );
    assert_eq!(
        fixture.read("RELEASE_NOTES.md"),
        "# v1.3.0\n\n- accepted\n",
        "the guard must not touch the input it accepted"
    );
}

/// The same file spelled several ways: the exemption is decided on the resolved path, not on the
/// string the caller typed, so `./RELEASE_NOTES.md` and an absolute path are exempt as well (#302).
#[test]
fn publish_accepts_a_dot_prefixed_and_an_absolute_spelling_of_the_notes_file() {
    for case in ["dot-prefixed", "absolute"] {
        let (guard, _remote, cfg) = prepared_repo(&format!("deferred-publish-notes-spelling-{case}"));
        let fixture = guard.fixture();
        run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE)
            .expect("the prepare phase succeeds");
        let head = rev(&fixture.dir, "HEAD");
        fixture.write("RELEASE_NOTES.md", "# v1.3.0\n");
        let notes = if case == "absolute" {
            fixture.dir.join("RELEASE_NOTES.md").to_string_lossy().to_string()
        } else {
            "./RELEASE_NOTES.md".to_string()
        };

        let out = publish_from_worktree(fixture, &notes, &head);

        assert!(
            out.status.success(),
            "`{notes}` names the declared notes file, so it must be exempt; stderr:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            rev(&fixture.dir, "v1.3.0^{commit}"),
            head,
            "`{notes}` must close the release, not just pass the guard"
        );
    }
}

/// A path is a file, not a string. The notes are reached through a tracked symlinked directory, so
/// git reports `release/RELEASE_NOTES.md` while the caller typed `notes/RELEASE_NOTES.md`, and only
/// a canonical comparison accepts the same file under both spellings (#302).
#[cfg(unix)]
#[test]
fn publish_accepts_a_notes_file_reached_through_a_symlinked_directory() {
    let (guard, _remote, cfg) = prepared_repo("deferred-publish-notes-symlink");
    let fixture = guard.fixture();
    fixture.write("release/.gitkeep", "");
    std::os::unix::fs::symlink("release", fixture.dir.join("notes")).expect("symlink the release directory");
    run_git_ok(&fixture.dir, &["add", "release/.gitkeep", "notes"]);
    run_git_ok(
        &fixture.dir,
        &[
            "commit",
            "-q",
            "-m",
            "chore: keep the rendered notes in a linked directory",
        ],
    );
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    fixture.write("release/RELEASE_NOTES.md", "# v1.3.0\n");
    assert_eq!(
        porcelain(fixture),
        "?? release/RELEASE_NOTES.md",
        "git must report the real path, not the symlinked spelling"
    );

    let out = publish_from_worktree(fixture, "notes/RELEASE_NOTES.md", &head);

    assert!(
        out.status.success(),
        "the symlinked spelling names the declared notes file; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        head,
        "the closing phase must tag the release commit"
    );
}

/// Everything else stays strict: the exemption is the declared notes file alone, and the failure
/// names the untracked entry nobody declared.
#[test]
fn publish_still_refuses_a_second_untracked_file_when_a_notes_file_is_declared() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-notes-file-plus-one");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    fixture.write("RELEASE_NOTES.md", "# v1.3.0\n");
    fixture.write("leftover.txt", "scratch\n");

    let out = publish_from_worktree(fixture, "RELEASE_NOTES.md", &head);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "an undeclared untracked file must still abort; stdout:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        stderr.contains("leftover.txt"),
        "the guard must name the file that was never declared:\n{stderr}"
    );
    assert!(
        !stderr.contains("?? RELEASE_NOTES.md"),
        "the declared notes file is not an error and must not be listed:\n{stderr}"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "no tag may be created");
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "nothing may be pushed: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

/// Only an untracked entry can be exempted. Naming a tracked file as the notes input excuses no
/// change to it: the tree must still be the one the tag names.
#[test]
fn publish_still_refuses_a_modified_tracked_file_named_as_its_notes_input() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-notes-file-tracked");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    fixture.write(
        "CHANGELOG.md",
        &format!("{}\n## Unreleased\n\n- edited by hand\n", fixture.read("CHANGELOG.md")),
    );
    assert_eq!(
        porcelain(fixture),
        " M CHANGELOG.md",
        "the notes input must be the modified tracked file this test is about"
    );

    let out = publish_from_worktree(fixture, "CHANGELOG.md", &head);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "a modified tracked file must still abort; stdout:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        stderr.contains("git guard failed") && stderr.contains("CHANGELOG.md"),
        "the guard must name the modified tracked file:\n{stderr}"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "no tag may be created");
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "nothing may be pushed: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

#[test]
fn publish_refuses_a_commit_that_is_not_head() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-stale-commit");
    let fixture = guard.fixture();
    let verified = rev(&fixture.dir, "HEAD");
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    assert_ne!(head, verified, "the prepare phase must move HEAD");

    let err = run_publish(&cfg, &publish_request("v1.3.0", Some(verified.clone())))
        .expect_err("a commit the caller verified earlier is not HEAD any more");

    match &err {
        cutver::bump::Error::PublishCommitMismatch { expected, actual } => {
            assert_eq!(expected, &verified, "the failure must name the requested commit");
            assert_eq!(actual, &head, "the failure must name the actual HEAD");
        }
        other => panic!("expected a commit mismatch, got: {other:?}"),
    }
    let text = err.to_string();
    assert!(
        text.contains("Where:") && text.contains("Fix:") && text.contains("Nothing was written"),
        "the mismatch must be actionable: {text}"
    );
    assert!(
        text.contains("a plain `cutver release publish` with no `--commit` publishes the current HEAD")
            && text.contains("`--resume` requires `--commit`"),
        "the fix must be true on both paths, so it says what dropping `--commit` would publish and \
         what a resume needs: {text}"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "no tag may be created");
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "nothing may be pushed: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

#[test]
fn publish_refuses_a_tag_that_already_exists_locally() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-local-tag");
    let fixture = guard.fixture();
    let verified = rev(&fixture.dir, "HEAD");
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    // A release tag cut by hand on an earlier commit: the retry must not move it, and must not
    // report a remote collision it never checked.
    run_git_ok(&fixture.dir, &["tag", "-a", "v1.3.0", "-m", "already cut", &verified]);

    let err = run_publish(&cfg, &publish_request("v1.3.0", None)).expect_err("the tag exists locally");

    match &err {
        cutver::bump::Error::TagExists { tag, commit } => {
            assert_eq!(tag, "v1.3.0");
            assert_eq!(commit, &verified, "the failure must name the commit the tag points at");
        }
        other => panic!("expected an existing tag, got: {other:?}"),
    }
    // S7: the refusal itself is unchanged — a plain `cutver release publish` never tags over a name
    // that already exists, and it says which name and which commit it found.
    let text = err.to_string();
    assert!(
        text.contains("already exists") && text.contains("v1.3.0") && text.contains(&verified),
        "the collision must name the tag and the commit it points at: {text}"
    );
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "an existing local tag must fail before any push: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

#[test]
fn publish_refuses_a_tag_that_only_exists_remotely() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-remote-tag");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    // The tag a previous, half-finished run pushed before it failed: it is not in this clone, so
    // only the remote check can see it, and a local-only check would tag over it. A plain ref
    // rather than `git tag -a`: the bare remote has no identity, and this test must not depend on
    // whatever `tag.gpgsign` the ambient git config asks for.
    run_git_ok(&remote.dir, &["update-ref", "refs/tags/v1.3.0", &head]);

    let err = run_publish(&cfg, &publish_request("v1.3.0", None)).expect_err("the tag exists remotely");

    match &err {
        cutver::bump::Error::RemoteTagExists {
            tag,
            remote: name,
            commit,
        } => {
            assert_eq!(tag, "v1.3.0");
            assert_eq!(name, "origin");
            assert_eq!(commit, &head, "the failure must name the remote commit");
        }
        other => panic!("expected an existing remote tag, got: {other:?}"),
    }
    // S7: the same collision, seen on the remote, keeps its own wording: it names the tag, the
    // remote and the commit, and it never claims a local tag it did not find.
    let text = err.to_string();
    assert!(
        text.contains("already exists remotely") && text.contains("origin") && text.contains(&head),
        "the remote collision must name the remote and the commit: {text}"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "no local tag may be created");
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

#[test]
fn a_publish_dry_run_writes_nothing() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-dry-run");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    let floating_before = rev(&fixture.dir, "v1^{commit}");

    let request = PublishRequest {
        dry_run: true,
        ..publish_request("v1.3.0", Some(head.clone()))
    };
    let summary = run_publish(&cfg, &request).expect("a valid plan passes the dry run");

    assert!(summary.dry_run, "the summary must report a dry run");
    assert_eq!(
        summary.publish_commands,
        vec!["echo published 1.3.0 > published.txt"],
        "the plan must name the commands it would run"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "a dry run must not create the tag");
    assert_eq!(
        rev(&fixture.dir, "v1^{commit}"),
        floating_before,
        "a dry run must not move the floating major tag"
    );
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "a dry run must push nothing: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "a dry run must not run the publish commands"
    );
}

#[test]
fn publish_refuses_a_tag_the_manifests_do_not_declare() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-mismatch");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let err = run_publish(&cfg, &publish_request("v9.9.9", Some(head))).expect_err("the tag is not declared");

    match &err {
        cutver::bump::Error::PublishTagMismatch { tag, declared } => {
            assert_eq!(tag, "v9.9.9");
            assert_eq!(declared, "v1.3.0", "the failure must name the declared tag");
        }
        other => panic!("expected a tag mismatch, got: {other:?}"),
    }
    let text = err.to_string();
    assert!(
        text.contains("Where:") && text.contains("Fix:") && text.contains("Nothing was written"),
        "the mismatch must be actionable: {text}"
    );
    assert!(!tag_exists(fixture, "v9.9.9"), "no tag may be created");
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "nothing may be pushed: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

/// #306: the notes travel as a stream, so the invocation that carries them declares no worktree
/// input at all — and leaves none behind.
#[test]
fn publish_takes_its_notes_from_a_stream_and_leaves_no_file_behind() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-notes-stream");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    assert_eq!(
        porcelain(fixture),
        "",
        "nothing may be untracked before the streamed run"
    );

    let out = publish_from_stdin(fixture, "# v1.3.0\n\n- streamed\n", &head);

    assert!(
        out.status.success(),
        "a non-empty stream is this run's notes input; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        head,
        "the closing phase must tag the release commit"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0^{commit}"),
        head,
        "the release tag must reach the remote"
    );
    assert_eq!(
        fixture.read("published.txt").trim(),
        "published 1.3.0",
        "the publish commands must run"
    );
    assert_eq!(
        porcelain(fixture),
        "?? .cutver/\n?? published.txt",
        "a streamed run must not create a notes file in the tree: what it adds is the attestation it\
         wrote (a declared input, #326 S2) and the file its own publish command produced"
    );
    assert!(
        !porcelain(fixture).contains("RELEASE_NOTES"),
        "no notes file may be left behind: {}",
        porcelain(fixture)
    );
}

/// An empty stream must fail closed before the tag, the pushes and the publish commands: the
/// alternative is a published release with no notes.
#[test]
fn publish_refuses_an_empty_notes_stream_before_it_writes_anything() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-notes-stream-empty");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let out = publish_from_stdin(fixture, "", &head);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "an empty stream must not publish; stdout:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        stderr.contains("release notes on stdin were empty"),
        "the refusal must name the empty stream; stderr:\n{stderr}"
    );
    let tags = run_git(&fixture.dir, &["tag", "-l", "v1.3.0"]);
    assert!(
        String::from_utf8_lossy(&tags.stdout).trim().is_empty(),
        "no release tag may be created"
    );
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/v1.3.0"),
        "the release tag must not reach the remote"
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

/// Whitespace is not notes: a stream of blanks is empty for this rule.
#[test]
fn publish_refuses_a_whitespace_only_notes_stream() {
    let (guard, _remote, cfg) = prepared_repo("deferred-publish-notes-stream-blank");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let out = publish_from_stdin(fixture, "   \n\n", &head);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a blank stream must not publish");
    assert!(
        stderr.contains("release notes on stdin were empty"),
        "a blank stream is an empty stream; stderr:\n{stderr}"
    );
}

/// The streamed path exempts nothing: another untracked file still aborts, exactly as it does when
/// the notes come from a declared file.
#[test]
fn publish_still_refuses_a_stray_untracked_file_when_the_notes_come_from_stdin() {
    let (guard, _remote, cfg) = prepared_repo("deferred-publish-notes-stream-stray");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    fixture.write("stray.txt", "not this run's input\n");

    let out = publish_from_stdin(fixture, "# v1.3.0\n", &head);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a stray untracked file must still abort");
    assert!(
        stderr.contains("uncommitted changes") && stderr.contains("stray.txt"),
        "the refusal must name the change it found; stderr:\n{stderr}"
    );
}

// ------------------------------------------------------------------------------------------------
// `[hooks]` are bounded (audit F-16)
//
// `pre_bump` and `post_bump` used to be spawned with `.status()`, so a hook that never exits held
// the release open forever and left its process tree alive. They now run through the same bounded
// spawn as `[preflight]` steps and `[publish].commands`, with the limit taken from
// `[hooks] default_timeout`.
// ------------------------------------------------------------------------------------------------

/// A hook command that outlives every timeout configured below, spelled with a program both
/// supported hosts already ship: no test here may depend on a binary the CI image happens to lack.
fn blocking_hook() -> &'static str {
    if cfg!(windows) {
        "ping -n 11 127.0.0.1"
    } else {
        "sleep 10"
    }
}

/// The same, with a descendant of the shell writing a marker a few seconds in: if only the direct
/// child were killed, the marker appears and this file fails.
///
/// The descendant lives in a script file rather than in the command string. On Windows
/// `Command::arg` escapes an embedded `"` as `\"`, which `cmd` does not understand, so
/// `start /b cmd /c "…"` never started anything and the tree-kill test passed with nothing to kill;
/// a batch file hands the quoting to `cmd`'s own parser.
fn blocking_hook_with_descendant() -> &'static str {
    if cfg!(windows) {
        "descendant-hook.cmd"
    } else {
        "sh descendant-hook.sh"
    }
}

/// Writes and commits the script `blocking_hook_with_descendant()` runs. The fixture requires a
/// clean tree, and the script belongs to the fixture, not to the release.
fn install_descendant_hook(fixture: &Fixture) {
    if cfg!(windows) {
        fixture.write(
            "descendant-hook.cmd",
            "@echo off\r\nstart /b \"\" cmd /c \"ping -n 5 127.0.0.1 >nul & echo late > marker.txt\"\r\nping -n 11 127.0.0.1\r\n",
        );
    } else {
        fixture.write("descendant-hook.sh", "(sleep 4; echo late > marker.txt) & sleep 10\n");
    }
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(
        &fixture.dir,
        &["commit", "-q", "-m", "chore: add the descendant hook script"],
    );
}

/// A hook that writes a file of its own and then outlives the timeout. What the failure owns is
/// cutver's own writes; the hook's own file is not cutver's to delete.
fn hook_that_writes_and_blocks() -> &'static str {
    if cfg!(windows) {
        "echo partial> stray.txt & ping -n 11 127.0.0.1"
    } else {
        "echo partial > stray.txt; sleep 10"
    }
}

/// The deferred-publish fixture with a `[hooks]` table appended, so a test configures only the hook
/// it is about.
fn hook_toml(hooks: &str) -> String {
    format!("{TOML}\n\n[hooks]\n{hooks}\n")
}

/// S2: the descendant helper must really spawn a descendant; without this,
/// `a_hook_timeout_kills_the_whole_process_tree` passes on Windows with nothing to kill.
#[test]
fn the_descendant_helper_really_spawns_a_descendant() {
    let (guard, _remote, cfg) = prepared_repo_with(
        "hook-descendant-runs",
        &hook_toml(&format!("pre_bump = '{}'", blocking_hook_with_descendant())),
    );
    let fixture = guard.fixture();
    install_descendant_hook(fixture);

    bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).expect("a hook with no timeout finishes on its own");

    let marker = std::fs::read_to_string(fixture.dir.join("marker.txt")).ok();
    assert!(
        marker.is_some(),
        "the descendant helper must spawn a process that writes marker.txt; got: {marker:?}"
    );
}

/// S4: without `[hooks] default_timeout` a hook is never killed (unbounded default).
#[test]
fn a_hook_is_unbounded_without_the_timeout_key() {
    let slow = if cfg!(windows) {
        "ping -n 3 127.0.0.1"
    } else {
        "sleep 2"
    };
    let (guard, _remote, cfg) =
        prepared_repo_with("hook-unbounded-default", &hook_toml(&format!("pre_bump = '{slow}'")));
    let fixture = guard.fixture();
    let start = Instant::now();

    bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).expect("no [hooks] default_timeout means no bound");

    assert!(
        start.elapsed() >= Duration::from_secs(2),
        "the hook must be allowed to finish: {:?}",
        start.elapsed()
    );
    assert!(fixture.read("package.json").contains("\"version\": \"1.3.0\""));
}

/// S1/S4: a `pre_bump` that outlives `[hooks] default_timeout` is killed and the release fails with
/// an error naming the hook, its command and the limit — in seconds, the unit the sibling tables use.
#[test]
fn a_pre_bump_hook_that_outlives_its_timeout_is_killed_and_named() {
    let (guard, _remote, cfg) = prepared_repo_with(
        "hook-timeout-pre-bump",
        &hook_toml(&format!("pre_bump = '{}'\ndefault_timeout = 1", blocking_hook())),
    );
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");
    let start = Instant::now();

    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE)
        .expect_err("a pre_bump hook that outlives its timeout must fail the release");

    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(9),
        "the release must stop at the timeout instead of waiting for the hook: {elapsed:?}"
    );
    assert!(
        elapsed >= Duration::from_secs(1),
        "the hook must be given its full second: {elapsed:?}"
    );
    match &err {
        cutver::bump::Error::PreBumpHookTimeout {
            command,
            timeout,
            elapsed_ms,
        } => {
            assert_eq!(
                command.as_str(),
                blocking_hook(),
                "the failure must name the command it killed"
            );
            assert_eq!(*timeout, 1, "the limit is `[hooks] default_timeout`, in seconds");
            assert!(
                *elapsed_ms >= 1000,
                "the failure must report how long the hook really ran"
            );
        }
        other => panic!("expected a pre_bump timeout, got: {other:?}"),
    }
    let text = err.to_string();
    assert!(
        text.contains("pre_bump hook"),
        "the failure must name the hook it killed: {text}"
    );
    assert!(text.contains("(limit 1s)"), "the failure must name the limit: {text}");
    assert!(
        text.contains("Where:") && text.contains("Fix:"),
        "the timeout must say where it happened and what to do: {text}"
    );
    assert_eq!(rev(&fixture.dir, "HEAD"), before, "no commit may be created");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.2.3\""),
        "pre_bump precedes every write"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "no tag may be created");
    assert_eq!(porcelain(fixture), "", "the killed run must leave no change behind");
}

/// S2: the kill reaches the whole process tree, not just the shell that was spawned.
#[test]
fn a_hook_timeout_kills_the_whole_process_tree() {
    let (guard, _remote, cfg) = prepared_repo_with(
        "hook-timeout-process-tree",
        &hook_toml(&format!(
            "pre_bump = '{}'\ndefault_timeout = 1",
            blocking_hook_with_descendant()
        )),
    );
    let fixture = guard.fixture();
    install_descendant_hook(fixture);

    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE)
        .expect_err("the hook outlives its timeout, so the release must fail");

    assert!(err.to_string().contains("timed out"), "expected a timeout, got: {err}");
    // The descendant was mid-wait when the timeout fired. Waiting past its own deadline is the
    // point: a killed tree writes nothing, while a surviving descendant writes the marker.
    std::thread::sleep(Duration::from_secs(7));
    assert!(
        !fixture.dir.join("marker.txt").exists(),
        "a descendant of the killed hook must not survive the timeout: {:?}",
        std::fs::read_to_string(fixture.dir.join("marker.txt")).ok()
    );
}

/// S1/S5: a `post_bump` timeout names what already happened. `post_bump` runs after the manifests
/// and the changelog were written and before the release commit, so the error has to state that no
/// commit exists and that the rollback restores the files — a release must never look successful
/// when the last step was killed.
#[test]
fn a_post_bump_hook_that_outlives_its_timeout_reports_what_already_happened() {
    let (guard, _remote, cfg) = prepared_repo_with(
        "hook-timeout-post-bump",
        &hook_toml(&format!(
            "post_bump = '{}'\ndefault_timeout = 1",
            hook_that_writes_and_blocks()
        )),
    );
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");

    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE)
        .expect_err("a post_bump hook that outlives its timeout must fail the release");

    match &err {
        cutver::bump::Error::PostBumpHookTimeout { command, timeout, .. } => {
            assert_eq!(
                command.as_str(),
                hook_that_writes_and_blocks(),
                "the failure must name the command it killed"
            );
            assert_eq!(*timeout, 1, "the limit is `[hooks] default_timeout`, in seconds");
        }
        other => panic!("expected a post_bump timeout, got: {other:?}"),
    }
    let text = err.to_string();
    assert!(
        text.contains("post_bump hook"),
        "the failure must name the hook it killed: {text}"
    );
    assert!(text.contains("(limit 1s)"), "the failure must name the limit: {text}");
    assert!(
        text.contains("no release commit was created"),
        "the failure must state that no commit exists: {text}"
    );
    assert!(
        text.contains("Where:") && text.contains("Fix:"),
        "the timeout must say where it happened and what to do: {text}"
    );
    assert_eq!(rev(&fixture.dir, "HEAD"), before, "no commit may be created");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.2.3\"")
            && fixture.read("Cargo.toml").contains("version = \"1.2.3\""),
        "the rollback must restore the files cutver wrote"
    );
    // The hook's own file is not cutver's to remove, and the failure says so: only the files cutver
    // wrote are rolled back.
    assert_eq!(
        fixture.read("stray.txt").trim(),
        "partial",
        "a file the hook created before it hung must be left untouched"
    );
    assert_eq!(porcelain(fixture), "?? stray.txt", "no cutver write may stay applied");
    assert!(!tag_exists(fixture, "v1.3.0"), "no tag may be created");
}

/// S3: a hook that exits non-zero keeps its error and its exit code — only the never-exiting case
/// gains a failure.
#[test]
fn a_pre_bump_hook_that_exits_non_zero_keeps_its_failure() {
    let (guard, _remote, cfg) = prepared_repo_with(
        "hook-exit-non-zero-pre-bump",
        &hook_toml("pre_bump = 'exit 3'\ndefault_timeout = 30"),
    );
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");

    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE)
        .expect_err("a failing pre_bump must abort the release");

    match &err {
        cutver::bump::Error::PreBumpHookFailed { command, status } => {
            assert_eq!(command, "exit 3");
            assert_eq!(status.code(), Some(3), "the hook's own exit code must survive");
        }
        other => panic!("expected a pre_bump failure, got: {other:?}"),
    }
    assert_eq!(rev(&fixture.dir, "HEAD"), before, "no commit may be created");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.2.3\""),
        "pre_bump precedes every write"
    );
}

/// S3: the same for a `post_bump`, whose writes the transaction rolls back.
#[test]
fn a_post_bump_hook_that_exits_non_zero_keeps_its_failure_and_rolls_back() {
    let (guard, _remote, cfg) = prepared_repo_with(
        "hook-exit-non-zero-post-bump",
        &hook_toml("post_bump = 'exit 3'\ndefault_timeout = 30"),
    );
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");

    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE)
        .expect_err("a failing post_bump must abort the release");

    match &err {
        cutver::bump::Error::PostBumpHookFailed { command, status } => {
            assert_eq!(command, "exit 3");
            assert_eq!(status.code(), Some(3), "the hook's own exit code must survive");
        }
        other => panic!("expected a post_bump failure, got: {other:?}"),
    }
    assert_eq!(rev(&fixture.dir, "HEAD"), before, "no commit may be created");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.2.3\"")
            && fixture.read("Cargo.toml").contains("version = \"1.2.3\""),
        "the rollback must restore every file the run wrote"
    );
    assert_eq!(porcelain(fixture), "", "the transaction must leave nothing applied");
}

/// S3/S4: a hook that finishes inside its timeout behaves exactly as it did before the bound
/// existed — both hooks run, their rendered commands are reported, and the release completes.
#[test]
fn a_hook_that_finishes_inside_its_timeout_is_unchanged() {
    let (guard, _remote, cfg) = prepared_repo_with(
        "hook-inside-its-timeout",
        &hook_toml("default_timeout = 30\npre_bump = 'echo pre > pre.txt'\npost_bump = 'echo post > post.txt'"),
    );
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");

    let summary =
        bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).expect("both hooks finish inside their timeout");

    assert_eq!(summary.pre_bump.as_deref(), Some("echo pre > pre.txt"));
    assert_eq!(summary.post_bump.as_deref(), Some("echo post > post.txt"));
    assert_eq!(fixture.read("pre.txt").trim(), "pre", "pre_bump must still run");
    assert_eq!(fixture.read("post.txt").trim(), "post", "post_bump must still run");
    assert_ne!(rev(&fixture.dir, "HEAD"), before, "the release must still be committed");
    assert!(
        fixture.read("package.json").contains("\"version\": \"1.3.0\""),
        "the bump must still be applied"
    );
    assert_eq!(rev(&fixture.dir, "v1.3.0^{commit}"), rev(&fixture.dir, "HEAD"));
}

/// The bounded spawn the hooks now share was `[publish].commands`'s own, so that path has to keep
/// exactly what it had: a command that outlives `[publish] default_timeout` is killed and named.
#[test]
fn a_publish_command_that_outlives_its_timeout_keeps_its_failure() {
    let toml = TOML.replace(
        "commands = [\"echo published {version} > published.txt\"]",
        &format!("commands = ['{}']\ndefault_timeout = 1", blocking_hook()),
    );
    let (guard, _remote, cfg) = prepared_repo_with("publish-command-timeout", &toml);
    let fixture = guard.fixture();
    let before = rev(&fixture.dir, "HEAD");

    let err = bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE)
        .expect_err("a publish command that outlives its timeout must fail the release");

    match &err {
        cutver::bump::Error::PublishAfterCommit { commit, tag, source } => {
            assert_eq!(tag, "v1.3.0");
            assert_eq!(
                commit,
                &rev(&fixture.dir, "HEAD"),
                "the failure must name the release commit"
            );
            match source.as_ref() {
                cutver::bump::Error::PublishCommandTimeout { command, timeout, .. } => {
                    assert_eq!(
                        command.as_str(),
                        blocking_hook(),
                        "the failure must name the command it killed"
                    );
                    assert_eq!(*timeout, 1, "the limit is `[publish] default_timeout`, in seconds");
                }
                other => panic!("expected a publish command timeout, got: {other:?}"),
            }
        }
        other => panic!("expected a publish command timeout after the commit, got: {other:?}"),
    }
    assert!(
        err.to_string().contains("timed out"),
        "the killed command must be reported as a timeout: {err}"
    );
    assert_ne!(
        rev(&fixture.dir, "HEAD"),
        before,
        "publish commands run after the release commit, so it exists by then"
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "the killed command must not have produced its output"
    );
}

// ------------------------------------------------------------------------------------------------
// `cutver publish --resume` (#326 S4, D2, D4, D5)
//
// Nothing persists a run record, so a resume reads the repository for its evidence: the release tag
// here and on the remote, the floating major tag, and one attestation per `[publish] commands` entry
// (`publish-1`, `publish-2`, … by 1-based declaration order, D4). Within that evidence it repeats
// only the steps that are harmless to repeat, and it refuses whatever the evidence contradicts.
// ------------------------------------------------------------------------------------------------

/// `cutver publish` spelled as an argument list, so the flag surface is what these cases exercise.
fn publish_cli(fixture: &Fixture, args: &[&str]) -> std::process::Output {
    cutver_command(&fixture.dir)
        .args(["release", "publish"])
        .args(args)
        .output()
        .expect("failed to execute cutver publish")
}

/// The attestation file the closing phase writes for `gate`, where the gate channel puts it.
fn gate_path(fixture: &Fixture, gate: &str) -> std::path::PathBuf {
    fixture
        .dir
        .join(".cutver")
        .join("attestations")
        .join(format!("{gate}.json"))
}

/// The recorded verdict for `gate`, read the way every consumer of the channel reads it.
fn recorded_gate(fixture: &Fixture, gate: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(gate_path(fixture, gate)).ok()?;
    Some(serde_json::from_str(text.trim()).unwrap_or_else(|err| panic!("gate '{gate}' must be one JSON object: {err}")))
}

/// `cutver attest publish-<n> …`, the one thing that makes a resume willing to repeat a step (D4).
fn attest_step(fixture: &Fixture, gate: &str, commit: &str) {
    let out = cutver_command(&fixture.dir)
        .args(["gate", "attest", gate, "--commit", commit, "--conclusion", "success"])
        .output()
        .expect("failed to execute cutver attest");
    assert!(
        out.status.success(),
        "attesting '{gate}' must succeed; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Nothing a refused resume may leave behind: no tag, no push, no publish command.
fn assert_nothing_was_published(fixture: &Fixture, remote: &Fixture) {
    assert!(!tag_exists(fixture, "v1.3.0"), "no release tag may be created");
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "nothing may be pushed: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

/// The release was prepared and an earlier `cutver publish` wrote nothing (it required a gate nobody
/// attested), so the tag, its push, the floating tag and the commands are all still undone: the
/// resume is what closes them, and it says so instead of claiming a publication. Nothing attests the
/// publish command, so the resume runs it (S4) and attests it afterwards.
#[test]
fn a_resume_completes_the_tag_and_the_pushes_an_earlier_attempt_left_undone() {
    let (guard, remote, cfg) = prepared_repo("resume-completes-the-closing-phase");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    let blocked = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--require-gate", "ci"]);
    assert!(
        !blocked.status.success(),
        "the earlier attempt must refuse on the gate it requires"
    );
    assert_nothing_was_published(fixture, &remote);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "the resume must close the release; stderr:\n{stderr}"
    );
    assert!(
        stdout.contains("Resumed"),
        "a resume must report that it resumed instead of claiming a publication: {stdout}"
    );
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        head,
        "the resume must create the tag the earlier attempt never created"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0^{commit}"),
        head,
        "the resume must push the release tag"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1^{commit}"),
        head,
        "the resume must move the floating major tag"
    );
    assert_eq!(
        fixture.read("published.txt").trim(),
        "published 1.3.0",
        "the attested publish command must run"
    );
}

/// A resume that finds everything already done repeats the harmless steps and exits `0`: re-entry is
/// the point of the flag, so a tag that already points at the release commit is evidence, not a
/// collision. It must not report a publication that did not happen either.
#[test]
fn a_resume_that_finds_everything_already_done_exits_zero_and_says_so() {
    // The command writes nothing into the worktree, so the second invocation of this test starts from
    // the clean tree the guard requires: what it repeats is the closing phase, not the release.
    let toml = TOML.replace(
        r#"commands = ["echo published {version} > published.txt"]"#,
        r#"commands = ["echo published {version}"]"#,
    );
    let (guard, remote, cfg) = prepared_repo_with("resume-nothing-left-to-do", &toml);
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);
    let first = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head]);
    assert!(
        first.status.success(),
        "the first closing phase must publish; stderr:\n{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let refs_before = remote_refs(&remote.dir);
    let tag_before = rev(&fixture.dir, "v1.3.0^{commit}");

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "a resume that finds nothing left to do is not an error; stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("Error:"),
        "the resume must report no failure; stderr:\n{stderr}"
    );
    assert!(
        stdout.contains("Resumed"),
        "the resume must say that it resumed: {stdout}"
    );
    assert!(
        !stdout.contains("Published"),
        "a resume must not claim a publication that did not happen: {stdout}"
    );
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        tag_before,
        "the resume must leave the tag where it already was"
    );
    assert_eq!(
        remote_refs(&remote.dir),
        refs_before,
        "repeating the pushes must leave the remote exactly as it was"
    );
}

/// D5: "HEAD moved" is only observable against something the caller states, so a resume without
/// `--commit` cannot re-identify the release it continues and refuses before reading anything.
///
/// The exit code is part of the assertion: a refusal exits `1`, and a debug build that stops on a
/// `debug_assert` instead exits `101`, so "not success" alone would report a panic as a refusal.
#[test]
fn a_resume_without_a_commit_cannot_re_identify_the_release_it_continues() {
    let (guard, remote, cfg) = prepared_repo("resume-needs-a-commit");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--resume"]);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(1),
        "a resume without --commit must refuse, not abort; stderr:\n{stderr}"
    );
    for expected in [
        "`cutver release publish --resume` requires `--commit`",
        "re-identify",
        "`cutver release publish --tag <tag>` with no `--resume`",
        "Where:",
        "Fix:",
        "Nothing was written",
    ] {
        assert!(
            stderr.contains(expected),
            "the refusal must carry '{expected}':\n{stderr}"
        );
    }
    assert!(
        !stderr.contains("panicked"),
        "a refusal is a refusal, never a debug assertion:\n{stderr}"
    );
    assert_nothing_was_published(fixture, &remote);
}

/// With `--commit` the existing rule stands: it must be HEAD, and a release that moved on is not the
/// one this resume continues.
#[test]
fn a_resume_refuses_when_head_moved_away_from_the_commit_it_continues() {
    let (guard, remote, cfg) = prepared_repo("resume-head-moved");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let verified = rev(&fixture.dir, "HEAD");
    run_git_ok(
        &fixture.dir,
        &[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "chore: land something after the release",
        ],
    );
    let head = rev(&fixture.dir, "HEAD");
    assert_ne!(
        head, verified,
        "the test must have moved HEAD away from the release commit"
    );
    attest_step(fixture, "publish-1", &verified);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &verified, "--resume"]);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "a resume cannot continue a release HEAD left behind"
    );
    assert!(
        stderr.contains("is not HEAD"),
        "the refusal must name the step and its evidence:\n{stderr}"
    );
    assert!(
        stderr.contains(&verified) && stderr.contains(&head),
        "the refusal must name both commits:\n{stderr}"
    );
    assert!(
        stderr.contains("Dropping `--commit` is not an alternative"),
        "the fix must not offer a resume an option it refuses next: a resume requires `--commit`\n{stderr}"
    );
    assert!(
        !stderr.contains("re-run, or drop `--commit`"),
        "the bare drop advice must be gone: `ResumeNeedsCommit` refuses exactly that\n{stderr}"
    );
    assert_nothing_was_published(fixture, &remote);
}

/// A local tag that names another commit is a different release, not a step this run may repeat.
#[test]
fn a_resume_refuses_a_tag_that_points_at_another_commit() {
    let (guard, remote, cfg) = prepared_repo("resume-local-tag-elsewhere");
    let fixture = guard.fixture();
    let earlier = rev(&fixture.dir, "HEAD");
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    run_git_ok(&fixture.dir, &["tag", "-a", "v1.3.0", "-m", "v1.3.0", &earlier]);
    attest_step(fixture, "publish-1", &head);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a tag pointing elsewhere must refuse the resume");
    // #449 S3: the message is assembled from the verdict's `reason`, `site` and `fix`, one clause each.
    assert_eq!(stderr.matches("  Where: ").count(), 1, "one Where clause:\n{stderr}");
    assert_eq!(stderr.matches("  Fix: ").count(), 1, "one Fix clause:\n{stderr}");
    assert!(
        stderr.contains("`cutver release publish --resume` preconditions"),
        "the Where clause names the resume preconditions:\n{stderr}"
    );
    for expected in ["v1.3.0", "points at", &earlier, &head, "--resume"] {
        assert!(
            stderr.contains(expected),
            "the refusal must name '{expected}':\n{stderr}"
        );
    }
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        earlier,
        "a resume must never move the tag it refused"
    );
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "the refusal must come before every push: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

/// The same evidence lives on the remote, and it is checked on its own: a local tag that agrees is
/// no answer for a remote tag that does not.
#[test]
fn a_resume_refuses_a_remote_tag_that_points_at_another_commit() {
    let (guard, remote, cfg) = prepared_repo("resume-remote-tag-elsewhere");
    let fixture = guard.fixture();
    let earlier = rev(&fixture.dir, "HEAD");
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    run_git_ok(&remote.dir, &["update-ref", "refs/tags/v1.3.0", &earlier]);
    attest_step(fixture, "publish-1", &head);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "a remote tag pointing elsewhere must refuse the resume"
    );
    for expected in ["v1.3.0", "origin", &earlier] {
        assert!(
            stderr.contains(expected),
            "the refusal must name '{expected}':\n{stderr}"
        );
    }
    assert!(!tag_exists(fixture, "v1.3.0"), "no local tag may be created");
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "no publish command may run"
    );
}

/// D2/D4, and the contract S4 lands: `[publish] commands` is an arbitrary command, so the gate
/// channel is what says whether it already ran. An entry nothing attests is not skipped silently —
/// the resume names it, runs it, and attests it — and an attested entry is never repeated, which is
/// the property this test protected before the contract changed and still protects now.
#[test]
fn a_resume_runs_an_unattested_publish_command_and_never_repeats_an_attested_one() {
    let toml = TOML.replace(
        "echo published {version} > published.txt",
        "echo published {version} >> publish-runs.txt",
    );
    let (guard, remote, cfg) = prepared_repo_with("resume-runs-an-unattested-command", &toml);
    let fixture = guard.fixture();
    // The marker is a count of runs, so "ran it again" and "repeated it silently" are different
    // observations rather than two readings of the same file.
    fixture.write(".gitignore", "publish-runs.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(
        &fixture.dir,
        &["commit", "-q", "-m", "chore: ignore the publish marker"],
    );
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let planned = publish_cli(
        fixture,
        &["--tag", "v1.3.0", "--commit", &head, "--resume", "--dry-run"],
    );
    let planned_stdout = String::from_utf8_lossy(&planned.stdout);
    assert!(
        planned.status.success(),
        "a resume dry run reports the plan and writes nothing; stderr:\n{}",
        String::from_utf8_lossy(&planned.stderr)
    );
    assert!(
        planned_stdout.contains("echo published 1.3.0 >> publish-runs.txt"),
        "the plan must name the entry it would run: {planned_stdout}"
    );
    assert!(
        !gate_path(fixture, "publish-1").exists(),
        "a dry run must attest nothing"
    );
    assert!(
        !fixture.dir.join("publish-runs.txt").exists(),
        "a dry run must run no publish command"
    );
    assert_nothing_was_published(fixture, &remote);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "the resume must run the unattested entry and finish the release; stderr:\n{stderr}"
    );
    for expected in [
        "entry 1",
        "echo published 1.3.0 >> publish-runs.txt",
        "was not attested",
        head.as_str(),
    ] {
        assert!(
            stdout.contains(expected),
            "the resume must name the step it ran and say it was not attested, with '{expected}':\n{stdout}"
        );
    }
    assert_eq!(
        fixture.read("publish-runs.txt").lines().count(),
        1,
        "the unattested command must run exactly once"
    );
    let recorded = recorded_gate(fixture, "publish-1").expect("the run must attest the entry it ran");
    assert_eq!(recorded["commit"], head, "the attestation names the release commit");
    assert_eq!(recorded["conclusion"], "success");
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        head,
        "the resume must create the tag"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0^{commit}"),
        head,
        "the resume must push the tag"
    );

    // The entry is attested now, so the next resume repeats nothing: a repeat needs a human, an
    // explicit `--resume`, and an attestation that says the step was not done.
    let again = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let again_stdout = String::from_utf8_lossy(&again.stdout);
    assert!(
        again.status.success(),
        "a resume that finds every entry attested is not an error; stderr:\n{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert!(
        !again_stdout.contains("was not attested"),
        "no entry may be reported as run a second time: {again_stdout}"
    );
    assert_eq!(
        fixture.read("publish-runs.txt").lines().count(),
        1,
        "an attested publish command must never be repeated silently"
    );
}

/// The gap-7 residual `docs/internals/pipeline.md` states: the crate went out (step 5) while the draft
/// stayed invisible, because the asset upload and the promotion are CI's work (step 6). Under S2 the
/// attestation is the run's own record, so the residual is now exactly the case where that record is
/// missing while the command really ran. A resume cannot tell the two apart, so it does what it says:
/// it names the entry as unattested and runs it, which for `cargo publish` is a refusal from the
/// registry rather than a silent duplicate — and recording the verdict by hand is what tells a later
/// resume the crate already went out. The property this test protected before the contract changed —
/// a publish step is never repeated silently — still holds: an attested entry is never repeated, and
/// an unattested one is never repeated without the resume saying so.
#[test]
fn a_resume_names_a_crate_publish_nothing_attested_before_it_runs_it_again() {
    let toml = TOML.replace(
        "echo published {version} > published.txt",
        "echo published {version} >> publish-runs.txt",
    );
    let (guard, remote, cfg) = prepared_repo_with("residual-crate-published-draft-invisible", &toml);
    let fixture = guard.fixture();
    fixture.write(".gitignore", "publish-runs.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(
        &fixture.dir,
        &["commit", "-q", "-m", "chore: ignore the publish marker"],
    );

    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    // The first attempt is the residual: the crate publish runs, both tags reach the remote, and the
    // draft is never promoted, so nothing on the release page is visible to a reader.
    let first = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head]);
    assert!(
        first.status.success(),
        "the first attempt must publish; stderr:\n{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        fixture.read("publish-runs.txt").lines().count(),
        1,
        "the crate publish must have run once"
    );
    assert!(
        gate_path(fixture, "publish-1").exists(),
        "the run attests the entry it ran (S2), which is the record a resume reads"
    );
    let tag = rev(&fixture.dir, "v1.3.0^{commit}");
    let remote_tag = rev(&remote.dir, "refs/tags/v1.3.0^{commit}");
    let floating = rev(&remote.dir, "refs/tags/v1^{commit}");
    assert_eq!(tag, head, "the first attempt must create the release tag");
    assert_eq!(remote_tag, head, "the first attempt must push the release tag");

    // The residual itself: the crate went out while the channel holds no record of it.
    std::fs::remove_file(gate_path(fixture, "publish-1")).expect("the test removes the record on purpose");

    let resumed = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stdout = String::from_utf8_lossy(&resumed.stdout);
    let stderr = String::from_utf8_lossy(&resumed.stderr);
    assert!(
        resumed.status.success(),
        "a resume runs the entry nothing attested; stderr:\n{stderr}"
    );
    for expected in [
        "entry 1",
        "echo published 1.3.0 >> publish-runs.txt",
        "was not attested",
        head.as_str(),
    ] {
        assert!(
            stdout.contains(expected),
            "the repeat is never silent: the line must name '{expected}':\n{stdout}"
        );
    }
    assert_eq!(
        fixture.read("publish-runs.txt").lines().count(),
        2,
        "the entry runs again because nothing attests it"
    );
    assert_eq!(
        rev(&fixture.dir, "v1.3.0^{commit}"),
        tag,
        "a resume over an existing release tag leaves it where it is"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0^{commit}"),
        remote_tag,
        "the repeated push leaves the remote tag alone"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1^{commit}"),
        floating,
        "the resumed run leaves the floating major tag alone"
    );

    // The repair handle: the human who knows the crate already went out records the verdict, and the
    // next resume repeats nothing at all.
    attest_step(fixture, "publish-1", &head);
    let again = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);
    assert!(
        again.status.success(),
        "the attested resume closes the release; stderr:\n{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert_eq!(
        fixture.read("publish-runs.txt").lines().count(),
        2,
        "an attested publish command must never be repeated silently"
    );
}

/// `--dry-run --resume` is allowed: it reports what the resume would do and writes nothing.
#[test]
fn a_resume_dry_run_reports_the_plan_and_writes_nothing() {
    let (guard, remote, cfg) = prepared_repo("resume-dry-run");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    let floating_before = rev(&fixture.dir, "v1^{commit}");
    attest_step(fixture, "publish-1", &head);

    let out = publish_cli(
        fixture,
        &["--tag", "v1.3.0", "--commit", &head, "--resume", "--dry-run"],
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "a resume dry run must pass; stderr:\n{stderr}");
    assert!(stdout.contains("Resume"), "the plan must name the resume: {stdout}");
    assert!(
        stdout.contains("echo published 1.3.0 > published.txt"),
        "the plan must name the command it would re-run: {stdout}"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "a dry run must not create the tag");
    assert_eq!(
        rev(&fixture.dir, "v1^{commit}"),
        floating_before,
        "a dry run must not move the floating major tag"
    );
    assert!(
        !remote_refs(&remote.dir).contains("refs/tags/"),
        "a dry run must push nothing: {}",
        remote_refs(&remote.dir)
    );
    assert!(
        !fixture.dir.join("published.txt").exists(),
        "a dry run must not run the publish commands"
    );
}

// ------------------------------------------------------------------------------------------------
// `on_post_release` is the other step a resume may not repeat (#326 D2)
//
// `[publish] commands` is not the only arbitrary code a release runs. A plugin may already have run
// in the attempt being continued, so a resume dispatches none and says which ones it left alone.
// ------------------------------------------------------------------------------------------------

/// A fixture plugin that drains its envelope, appends one line per invocation and answers. The line
/// is the proof of dispatch, so "the resume dispatched nothing" is a count, not a claim. Both
/// platforms are written out the way `tests/plugin_process_stderr_verbose.rs` does it: a `.cmd` file
/// needs no mode bit, a POSIX script does.
const POST_RELEASE_PLUGIN_UNIX: &str = "#!/bin/sh\ncat >/dev/null\nprintf 'ran\n' >> plugin-runs.log\nprintf '{}'\n";
const POST_RELEASE_PLUGIN_WINDOWS: &str = "@echo off\r\nfindstr . >nul\r\necho ran>>plugin-runs.log\r\necho {}\r\n";

fn post_release_plugin_file() -> &'static str {
    if cfg!(windows) {
        "release-plugin.cmd"
    } else {
        "release-plugin.sh"
    }
}

/// Marks the POSIX fixture executable. A batch file needs no mode bit.
fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)
            .expect("the fixture script exists")
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms).expect("the fixture script is executable");
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// How many times the host dispatched the fixture plugin: one appended line per invocation.
fn post_release_dispatches(fixture: &Fixture) -> usize {
    std::fs::read_to_string(fixture.dir.join("plugin-runs.log"))
        .map(|log| log.lines().count())
        .unwrap_or(0)
}

/// The deferred-publish fixture with a `[plugins.release]` process plugin that drains its envelope,
/// appends one line per invocation and answers.
///
/// The plugin's command is an absolute path inside the fixture, so the config is written once the
/// fixture exists: this helper commits the four fixture files first, then the plugin, its
/// `.gitignore` and the config that names it.
fn post_release_repo(name: &str) -> (FixtureGuard, Fixture, config::Config) {
    let (guard, remote, _) = prepared_repo_with(name, TOML);
    let fixture = guard.fixture();
    let script = fixture.dir.join(post_release_plugin_file());
    fixture.write(
        post_release_plugin_file(),
        if cfg!(windows) {
            POST_RELEASE_PLUGIN_WINDOWS
        } else {
            POST_RELEASE_PLUGIN_UNIX
        },
    );
    make_executable(&script);
    // Both files the closing phase produces are ignored: an ignored file is invisible to the
    // clean-tree guard, so a second invocation starts from the tree that guard requires.
    fixture.write(".gitignore", "plugin-runs.log\npublished.txt\n");
    let command = script.to_string_lossy().replace('\\', "/");
    fixture.write(
        "cutver.toml",
        &format!(
            "{TOML}\n[plugins.release]\nruntime = \"process\"\ncommand = \"{command}\"\ncapabilities = [\"lifecycle.v1\"]\nevents = [\"on_post_release\"]\n"
        ),
    );
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(
        &fixture.dir,
        &["commit", "-q", "-m", "chore: add the post-release fixture plugin"],
    );
    let cfg = common::load_config(guard.fixture());
    (guard, remote, cfg)
}

/// #326 D2 with #326 S3 and S6: what decides whether a resume dispatches `on_post_release` is no
/// longer the phase alone but the run's own record. A plugin the plain run dispatched and attested is
/// never dispatched a second time, and the line says which one was left alone — the property this
/// test protected before the contract changed, now resting on the attestation instead of on the flag.
#[test]
fn a_resume_repeats_no_post_release_plugin_the_plain_run_already_attested() {
    let (guard, remote, cfg) = post_release_repo("resume-post-release-plugin");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);

    let first = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head]);
    let first_stdout = String::from_utf8_lossy(&first.stdout);
    assert!(
        first.status.success(),
        "the plain closing phase must publish; stderr:\n{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        post_release_dispatches(fixture),
        1,
        "a plain `cutver publish` dispatches `on_post_release` exactly once; stdout:\n{first_stdout}"
    );
    assert!(
        !first_stdout.contains("not dispatched"),
        "a plain publish leaves no plugin alone: {first_stdout}"
    );
    let recorded = recorded_gate(fixture, "post-release").expect("the dispatch is attested (S3)");
    assert_eq!(recorded["commit"], head);
    assert_eq!(recorded["conclusion"], "success");

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the resume must succeed; stderr:\n{stderr}");
    assert_eq!(
        post_release_dispatches(fixture),
        1,
        "a plugin the channel attests must not be dispatched again: the marker must still hold the \
         single line the plain run wrote; stdout:\n{stdout}"
    );
    assert!(
        stdout.contains(
            "`on_post_release` not dispatched: `release` left alone, because a plugin may already \
             have run in the attempt this resume continues (`cutver release publish` without `--resume` \
             dispatches it)"
        ),
        "the rendered Resume line must stay byte-identical now that the names come from \
         PublishSummary: {stdout}"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0^{commit}"),
        head,
        "the repeated push must leave the release tag on the remote"
    );
}

/// T6 and ADR-0005's decision: a prerelease publishes exactly its own version, so the floating major
/// tag is stable-only. This is the decision point a later process reaches — `cutver publish` reads no
/// plan, so it decides the tag again from the version it publishes, and a `--tag 1.3.0-alpha.1` must
/// leave `v1` where the last stable release put it.
#[test]
fn publish_does_not_move_the_floating_major_tag_for_a_prerelease() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-prerelease-floating");
    let fixture = guard.fixture();
    let floating_before = rev(&fixture.dir, "v1^{commit}");
    // The fixture pushes the branch and never the floating tag, so the remote has none to keep: the
    // property is that the closing phase does not create one either.
    let remote_before = remote_refs(&remote.dir);

    run_deferred_publish(
        &cfg,
        Bump::Minor,
        false,
        &[],
        false,
        Some(Channel::alpha()),
        RELEASE_DATE,
    )
    .expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let summary =
        run_publish(&cfg, &publish_request("v1.3.0-alpha.1", Some(head.clone()))).expect("the closing phase succeeds");

    assert_eq!(
        rev(&fixture.dir, "v1.3.0-alpha.1^{commit}"),
        head,
        "the prerelease is still tagged"
    );
    assert_eq!(
        rev(&remote.dir, "refs/tags/v1.3.0-alpha.1^{commit}"),
        head,
        "the prerelease tag is still published"
    );
    assert_eq!(
        rev(&fixture.dir, "v1^{commit}"),
        floating_before,
        "the local floating major tag must not follow a prerelease"
    );
    let remote_after = remote_refs(&remote.dir);
    assert!(
        !remote_after.lines().any(|line| line == "refs/tags/v1"),
        "no floating major tag may reach the remote on a prerelease: {remote_after}"
    );
    assert!(
        !remote_before.lines().any(|line| line == "refs/tags/v1"),
        "the fixture starts without a remote floating tag: {remote_before}"
    );
    assert_eq!(
        summary.floating_tag, None,
        "the closing phase reports no floating tag it did not move"
    );
    let command = summary
        .publish_push_command
        .as_deref()
        .expect("the summary must name the push it ran");
    assert!(
        !command.contains("refs/tags/v1:"),
        "no forced floating refspec may be pushed: {command}"
    );
    assert!(
        fixture
            .read("published.txt")
            .trim()
            .starts_with("published 1.3.0-alpha.1"),
        "the publish commands still run on a prerelease"
    );
}

/// The second place a reader looks: `cutver publish` prints its outcome as a tree, and a deliberate
/// skip must be one of its sections. Phase 5 set the precedent — a resume that dispatches no
/// `on_post_release` plugin names the ones it left alone instead of letting the omission pass — and a
/// floating major tag that renders only as a missing line is the same defect (#326 D2, T6, ADR-0005).
#[test]
fn publish_names_the_floating_major_tag_it_deliberately_did_not_move() {
    let (guard, remote, cfg) = prepared_repo("deferred-publish-prerelease-floating-line");
    let fixture = guard.fixture();
    let floating_before = rev(&fixture.dir, "v1^{commit}");
    run_deferred_publish(
        &cfg,
        Bump::Minor,
        false,
        &[],
        false,
        Some(Channel::alpha()),
        RELEASE_DATE,
    )
    .expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let out = publish_cli(fixture, &["--tag", "v1.3.0-alpha.1", "--commit", &head]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the closing phase must publish; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("Stable-only"),
        "the outcome tree reports the skip instead of dropping the section: {stdout}"
    );
    assert!(
        stdout.contains(
            "the floating major tag 'v1' is not moved: 1.3.0-alpha.1 is a prerelease, and that tag is stable-only (ADR-0005)"
        ),
        "the skipped tag is named, with the reason and the decision behind it: {stdout}"
    );
    assert!(
        !stdout.contains("Floating tag"),
        "the tree does not also claim the tag it did not move: {stdout}"
    );
    assert_eq!(
        rev(&fixture.dir, "v1^{commit}"),
        floating_before,
        "the line and the refs agree: the floating major tag did not move"
    );
    assert!(
        !remote_refs(&remote.dir).lines().any(|line| line == "refs/tags/v1"),
        "no floating major tag reaches the remote: {}",
        remote_refs(&remote.dir)
    );
}

// ------------------------------------------------------------------------------------------------
// The run attests its own work (#326 S2, S3)
//
// Nothing in the product wrote an attestation before this: `--resume` demanded one no run could
// produce. The closing phase writes them now — `publish-<n>` immediately after entry `n` exits 0 and
// before entry `n+1` starts, `post-release` after a successful `on_post_release` dispatch — so the
// record and the repair handle are the same artifact.
// ------------------------------------------------------------------------------------------------

/// A probe entry that lists the gate channel at the moment it starts, so "entry 1 was attested
/// before entry 2 started" is recorded by the run itself instead of inferred afterwards.
fn channel_probe_file() -> &'static str {
    if cfg!(windows) {
        "channel-probe.cmd"
    } else {
        "channel-probe.sh"
    }
}

/// The command line that runs the probe. A script file keeps the platform's own quoting out of
/// `cutver.toml`, which is what `tests/release_deferred_publish.rs`'s sibling helpers already do.
fn channel_probe_command() -> &'static str {
    if cfg!(windows) {
        "channel-probe.cmd"
    } else {
        "sh channel-probe.sh"
    }
}

/// Writes and commits the probe plus the ignore rules for everything the run produces.
fn install_channel_probe(fixture: &Fixture) {
    if cfg!(windows) {
        fixture.write(
            channel_probe_file(),
            "@echo off\r\ndir /b .cutver\\attestations > channel-seen-by-2.txt 2>nul\r\nexit /b 0\r\n",
        );
    } else {
        fixture.write(
            channel_probe_file(),
            "ls .cutver/attestations > channel-seen-by-2.txt 2>/dev/null\nexit 0\n",
        );
    }
    fixture.write(".gitignore", "one.txt\nfour.txt\nchannel-seen-by-2.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-q", "-m", "chore: add the channel probe"]);
}

/// S2: every `[publish] commands` entry that exits `0` is attested as `publish-{index}` for the
/// release commit, before the next entry starts; one that fails attests nothing, and neither does an
/// entry the failure kept from running.
#[test]
fn the_run_attests_each_publish_command_before_the_next_one_starts() {
    let commands = format!(
        "commands = [\n  \"echo one > one.txt\",\n  \"{}\",\n  \"exit 1\",\n  \"echo four > four.txt\",\n]",
        channel_probe_command()
    );
    let toml = TOML.replace(r#"commands = ["echo published {version} > published.txt"]"#, &commands);
    let (guard, _remote, cfg) = prepared_repo_with("closing-phase-attests-each-command", &toml);
    let fixture = guard.fixture();
    install_channel_probe(fixture);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head]);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "entry 3 exits 1, so the closing phase must fail; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("exit 1"),
        "the failure must name the entry that failed, not the one before it:\n{stderr}"
    );

    // Entry 1 was on disk when entry 2 started: that ordering is what makes the record usable.
    let seen = fixture.read("channel-seen-by-2.txt");
    assert!(
        seen.contains("publish-1.json"),
        "entry 1 must be attested before entry 2 starts, and the probe saw:\n{seen}"
    );
    for gate in ["publish-1", "publish-2"] {
        let recorded = recorded_gate(fixture, gate).unwrap_or_else(|| panic!("the run must attest '{gate}'"));
        assert_eq!(recorded["gate"], gate, "the record names its own gate");
        assert_eq!(recorded["commit"], head, "'{gate}' must name the release commit");
        assert_eq!(
            recorded["conclusion"], "success",
            "'{gate}' must record the exit that happened"
        );
    }
    for gate in ["publish-3", "publish-4"] {
        assert!(
            !gate_path(fixture, gate).exists(),
            "'{gate}' must not be attested: it failed, or the failure kept it from running"
        );
    }
    assert!(fixture.dir.join("one.txt").exists(), "entry 1 ran");
    assert!(
        !fixture.dir.join("four.txt").exists(),
        "entry 4 must not run once entry 3 failed"
    );
}

/// S3: a successful `on_post_release` dispatch is attested as `post-release` for the release commit,
/// which is the only release-object evidence the binary can produce.
#[test]
fn a_plain_publish_attests_the_post_release_dispatch_it_ran() {
    let (guard, _remote, cfg) = post_release_repo("closing-phase-attests-post-release");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head]);

    assert!(
        out.status.success(),
        "the closing phase must publish; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(post_release_dispatches(fixture), 1, "the plugin is dispatched once");
    let recorded = recorded_gate(fixture, "post-release").expect("a successful dispatch must be attested");
    assert_eq!(recorded["gate"], "post-release");
    assert_eq!(recorded["commit"], head, "the record names the release commit");
    assert_eq!(recorded["conclusion"], "success");
}

/// S4: `--resume` reads the attested prefix as steps it must not repeat and runs the rest from the
/// first unattested entry, naming that entry and the fact that nothing attested it.
#[test]
fn a_resume_runs_from_the_first_unattested_publish_command_and_names_it() {
    let commands = "commands = [\n  \"echo one >> runs.txt\",\n  \"echo two >> runs.txt\",\n]";
    let toml = TOML.replace(r#"commands = ["echo published {version} > published.txt"]"#, commands);
    let (guard, _remote, cfg) = prepared_repo_with("resume-runs-from-the-first-gap", &toml);
    let fixture = guard.fixture();
    fixture.write(".gitignore", "runs.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-q", "-m", "chore: ignore the run marker"]);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    // Entry 1 really ran in an earlier attempt, so the evidence says so and the resume must not
    // repeat it. Entry 2 has no record, so the resume starts there.
    attest_step(fixture, "publish-1", &head);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "the resume must close the release; stderr:\n{stderr}"
    );
    for expected in ["entry 2", "echo two >> runs.txt", "was not attested", head.as_str()] {
        assert!(
            stdout.contains(expected),
            "the resume must name the entry it runs and say it was not attested, with '{expected}':\n{stdout}"
        );
    }
    assert!(
        fixture.read("runs.txt").lines().count() == 1,
        "the attested entry must not run again: {}",
        fixture.read("runs.txt")
    );
    assert!(fixture.read("runs.txt").contains("two"), "the unattested entry ran");
    let recorded = recorded_gate(fixture, "publish-2").expect("the run attests the entry it ran");
    assert_eq!(recorded["commit"], head);
    assert_eq!(recorded["conclusion"], "success");
    assert!(
        gate_path(fixture, "publish-1").exists(),
        "the attested entry keeps its record"
    );
}

/// S5: an attested entry after an unattested one is this program's own bookkeeping defect, not a
/// release state, so it is named instead of executed.
#[test]
fn a_resume_refuses_an_attestation_prefix_that_is_not_contiguous() {
    let commands =
        "commands = [\n  \"echo one >> runs.txt\",\n  \"echo two >> runs.txt\",\n  \"echo three >> runs.txt\",\n]";
    let toml = TOML.replace(r#"commands = ["echo published {version} > published.txt"]"#, commands);
    let (guard, remote, cfg) = prepared_repo_with("resume-attestation-gap", &toml);
    let fixture = guard.fixture();
    fixture.write(".gitignore", "runs.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-q", "-m", "chore: ignore the run marker"]);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);
    attest_step(fixture, "publish-3", &head);

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "a non-contiguous prefix must be refused; stdout:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    for expected in ["entry 2", "entry 3", "publish-2", "publish-3", "bookkeeping"] {
        assert!(
            stderr.contains(expected),
            "the refusal must name '{expected}':\n{stderr}"
        );
    }
    assert!(
        stderr.contains("Nothing was written"),
        "the refusal must say what did not happen:\n{stderr}"
    );
    assert!(
        !fixture.dir.join("runs.txt").exists(),
        "no publish command may run over a prefix this program cannot explain"
    );
    assert_nothing_was_published(fixture, &remote);
}

/// S6: `--resume` dispatches `on_post_release` when `post-release` is unattested and every publish
/// command is attested: that is what CI's asset upload needs, and nothing else can produce it.
#[test]
fn a_resume_dispatches_the_post_release_plugin_when_every_command_is_attested() {
    let (guard, _remote, cfg) = post_release_repo("resume-dispatches-post-release");
    let fixture = guard.fixture();
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);
    assert_eq!(
        post_release_dispatches(fixture),
        0,
        "the fixture starts with no dispatch to repeat"
    );

    let out = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the resume must succeed; stderr:\n{stderr}");
    assert_eq!(
        post_release_dispatches(fixture),
        1,
        "a resume dispatches `on_post_release` once when nothing attests it; stdout:\n{stdout}"
    );
    assert!(
        !stdout.contains("not dispatched"),
        "the resume dispatched the plugin, so it must not report leaving it alone: {stdout}"
    );
    let recorded = recorded_gate(fixture, "post-release").expect("the dispatch is attested");
    assert_eq!(recorded["commit"], head);
    assert_eq!(recorded["conclusion"], "success");
}

// ------------------------------------------------------------------------------------------------
// The record the run writes is evidence, not an uncommitted change (S2, D1)
//
// The closing phase declares the attestation directory to the clean-tree guard; the inline phase
// writes the same record and must declare the same directory, or a repository publishes exactly once.
// ------------------------------------------------------------------------------------------------

#[test]
fn an_inline_bump_leaves_the_next_bump_a_clean_tree() {
    let toml = TOML.replace(
        r#"commands = ["echo published {version} > published.txt"]"#,
        r#"commands = ["echo published {version} >> publish-runs.log"]"#,
    );
    let (guard, _remote, cfg) = prepared_repo_with("inline-attestations-are-inputs", &toml);
    let fixture = guard.fixture();
    // The command's own output is ignored, so the only untracked entry a run leaves is the record it
    // wrote: this test is about that record, not about a marker file of its own making.
    fixture.write(".gitignore", "publish-runs.log\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(
        &fixture.dir,
        &["commit", "-q", "-m", "chore: ignore the publish marker"],
    );

    bump_run(&cfg, Bump::Minor, false, &[], None, RELEASE_DATE).expect("the first release succeeds");
    assert_eq!(
        porcelain(fixture),
        "?? .cutver/",
        "the inline phase attests the entry it ran, and that is the only untracked entry it leaves"
    );

    bump_run(&cfg, Bump::Patch, false, &[], None, RELEASE_DATE)
        .expect("the record of the previous release is evidence, not a change in the tree");

    let head = rev(&fixture.dir, "HEAD");
    assert_eq!(
        rev(&fixture.dir, "v1.3.1^{commit}"),
        head,
        "the second release must be tagged"
    );
    let recorded = recorded_gate(fixture, "publish-1").expect("the second run attests its own entry");
    assert_eq!(recorded["commit"], head, "the record names the second release commit");
    assert_eq!(recorded["conclusion"], "success");
}

/// #326 S4, D3: a rehearsal names the entry the real resume would run, so the plan and the run agree.
#[test]
fn a_resume_dry_run_names_the_entry_the_real_resume_would_run() {
    let commands = "commands = [\n  \"echo one >> runs.txt\",\n  \"echo two >> runs.txt\",\n]";
    let toml = TOML.replace(r#"commands = ["echo published {version} > published.txt"]"#, commands);
    let (guard, _remote, cfg) = prepared_repo_with("resume-dry-run-names-the-entry", &toml);
    let fixture = guard.fixture();
    fixture.write(".gitignore", "runs.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-q", "-m", "chore: ignore the run marker"]);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);

    let planned = publish_cli(
        fixture,
        &["--tag", "v1.3.0", "--commit", &head, "--resume", "--dry-run"],
    );

    let stdout = String::from_utf8_lossy(&planned.stdout);
    let stderr = String::from_utf8_lossy(&planned.stderr);
    assert!(
        planned.status.success(),
        "a resume dry run must pass; stderr:\n{stderr}"
    );
    for expected in ["entry 2", "echo two >> runs.txt", "was not attested", head.as_str()] {
        assert!(
            stdout.contains(expected),
            "the plan must name the entry the real resume would run and say it was not attested, \
             with '{expected}':\n{stdout}"
        );
    }
    assert!(
        !stdout.contains("runs none of them"),
        "a rehearsal with an entry left to run must not report a complete prefix: {stdout}"
    );
    assert!(!tag_exists(fixture, "v1.3.0"), "a dry run must not create the tag");
    assert!(
        !fixture.dir.join("runs.txt").exists(),
        "a dry run must run no publish command"
    );
    assert!(
        !gate_path(fixture, "publish-2").exists(),
        "a dry run must attest nothing"
    );
    let sinks = common::ci::Sinks::new("resume-dry-run-names-the-entry");
    let rehearsed = common::ci::with_ci(
        &fixture.dir,
        &[
            "release",
            "publish",
            "--tag",
            "v1.3.0",
            "--commit",
            &head,
            "--resume",
            "--dry-run",
            "--json",
        ],
        &sinks,
    );
    assert!(
        rehearsed.status.success(),
        "the rehearsal must pass; stderr:
{}",
        String::from_utf8_lossy(&rehearsed.stderr)
    );
    assert!(
        sinks.output_text().contains(
            "publish_commands_run=0
"
        ),
        "a rehearsal executes no entry, even the one it names: {}",
        sinks.output_text()
    );

    // The same entry, named by the real run: the plan the rehearsal printed is the one it follows.
    let real = publish_cli(fixture, &["--tag", "v1.3.0", "--commit", &head, "--resume"]);
    let real_stdout = String::from_utf8_lossy(&real.stdout);
    assert!(
        real.status.success(),
        "the real resume must close the release; stderr:\n{}",
        String::from_utf8_lossy(&real.stderr)
    );
    for expected in ["entry 2", "echo two >> runs.txt", "was not attested"] {
        assert!(
            real_stdout.contains(expected),
            "the real run must name the entry the rehearsal named, with '{expected}':\n{real_stdout}"
        );
    }
    let ran = fixture.read("runs.txt");
    assert_eq!(ran.lines().count(), 1, "only the unattested entry ran: {ran}");
    assert!(ran.contains("two"), "the unattested entry ran: {ran}");
}

/// #326 S4, D2: a resume reports the entries it did not run in both channels — `exit_code: null` in
/// the machine object, and a `publish_commands_run` that counts what this invocation really ran.
#[test]
fn a_resume_json_reports_no_exit_code_for_an_entry_it_did_not_run() {
    let commands = "commands = [\n  \"echo one >> runs.txt\",\n  \"echo two >> runs.txt\",\n]";
    let toml = TOML.replace(r#"commands = ["echo published {version} > published.txt"]"#, commands);
    let (guard, _remote, cfg) = prepared_repo_with("resume-json-counts-what-ran", &toml);
    let fixture = guard.fixture();
    fixture.write(".gitignore", "runs.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-q", "-m", "chore: ignore the run marker"]);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);
    let sinks = common::ci::Sinks::new("resume-json-counts-what-ran");

    let out = common::ci::with_ci(
        &fixture.dir,
        &[
            "release", "publish", "--tag", "v1.3.0", "--commit", &head, "--resume", "--json",
        ],
        &sinks,
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the resume must close the release; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The extra line above it is `git`'s own: the floating-major force push reports the ref it moved.
    let object = stdout
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or_else(|| panic!("the run must print its object: {stdout:?}"));
    let document: serde_json::Value = serde_json::from_str(object.trim())
        .unwrap_or_else(|err| panic!("stdout is one JSON object: {err}: {stdout:?}"));
    let entries = document["publish_commands"]
        .as_array()
        .expect("one entry per declared entry");
    assert_eq!(
        entries.len(),
        2,
        "the declaration is reported whole, run or not: {document}"
    );
    assert_eq!(entries[0]["position"], 1);
    assert_eq!(
        entries[0]["exit_code"],
        serde_json::Value::Null,
        "the attested entry did not run, so it has no code: {document}"
    );
    assert_eq!(entries[1]["position"], 2);
    assert_eq!(entries[1]["exit_code"], 0, "the entry this resume ran reports its code");
    let fields = sinks.output_text();
    assert!(
        fields.contains("publish_commands_run=1\n"),
        "the count is what ran, not what was declared: {fields}"
    );
    let ran = fixture.read("runs.txt");
    assert_eq!(ran.lines().count(), 1, "only the unattested entry ran: {ran}");
    assert!(ran.contains("two"), "the unattested entry ran: {ran}");
}

/// D2, and the case arithmetic gets wrong: a resume that finds every entry attested executes nothing,
/// so it reports `0` — not the size of the declaration it was handed.
#[test]
fn a_resume_with_every_entry_attested_reports_no_command_ran() {
    let commands = "commands = [\n  \"echo one >> runs.txt\",\n  \"echo two >> runs.txt\",\n]";
    let toml = TOML.replace(r#"commands = ["echo published {version} > published.txt"]"#, commands);
    let (guard, _remote, cfg) = prepared_repo_with("resume-nothing-left-reports-zero", &toml);
    let fixture = guard.fixture();
    fixture.write(".gitignore", "runs.txt\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-q", "-m", "chore: ignore the run marker"]);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);
    attest_step(fixture, "publish-2", &head);
    let sinks = common::ci::Sinks::new("resume-nothing-left-reports-zero");

    let out = common::ci::with_ci(
        &fixture.dir,
        &[
            "release", "publish", "--tag", "v1.3.0", "--commit", &head, "--resume", "--json",
        ],
        &sinks,
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "a resume with nothing left is not an error; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let fields = sinks.output_text();
    assert!(
        fields.contains("publish_commands_run=0\n"),
        "nothing ran, so the count is 0 and not the size of the declaration: {fields}"
    );
    assert!(
        !fixture.dir.join("runs.txt").exists(),
        "no `[publish] commands` entry may run when all of them are attested"
    );
    let object = stdout
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or_else(|| panic!("the run must print its object: {stdout:?}"));
    let document: serde_json::Value = serde_json::from_str(object.trim())
        .unwrap_or_else(|err| panic!("stdout is one JSON object: {err}: {stdout:?}"));
    let entries = document["publish_commands"]
        .as_array()
        .expect("one entry per declared entry");
    assert_eq!(entries.len(), 2, "the declaration is reported whole: {document}");
    for entry in entries {
        assert_eq!(
            entry["exit_code"],
            serde_json::Value::Null,
            "no entry ran, so none has a code: {document}"
        );
    }
}

/// D2, the plain case: with no attested prefix there is nothing to skip, so the count is the number of
/// entries the run really executed.
#[test]
fn a_plain_publish_reports_every_command_it_ran() {
    let commands = "commands = [
  \"echo one >> runs.txt\",
  \"echo two >> runs.txt\",
]";
    let toml = TOML.replace(r#"commands = ["echo published {version} > published.txt"]"#, commands);
    let (guard, _remote, cfg) = prepared_repo_with("plain-publish-counts-what-ran", &toml);
    let fixture = guard.fixture();
    fixture.write(
        ".gitignore",
        "runs.txt
",
    );
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-q", "-m", "chore: ignore the run marker"]);
    run_deferred_publish(&cfg, Bump::Minor, false, &[], false, None, RELEASE_DATE).expect("the prepare phase succeeds");
    let head = rev(&fixture.dir, "HEAD");
    let sinks = common::ci::Sinks::new("plain-publish-counts-what-ran");

    let out = common::ci::with_ci(
        &fixture.dir,
        &["release", "publish", "--tag", "v1.3.0", "--commit", &head],
        &sinks,
    );

    assert!(
        out.status.success(),
        "the closing phase must publish; stderr:
{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let ran = fixture.read("runs.txt");
    assert_eq!(ran.lines().count(), 2, "both entries ran: {ran}");
    assert!(
        sinks.output_text().contains(
            "publish_commands_run=2
"
        ),
        "both entries ran, so the count is 2: {}",
        sinks.output_text()
    );
}

/// D1 on the read-only surface: a plan reads the attestation directory as evidence, and still refuses a
/// change that is not one.
#[test]
fn a_plan_does_not_read_the_attestation_directory_as_a_dirty_tree() {
    let (guard, _remote, _cfg) = prepared_repo("plan-attestations-are-inputs");
    let fixture = guard.fixture();
    let head = rev(&fixture.dir, "HEAD");
    attest_step(fixture, "publish-1", &head);
    assert_eq!(
        porcelain(fixture),
        "?? .cutver/",
        "the record is the only untracked entry the plan reads"
    );

    let planned = cutver_command(&fixture.dir)
        .args(["release", "plan", "--json", "minor"])
        .output()
        .expect("failed to execute cutver release plan");
    assert_eq!(
        planned.status.code(),
        Some(0),
        "a blocked plan still reports its blockers; stderr:\n{}",
        String::from_utf8_lossy(&planned.stderr)
    );
    let plan: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&planned.stdout).trim()).expect("the plan is one JSON object");
    let blockers: Vec<String> = plan["blockers"]
        .as_array()
        .expect("blockers is an array")
        .iter()
        .map(|blocker| blocker.as_str().unwrap_or_default().to_string())
        .collect();
    assert!(
        !blockers.iter().any(|blocker| blocker.contains("uncommitted changes")),
        "the attestation directory is the run's own evidence, not a change in the tree: {blockers:?}"
    );

    // The exemption is the attestation directory alone: a change beside it is still a change.
    fixture.write(".cutver/rogue.txt", "work in progress\n");
    let with_rogue = cutver_command(&fixture.dir)
        .args(["release", "plan", "--json", "minor"])
        .output()
        .expect("failed to execute cutver release plan");
    let blocked: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&with_rogue.stdout).trim()).expect("the plan is one JSON object");
    let blockers: Vec<String> = blocked["blockers"]
        .as_array()
        .expect("blockers is an array")
        .iter()
        .map(|blocker| blocker.as_str().unwrap_or_default().to_string())
        .collect();
    assert!(
        blockers
            .iter()
            .any(|blocker| blocker.contains("uncommitted changes") && blocker.contains(".cutver")),
        "a change outside the declared directory must still block and be named: {blockers:?}"
    );
}
