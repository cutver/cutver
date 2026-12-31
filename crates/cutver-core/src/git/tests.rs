use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::log::{commits_since, list_authors_since, raw_commits_since, resolve_author};
use super::ops::{
    branch_push_args, commit, commit_ext, commit_message, is_floating_major_tag, push, push_tag, push_tag_force, stage,
    tag, tag_force_push_args, tag_push_args, update_floating_tag,
};
use super::remote::normalize_repo_url;
use super::status::{current_branch, is_clean, parse_branch, rev_parse, status_files};
use super::tags::{latest_tag, list_tags, remote_tag_exists, tag_exists, tag_name};
use super::types::{CommitSha, Error, RawCommit, TagName, TagPrefix};

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn tmp_id(prefix: &str) -> String {
    let n = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    format!("{}-{}-{}", prefix, std::process::id(), n)
}

fn tmp_repo() -> PathBuf {
    let dir = std::env::temp_dir().join(tmp_id("cutver-git"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for a in [
        &["init", "-q"] as &[&str],
        &["config", "user.email", "t@e.com"],
        &["config", "user.name", "T"],
        &["config", "commit.gpgsign", "false"],
        &["config", "tag.gpgsign", "false"],
    ] {
        assert!(
            Command::new("git")
                .current_dir(&dir)
                .args(a)
                .status()
                .unwrap()
                .success()
        );
    }
    fs::write(dir.join("x"), "a").unwrap();
    git(&dir, &["add", "x"]);
    git(&dir, &["commit", "-m", "i", "-q"]);
    dir
}

fn git_stdout(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git").current_dir(repo).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn git(repo: &Path, args: &[&str]) {
    assert!(
        Command::new("git")
            .current_dir(repo)
            .args(args)
            .status()
            .unwrap()
            .success()
    );
}

/// Commits the working tree as `author`, the shape `list_authors_since` resolves an identity from.
fn commit_as(dir: &Path, message: &str, author: &str) {
    let author_arg = format!("--author={author}");
    git(dir, &["commit", "-am", message, &author_arg, "-q"]);
}

#[test]
fn commit_message_and_tag_name_build() {
    assert_eq!(
        commit_message("chore(release): v{version}", "1.2.3"),
        "chore(release): v1.2.3"
    );
    assert_eq!(tag_name("v", "1.2.3"), "v1.2.3");
    assert_eq!(tag_name("", "1.2.3"), "1.2.3");
}

#[test]
fn is_clean_detects_dirty() {
    assert!(is_clean("") && is_clean("   \n") && !is_clean(" M src/main.rs") && !is_clean("?? src/main.rs"));
}

#[test]
fn parse_branch_trims_newline() {
    assert!(parse_branch("main\n") == "main" && parse_branch("feature/x") == "feature/x");
}

#[test]
fn stage_dry_run_reports_command_and_empty_returns_none() {
    let report = stage(".", &["a.txt".into(), "b.txt".into()], true).unwrap().unwrap();
    assert!(report.starts_with("git add") && report.contains("a.txt") && report.contains("b.txt"));
    assert!(stage(".", &[], true).unwrap().is_none());
}

#[test]
fn commit_and_tag_dry_run_report_commands() {
    assert_eq!(
        commit(".", "chore: v1.0.0", true).unwrap().unwrap(),
        r#"git commit -m "chore: v1.0.0""#
    );
    assert_eq!(
        commit_ext(".", "chore: v1.0.0", true, true).unwrap().unwrap(),
        r#"git commit --allow-empty -m "chore: v1.0.0""#
    );
    assert_eq!(
        tag(".", "v1.0.0", "1.0.0", true).unwrap().unwrap(),
        r#"git tag -a v1.0.0 -m "Release 1.0.0""#
    );
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn tag_detects_existing_and_skips_at_head() {
    let dir = tmp_repo();
    git(&dir, &["tag", "v1"]);
    assert!(tag_exists(&dir, "v1").unwrap() && !tag_exists(&dir, "v2").unwrap());
    assert_eq!(
        tag(&dir, "v1", "1", false).unwrap(),
        Some("skipped (already points at HEAD): v1".into())
    );
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn tag_errors_when_points_elsewhere() {
    let dir = tmp_repo();
    let first = rev_parse(&dir, "HEAD").unwrap();
    fs::write(dir.join("x"), "b").unwrap();
    git(&dir, &["commit", "-am", "c2", "-q"]);
    git(&dir, &["tag", "v1", &first]);
    assert!(tag(&dir, "v1", "1", false).is_err());
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn test_list_tags_filtered_and_unfiltered() {
    let dir = tmp_repo();
    assert_eq!(list_tags(&dir, None).unwrap(), Vec::<String>::new());
    assert_eq!(list_tags(&dir, Some("v")).unwrap(), Vec::<String>::new());

    git(&dir, &["tag", "v1.0.0"]);
    git(&dir, &["tag", "v1.1.0"]);
    git(&dir, &["tag", "2.0.0"]);
    git(&dir, &["tag", "release/v0.1.0"]);

    let all = list_tags(&dir, None).unwrap();
    assert_eq!(all, vec!["2.0.0", "release/v0.1.0", "v1.0.0", "v1.1.0"]);

    let all_empty_prefix = list_tags(&dir, Some("")).unwrap();
    assert_eq!(all_empty_prefix, vec!["2.0.0", "release/v0.1.0", "v1.0.0", "v1.1.0"]);

    let v_tags = list_tags(&dir, Some("v")).unwrap();
    assert_eq!(v_tags, vec!["v1.0.0", "v1.1.0"]);

    let rel_tags = list_tags(&dir, Some("release/")).unwrap();
    assert_eq!(rel_tags, vec!["release/v0.1.0"]);

    let none_matching = list_tags(&dir, Some("not-found")).unwrap();
    assert!(none_matching.is_empty());
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn latest_tag_and_commits_since() {
    let dir = tmp_repo();
    // Initially no tags
    assert_eq!(latest_tag(&dir, None).unwrap(), None);
    assert_eq!(latest_tag(&dir, Some("v")).unwrap(), None);

    // All commits since initial
    let all_commits = commits_since(&dir, None).unwrap();
    assert_eq!(all_commits, vec!["i"]);

    // Tag initial commit as v1.0.0
    git(&dir, &["tag", "v1.0.0"]);
    assert_eq!(latest_tag(&dir, None).unwrap(), Some("v1.0.0".to_string()));
    assert_eq!(latest_tag(&dir, Some("v")).unwrap(), Some("v1.0.0".to_string()));
    assert_eq!(latest_tag(&dir, Some("release/")).unwrap(), None);

    // No commits since v1.0.0 yet
    let since_v1 = commits_since(&dir, Some("v1.0.0")).unwrap();
    assert!(since_v1.is_empty());

    // Add a commit with multiline message
    fs::write(dir.join("x"), "c2").unwrap();
    git(
        &dir,
        &["commit", "-am", "feat: new feature\n\nDetailed explanation", "-q"],
    );

    // Add another commit
    fs::write(dir.join("x"), "c3").unwrap();
    git(&dir, &["commit", "-am", "fix: small bug", "-q"]);

    let new_commits = commits_since(&dir, Some("v1.0.0")).unwrap();
    assert_eq!(new_commits.len(), 2);
    assert_eq!(new_commits[0], "fix: small bug");
    assert_eq!(new_commits[1], "feat: new feature\n\nDetailed explanation");

    let raw_commits = raw_commits_since(&dir, Some("v1.0.0")).unwrap();
    assert_eq!(raw_commits.len(), 2);
    assert_eq!(raw_commits[0].message, "fix: small bug");
    assert_eq!(raw_commits[0].author_name, "T");
    assert_eq!(raw_commits[0].author_email, "t@e.com");
    assert_eq!(raw_commits[0].hash.len(), 40);
    assert_eq!(raw_commits[0].short_hash.len(), 7);
    assert_eq!(raw_commits[1].message, "feat: new feature\n\nDetailed explanation");
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn current_branch_resolves_and_detects_detached_head() {
    let dir = tmp_repo();
    let branch = current_branch(&dir).unwrap();
    assert!(!branch.is_empty());
    git(&dir, &["checkout", "--detach", "HEAD", "-q"]);
    assert!(current_branch(&dir).is_err());
}

#[test]
fn push_dry_run_formatting() {
    let dir = tmp_repo();
    let branch = current_branch(&dir).unwrap();

    // One push names one ref: the argv carries `refs/heads/<branch>` and never `--tags`, so a
    // rejected tag cannot roll a branch update back with it (issue #263).
    assert_eq!(
        push(&dir, Some("main"), true).unwrap(),
        Some("git push origin refs/heads/main".into())
    );
    assert_eq!(
        push(&dir, None, true).unwrap(),
        Some(format!("git push origin refs/heads/{branch}"))
    );

    // A detached HEAD cannot name a branch, so the push aborts instead of inventing `HEAD`, which
    // git rejects with 'fatal: You are not currently on a branch'.
    git(&dir, &["checkout", "--detach", "HEAD", "-q"]);
    let err = push(&dir, None, true).unwrap_err();
    assert!(
        matches!(err, Error::PushBranchUnresolved { .. }),
        "unexpected error: {err}"
    );
    // An explicit branch needs no resolution and is still reported.
    assert_eq!(
        push(&dir, Some("main"), true).unwrap(),
        Some("git push origin refs/heads/main".into())
    );
}

#[test]
fn push_without_a_resolvable_branch_errors() {
    // A directory that is not a repository has no branch to name. Falling back to `HEAD` produced
    // a refspec git rejects later in the release; the push now fails here with the reason.
    let err = push(Path::new("/nonexistent-dir-cutver"), None, true).unwrap_err();
    assert!(
        matches!(err, Error::PushBranchUnresolved { .. }),
        "unexpected error: {err}"
    );
    assert_eq!(
        push(Path::new("/nonexistent-dir-cutver"), Some("main"), true).unwrap(),
        Some("git push origin refs/heads/main".into())
    );
}

#[test]
fn push_executes_to_remote_without_publishing_local_tags() {
    let dir = tmp_repo();
    let remote = std::env::temp_dir().join(tmp_id("cutver-git-remote"));
    let _ = fs::remove_dir_all(&remote);
    fs::create_dir_all(&remote).unwrap();
    git_stdout(&remote, &["init", "--bare", "-q"]);
    git(&dir, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&dir, &["tag", "v1.0.0"]);

    // The branch push sends exactly the branch: a local tag stays local.
    assert_eq!(push(&dir, None, false).unwrap(), None);
    assert_eq!(
        git_stdout(&remote, &["tag", "-l", "v1.0.0"]).trim(),
        "",
        "the branch push must not publish tags it was not asked to send"
    );
    let branch = current_branch(&dir).unwrap();
    assert!(git_stdout(&remote, &["branch", "-l", &branch]).contains(&branch));

    // The release tag has its own call, and it names exactly one ref.
    assert_eq!(push_tag(&dir, "v1.0.0", false).unwrap(), None);
    assert_eq!(git_stdout(&remote, &["tag", "-l", "v1.0.0"]).trim(), "v1.0.0");

    let _ = fs::remove_dir_all(&remote);
}

/// S4/S5 (#490): a rejection the remote sends is quoted in the pushed ref's detail, so the server's
/// own words reach the error, its remedy and the `--json` envelope instead of dying in the stderr
/// `Command::status()` inherited and never read.
#[test]
fn push_quotes_the_remote_rejection_in_the_error_detail() {
    let dir = tmp_repo();
    let remote = std::env::temp_dir().join(tmp_id("cutver-git-rejecting-remote"));
    let _ = fs::remove_dir_all(&remote);
    fs::create_dir_all(&remote).unwrap();
    // A non-bare remote refuses to move the branch it has checked out, and that refusal is the
    // remote's receive-pack speaking: real server stderr with no hook to install or mark executable,
    // so it refuses the same way on every platform.
    git_stdout(&remote, &["init", "-q"]);
    git(&dir, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&dir, &["tag", "v1.0.0"]);

    // A push the remote accepts reports no detail: the capture runs (git writes its progress to
    // stderr either way), and nothing it holds reaches the success path.
    assert_eq!(push_tag(&dir, "v1.0.0", false).unwrap(), None);

    let err = push(&dir, None, false).unwrap_err();

    let Error::PushRef { detail, .. } = err else {
        panic!("a refused push reports a push-ref failure, got {err}")
    };
    assert!(
        detail.contains("refusing to update checked out branch"),
        "the remote's own words must reach the caller, got: {detail}"
    );
    assert!(
        detail.contains("remote rejected"),
        "the server's verdict stays named, got: {detail}"
    );
    assert_eq!(
        detail.lines().count(),
        1,
        "the detail is one line so the remedy under it keeps its shape, got: {detail}"
    );

    let _ = fs::remove_dir_all(&remote);
}

#[test]
fn push_argv_names_exactly_one_ref_and_forces_only_the_floating_tag() {
    assert_eq!(branch_push_args("main"), vec!["push", "origin", "refs/heads/main"]);
    assert_eq!(tag_push_args("v1.2.3"), vec!["push", "origin", "refs/tags/v1.2.3"]);
    assert_eq!(
        tag_force_push_args("v1"),
        vec!["push", "origin", "+refs/tags/v1:refs/tags/v1"]
    );

    // Nothing here may publish refs it was not asked to send, and only the floating-tag refspec
    // may force (Pillar II.2).
    for argv in [branch_push_args("main"), tag_push_args("v1.2.3")] {
        for forbidden in ["--tags", "--all", "--mirror"] {
            assert!(
                !argv.iter().any(|arg| arg == forbidden),
                "{argv:?} contains {forbidden}"
            );
        }
        assert!(!argv.iter().any(|arg| arg.starts_with('+')), "{argv:?} forces a ref");
    }
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn status_files_detects_changes_and_ignores_untracked() {
    let dir = tmp_repo();
    assert!(status_files(&dir).unwrap().is_empty());
    fs::write(dir.join("x"), "modified").unwrap();
    fs::write(dir.join("y.txt"), "untracked").unwrap();
    let files = status_files(&dir).unwrap();
    assert!(files.contains(&"x".to_string()));
    // Untracked files must NEVER be returned
    assert!(!files.contains(&"y.txt".to_string()));
}

#[test]
fn test_normalize_repo_url() {
    assert_eq!(
        normalize_repo_url("git@github.com:Row0902/cutver.git"),
        "https://github.com/Row0902/cutver"
    );
    assert_eq!(
        normalize_repo_url("git@gitlab.com:org/sub/repo.git"),
        "https://gitlab.com/org/sub/repo"
    );
    assert_eq!(
        normalize_repo_url("https://github.com/Row0902/cutver.git"),
        "https://github.com/Row0902/cutver"
    );
    assert_eq!(
        normalize_repo_url("https://github.com/Row0902/cutver"),
        "https://github.com/Row0902/cutver"
    );
}

#[test]
fn test_resolve_author() {
    assert_eq!(
        resolve_author("Rowell Urbaez Reyes", "167712855+Row0902@users.noreply.github.com"),
        "Row0902"
    );
    assert_eq!(resolve_author("Rowell", "Row0902@users.noreply.github.com"), "Row0902");
    assert_eq!(resolve_author("Alice Smith", "alice@example.com"), "Alice Smith");
    assert_eq!(
        resolve_author("Bob", "12345+octocat@USERS.NOREPLY.GITHUB.COM"),
        "octocat"
    );
    assert_eq!(resolve_author("Fallback", "@users.noreply.github.com"), "Fallback");
    assert_eq!(
        resolve_author("Fallback", "12345+@users.noreply.github.com"),
        "Fallback"
    );
    assert_eq!(
        resolve_author("Charlie", "<167712855+Row0902@users.noreply.github.com>"),
        "Row0902"
    );
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn test_list_authors_since_and_between() {
    let dir = tmp_repo();
    let authors = list_authors_since(&dir, None).unwrap();
    assert_eq!(authors, vec!["T".to_string()]);

    git(&dir, &["tag", "v1.0.0"]);
    let authors_since = list_authors_since(&dir, Some("v1.0.0")).unwrap();
    assert!(authors_since.is_empty());

    // New commit by another author
    fs::write(dir.join("x"), "c2").unwrap();
    commit_as(&dir, "c2", "Alice <a@e.com>");

    let authors_new = list_authors_since(&dir, Some("v1.0.0")).unwrap();
    assert_eq!(authors_new, vec!["Alice".to_string()]);

    // Commit with GitHub noreply email (with ID+)
    fs::write(dir.join("x"), "c3").unwrap();
    commit_as(&dir, "c3", "Full Name <167712855+Row0902@users.noreply.github.com>");

    // Commit with GitHub noreply email (without ID+)
    fs::write(dir.join("x"), "c4").unwrap();
    commit_as(&dir, "c4", "Octo Cat <octocat@users.noreply.github.com>");

    // Commit with normal email to be mapped by .mailmap
    fs::write(dir.join("x"), "c5").unwrap();
    commit_as(&dir, "c5", "Old Name <mapped@e.com>");

    // Add .mailmap mapping Old Name to New Name
    fs::write(dir.join(".mailmap"), "New Name <mapped@e.com>\n").unwrap();

    // Another commit by Row0902 to test deduplication
    fs::write(dir.join("x"), "c6").unwrap();
    commit_as(&dir, "c6", "Row0902 <167712855+Row0902@users.noreply.github.com>");

    let authors_after = list_authors_since(&dir, Some("v1.0.0")).unwrap();
    assert_eq!(
        authors_after,
        vec![
            "Row0902".to_string(),
            "New Name".to_string(),
            "octocat".to_string(),
            "Alice".to_string(),
        ]
    );
}

#[test]
fn test_tag_name_and_prefix_domain_newtypes() {
    use std::str::FromStr;

    // Valid tag names
    let tag = TagName::parse("v1.2.3").unwrap();
    assert_eq!(tag.as_str(), "v1.2.3");
    assert_eq!(&*tag, "v1.2.3");
    assert_eq!(tag.as_ref(), "v1.2.3");
    assert_eq!(tag.to_string(), "v1.2.3");
    assert_eq!(TagName::from_str("release/v2.0.0").unwrap().as_str(), "release/v2.0.0");
    assert_eq!(TagName::try_from("v1.0.0".to_string()).unwrap().as_str(), "v1.0.0");

    // Invalid tag names
    assert!(TagName::parse("").is_err());
    assert!(TagName::parse("   ").is_err());
    assert!(TagName::parse("tag with spaces").is_err());
    assert!(TagName::parse("tag\twith\ttab").is_err());
    assert!(TagName::parse("tag\nwith\nnewline").is_err());
    assert!(TagName::parse("tag\x00null").is_err());
    assert!(TagName::parse("tag..name").is_err());
    assert!(TagName::parse("/starts/slash").is_err());
    assert!(TagName::parse("ends/slash/").is_err());
    assert!(TagName::parse("tag.lock").is_err());
    assert!(TagName::parse("tag@{upstream}").is_err());
    assert!(TagName::parse("tag~1").is_err());
    assert!(TagName::parse("tag^2").is_err());
    assert!(TagName::parse("tag:colon").is_err());
    assert!(TagName::parse("tag?question").is_err());
    assert!(TagName::parse("tag*star").is_err());
    assert!(TagName::parse("tag[bracket").is_err());
    assert!(TagName::parse("tag\\backslash").is_err());
    assert!(TagName::parse("@").is_err());
    assert!(TagName::parse("tag.").is_err());

    // TagPrefix formatting & methods
    let prefix_v = TagPrefix::new("v");
    assert_eq!(prefix_v.as_str(), "v");
    assert_eq!(&*prefix_v, "v");
    assert_eq!(prefix_v.as_ref(), "v");
    assert_eq!(prefix_v.to_string(), "v");

    let empty_prefix = TagPrefix::default();
    assert_eq!(empty_prefix.as_str(), "");

    let formatted = prefix_v.format_tag("1.2.3").unwrap();
    assert_eq!(formatted.as_str(), "v1.2.3");

    let rel_prefix = TagPrefix::new("release/");
    let rel_tag = rel_prefix.format_tag("1.0.0").unwrap();
    assert_eq!(rel_tag.as_str(), "release/1.0.0");

    // TagName::strip_prefix
    assert_eq!(formatted.strip_prefix(&prefix_v), Some("1.2.3"));
    assert_eq!(formatted.strip_prefix(&empty_prefix), Some("v1.2.3"));
    assert_eq!(formatted.strip_prefix(&rel_prefix), None);

    // TagName::normalize_version
    assert_eq!(formatted.normalize_version(&prefix_v), "1.2.3");
    assert_eq!(
        TagName::parse("v1.2.3").unwrap().normalize_version(&empty_prefix),
        "1.2.3"
    );
    assert_eq!(
        TagName::parse("V1.2.3").unwrap().normalize_version(&empty_prefix),
        "1.2.3"
    );
    assert_eq!(
        TagName::parse("1.2.3").unwrap().normalize_version(&empty_prefix),
        "1.2.3"
    );
    assert_eq!(rel_tag.normalize_version(&rel_prefix), "1.0.0");
    let rel_v_tag = rel_prefix.format_tag("v1.0.0").unwrap();
    assert_eq!(rel_v_tag.normalize_version(&rel_prefix), "1.0.0");

    // TagName::is_floating_major
    assert!(TagName::parse("v1").unwrap().is_floating_major(&prefix_v));
    assert!(TagName::parse("v10").unwrap().is_floating_major(&prefix_v));
    assert!(!TagName::parse("v1.0.0").unwrap().is_floating_major(&prefix_v));
    assert!(!TagName::parse("v1.2").unwrap().is_floating_major(&prefix_v));
    assert!(!TagName::parse("app-v1").unwrap().is_floating_major(&prefix_v));

    let app_prefix = TagPrefix::new("app-");
    assert!(TagName::parse("app-1").unwrap().is_floating_major(&app_prefix));
    assert!(!TagName::parse("app-1.0.0").unwrap().is_floating_major(&app_prefix));

    assert!(TagName::parse("v1").unwrap().is_floating_major(&empty_prefix));
    assert!(TagName::parse("V2").unwrap().is_floating_major(&empty_prefix));
    assert!(TagName::parse("1").unwrap().is_floating_major(&empty_prefix));
    assert!(!TagName::parse("1.0.0").unwrap().is_floating_major(&empty_prefix));
}

#[test]
fn test_is_floating_major_tag() {
    assert!(is_floating_major_tag("v1", Some("v")));
    assert!(is_floating_major_tag("v2", Some("v")));
    assert!(is_floating_major_tag("v10", Some("v")));
    assert!(!is_floating_major_tag("v1.0.0", Some("v")));
    assert!(!is_floating_major_tag("v1.2", Some("v")));
    assert!(!is_floating_major_tag("app-v1", Some("v")));

    // Custom prefix
    assert!(is_floating_major_tag("app-1", Some("app-")));
    assert!(!is_floating_major_tag("app-1.0.0", Some("app-")));
    assert!(!is_floating_major_tag("v1", Some("app-")));

    // Empty prefix or None
    assert!(is_floating_major_tag("v1", None));
    assert!(is_floating_major_tag("V2", None));
    assert!(is_floating_major_tag("1", None));
    assert!(!is_floating_major_tag("1.0.0", None));
    assert!(is_floating_major_tag("v1", Some("")));
    assert!(is_floating_major_tag("1", Some("")));
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn test_latest_tag_ignores_floating_tags() {
    let dir = tmp_repo();
    // Create initial tag v1.0.0
    git(&dir, &["tag", "v1.0.0"]);
    // Create floating tag v1 pointing to same commit
    git(&dir, &["tag", "v1"]);
    // latest_tag should resolve v1.0.0, not v1
    assert_eq!(latest_tag(&dir, Some("v")).unwrap(), Some("v1.0.0".to_string()));

    // Make another commit and tag v1.1.0
    fs::write(dir.join("x"), "update").unwrap();
    git(&dir, &["commit", "-am", "second", "-q"]);
    git(&dir, &["tag", "v1.1.0"]);
    // Update floating tag v1 to point to this new commit
    git(&dir, &["tag", "-f", "v1"]);

    // latest_tag should resolve v1.1.0, not v1
    assert_eq!(latest_tag(&dir, Some("v")).unwrap(), Some("v1.1.0".to_string()));

    // When only a floating tag exists and no semver tag
    let dir2 = tmp_repo();
    git(&dir2, &["tag", "v1"]);
    assert_eq!(latest_tag(&dir2, Some("v")).unwrap(), None);
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn test_update_floating_tag_and_push_tag_force() {
    let dir = tmp_repo();
    // dry run
    let cmd = update_floating_tag(&dir, "v1", "HEAD", true).unwrap().unwrap();
    assert_eq!(cmd, r#"git tag -f -a v1 -m "v1""#);

    // live run
    update_floating_tag(&dir, "v1", "HEAD", false).unwrap();
    assert!(tag_exists(&dir, "v1").unwrap());

    // push_tag_force dry run
    let push_cmd = push_tag_force(&dir, "v1", true).unwrap().unwrap();
    assert_eq!(push_cmd, "git push origin +refs/tags/v1:refs/tags/v1");
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn test_remote_tag_exists_handles_missing_remote_and_tags() {
    let dir = tmp_repo();
    // No remotes configured
    assert_eq!(remote_tag_exists(&dir, "origin", "v1.0.0").unwrap(), None);

    // Remote bare repo setup
    let remote = std::env::temp_dir().join(tmp_id("cutver-git-remote-tag"));
    let _ = fs::remove_dir_all(&remote);
    fs::create_dir_all(&remote).unwrap();
    git_stdout(&remote, &["init", "--bare", "-q"]);
    git(&dir, &["remote", "add", "origin", remote.to_str().unwrap()]);

    // Tag does not exist yet
    assert_eq!(remote_tag_exists(&dir, "origin", "v1.0.0").unwrap(), None);

    // Push lightweight tag to remote
    git(&dir, &["tag", "v1.0.0"]);
    git(&dir, &["push", "origin", "v1.0.0"]);
    let commit_hash = rev_parse(&dir, "v1.0.0").unwrap();

    // Delete tag locally to verify it detects it remotely even when absent locally
    git(&dir, &["tag", "-d", "v1.0.0"]);
    assert!(!tag_exists(&dir, "v1.0.0").unwrap());

    let remote_commit = remote_tag_exists(&dir, "origin", "v1.0.0").unwrap();
    assert_eq!(remote_commit, Some(commit_hash.clone()));

    // Also test annotated tag with peeling ^{}
    git(&dir, &["tag", "-a", "v2.0.0", "-m", "release v2.0.0"]);
    git(&dir, &["push", "origin", "v2.0.0"]);
    let v2_commit = rev_parse(&dir, "v2.0.0^{commit}").unwrap();
    git(&dir, &["tag", "-d", "v2.0.0"]);

    let remote_v2_commit = remote_tag_exists(&dir, "origin", "v2.0.0").unwrap();
    assert_eq!(remote_v2_commit, Some(v2_commit));

    let _ = fs::remove_dir_all(&remote);
}

#[test]
fn test_commit_sha_domain_newtype() {
    use std::str::FromStr;

    // Valid 40-character SHA-1
    let sha40 = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    let commit_sha40 = CommitSha::parse(sha40).unwrap();
    assert_eq!(commit_sha40.as_str(), sha40);
    assert_eq!(&*commit_sha40, sha40);
    assert_eq!(commit_sha40.as_ref(), sha40);
    assert_eq!(commit_sha40.to_string(), sha40);
    assert_eq!(commit_sha40.short(), "4b825dc");

    // Case normalization to lowercase
    let upper40 = "4B825DC642CB6EB9A060E54BF8D69288FBEE4904";
    let parsed_upper = CommitSha::parse(upper40).unwrap();
    assert_eq!(parsed_upper.as_str(), sha40);

    // Valid 64-character SHA-256
    let sha64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let commit_sha64 = CommitSha::parse(sha64).unwrap();
    assert_eq!(commit_sha64.as_str(), sha64);
    assert_eq!(commit_sha64.short(), "0123456");

    // FromStr and TryFrom
    assert_eq!(CommitSha::from_str(sha40).unwrap().as_str(), sha40);
    assert_eq!(CommitSha::try_from(sha40).unwrap().as_str(), sha40);
    assert_eq!(CommitSha::try_from(sha40.to_string()).unwrap().as_str(), sha40);

    // Invalid length
    assert!(CommitSha::parse("").is_err());
    assert!(CommitSha::parse("4b825dc").is_err());
    assert!(CommitSha::parse("a".repeat(39)).is_err());
    assert!(CommitSha::parse("a".repeat(41)).is_err());
    assert!(CommitSha::parse("a".repeat(63)).is_err());
    assert!(CommitSha::parse("a".repeat(65)).is_err());

    // Invalid characters
    let mut invalid_char = sha40.to_string();
    invalid_char.replace_range(0..1, "g");
    assert!(CommitSha::parse(&invalid_char).is_err());

    let mut space_char = sha40.to_string();
    space_char.replace_range(0..1, " ");
    assert!(CommitSha::parse(&space_char).is_err());

    // Interop with RawCommit
    let raw = RawCommit {
        hash: sha40.to_string(),
        short_hash: "4b825dc".to_string(),
        author_name: "Author".to_string(),
        author_email: "author@example.com".to_string(),
        message: "feat: something".to_string(),
    };
    assert_eq!(raw.commit_sha().unwrap().as_str(), sha40);

    let raw_invalid = RawCommit {
        hash: "invalid-hash".to_string(),
        short_hash: "invalid".to_string(),
        author_name: "Author".to_string(),
        author_email: "author@example.com".to_string(),
        message: "feat: something".to_string(),
    };
    assert!(raw_invalid.commit_sha().is_err());
}

// --- Path-filtered per-package commit selection (S4, S8; feature doc L7) -----------------

fn git_at(dir: &Path, args: &[&str]) {
    assert!(
        Command::new("git")
            .current_dir(dir)
            .args(args)
            .status()
            .unwrap()
            .success(),
        "git command failed: {args:?}"
    );
}

fn commit_files(dir: &Path, files: &[(&str, &str)], message: &str) {
    for (path, content) in files {
        let full = dir.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    git_at(dir, &["add", "-A"]);
    git_at(dir, &["commit", "-m", message, "-q"]);
}

/// Repository with declared packages `crates/a`, `crates/a/sub` (nested) and `crates/b`,
/// plus `crates/c` declared but never touched. Tag `v1.0.0` marks the start of the range.
fn package_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    super::init_test_repo(dir.path());
    commit_files(
        dir.path(),
        &[
            ("crates/a/Cargo.toml", "[package]\nname = \"a\"\n"),
            ("crates/a/src/lib.rs", "1"),
        ],
        "a1",
    );
    git_at(dir.path(), &["tag", "v1.0.0"]);
    commit_files(dir.path(), &[("crates/a/src/lib.rs", "2")], "a2");
    commit_files(
        dir.path(),
        &[
            ("crates/a/sub/Cargo.toml", "[package]\nname = \"sub\"\n"),
            ("crates/a/sub/src/lib.rs", "1"),
        ],
        "nested",
    );
    commit_files(
        dir.path(),
        &[
            ("crates/b/Cargo.toml", "[package]\nname = \"b\"\n"),
            ("crates/b/src/lib.rs", "1"),
        ],
        "b1",
    );
    commit_files(
        dir.path(),
        &[("crates/a/src/lib.rs", "3"), ("crates/b/src/lib.rs", "2")],
        "span",
    );
    commit_files(dir.path(), &[("docs/guide.md", "readme")], "unowned");
    dir
}

fn declared_paths() -> Vec<crate::config::ManifestPath> {
    [
        "crates/a/Cargo.toml",
        "crates/a/sub/Cargo.toml",
        "crates/b/Cargo.toml",
        "crates/c/Cargo.toml",
    ]
    .iter()
    .map(|p| crate::config::ManifestPath::parse(p).unwrap())
    .collect()
}

fn package_pairs<'a>(names: &[&'a str], paths: &'a [crate::config::ManifestPath]) -> Vec<(&'a str, &'a Path)> {
    names.iter().copied().zip(paths.iter().map(|p| p.as_path())).collect()
}

fn messages(commits: &[RawCommit]) -> Vec<String> {
    commits.iter().map(|c| c.message.clone()).collect()
}

/// S: one code path selects the release range. When the caller already holds it, the package
/// branch must derive the unowned remainder from that selection instead of querying git again, so
/// a caller that narrows or reorders the range is not silently overridden.
#[test]
fn commits_by_package_consumes_a_caller_supplied_range() {
    let dir = package_repo();
    let paths = declared_paths();
    let pairs = package_pairs(&["a"], &paths);

    let supplied = vec![RawCommit {
        hash: "0000000000000000000000000000000000000000".to_string(),
        short_hash: "0000000".to_string(),
        author_name: "Caller".to_string(),
        author_email: "caller@example.com".to_string(),
        message: "caller supplied".to_string(),
    }];
    let selection =
        super::log::commits_by_package_with_range(dir.path(), Some("v1.0.0"), "HEAD", &pairs, Some(&supplied)).unwrap();

    // The package selection is unchanged; only the remainder comes from the caller's slice.
    let queried = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();
    assert_eq!(
        messages(&selection.packages[0].commits),
        messages(&queried.packages[0].commits)
    );
    assert_eq!(messages(&selection.unowned), vec!["caller supplied"]);

    // Without a supplied range the remainder is queried, exactly as before.
    assert_eq!(messages(&queried.unowned), vec!["unowned", "b1"]);
}

#[test]
fn commits_by_package_splits_nested_and_sibling_commits() {
    let dir = package_repo();
    let paths = declared_paths();
    let pairs = package_pairs(&["a", "sub", "b", "c"], &paths);

    let selection = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();

    // One entry per declared package, in declaration order (S5), including the empty one.
    let names: Vec<&str> = selection.packages.iter().map(|p| p.package.as_str()).collect();
    assert_eq!(names, vec!["a", "sub", "b", "c"]);

    // Newest-first tag range; the nested commit never leaks into its ancestor (S4/L7).
    assert_eq!(messages(&selection.packages[0].commits), vec!["span", "a2"]);
    assert_eq!(messages(&selection.packages[1].commits), vec!["nested"]);
    // A sibling-spanning commit lands once in each owning package, never twice in one.
    assert_eq!(messages(&selection.packages[2].commits), vec!["span", "b1"]);
    // A declared package with no commits is an empty slice, not an absent entry.
    assert!(selection.packages[3].commits.is_empty());
    // Nothing is dropped: the commit touching no declared path is the unowned remainder (S7).
    assert_eq!(messages(&selection.unowned), vec!["unowned"]);
}

#[test]
fn commits_by_package_preserves_tag_range_semantics() {
    let dir = package_repo();
    let paths = declared_paths();
    let pairs = package_pairs(&["a", "sub", "b", "c"], &paths);

    // With no from-tag the whole history is walked, so the pre-tag commit is included.
    let all = super::log::commits_by_package(dir.path(), None, "HEAD", &pairs).unwrap();
    assert_eq!(messages(&all.packages[0].commits), vec!["span", "a2", "a1"]);

    // A from-tag excludes history reachable from it, exactly like `raw_commits_between`.
    let ranged = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();
    assert_eq!(messages(&ranged.packages[0].commits), vec!["span", "a2"]);

    // An explicit to-ref is honoured the same way.
    let at_tag = super::log::commits_by_package(dir.path(), None, "v1.0.0", &pairs).unwrap();
    assert_eq!(messages(&at_tag.packages[0].commits), vec!["a1"]);
    assert!(at_tag.unowned.is_empty());
}

#[test]
fn commits_by_package_accepts_absolute_declared_paths() {
    let dir = package_repo();
    let relative = declared_paths();
    let absolute: Vec<crate::config::ManifestPath> = relative
        .iter()
        .map(|p| crate::config::ManifestPath::parse(dir.path().join(p.as_str()).to_string_lossy()).unwrap())
        .collect();

    let from_relative = super::log::commits_by_package(
        dir.path(),
        Some("v1.0.0"),
        "HEAD",
        &package_pairs(&["a", "sub", "b", "c"], &relative),
    )
    .unwrap();
    let from_absolute = super::log::commits_by_package(
        dir.path(),
        Some("v1.0.0"),
        "HEAD",
        &package_pairs(&["a", "sub", "b", "c"], &absolute),
    )
    .unwrap();

    // Pathspecs are repo-relative either way: an absolute declared path yields the same sections.
    assert_eq!(from_relative, from_absolute);
    assert_eq!(messages(&from_absolute.packages[0].commits), vec!["span", "a2"]);
}

/// Regression: the repository root was canonicalized while the declared path fell back to its raw
/// spelling whenever canonicalization failed (a declared-but-missing manifest under a symlinked
/// temp root, exactly macOS `/var` -> `/private/var`), so the prefix comparison wrongly reported
/// the declared path as outside the repository.
#[test]
#[cfg(unix)]
fn commits_by_package_accepts_declared_paths_through_a_symlink() {
    let real = package_repo();
    let links = tempfile::tempdir().unwrap();
    let linked = links.path().join("repo");
    std::os::unix::fs::symlink(real.path(), &linked).unwrap();

    let relative = declared_paths();
    let through_link: Vec<crate::config::ManifestPath> = relative
        .iter()
        .map(|p| crate::config::ManifestPath::parse(linked.join(p.as_str()).to_string_lossy()).unwrap())
        .collect();

    let names = ["a", "sub", "b", "c"];
    let real_selection =
        super::log::commits_by_package(real.path(), Some("v1.0.0"), "HEAD", &package_pairs(&names, &relative)).unwrap();
    // The declared paths are spelled through the symlink, including `crates/c` whose manifest does
    // not exist in the checkout, while the repository is passed in its real spelling.
    let linked_selection = super::log::commits_by_package(
        real.path(),
        Some("v1.0.0"),
        "HEAD",
        &package_pairs(&names, &through_link),
    )
    .unwrap();

    assert_eq!(linked_selection, real_selection);
    assert_eq!(messages(&linked_selection.packages[0].commits), vec!["span", "a2"]);
    assert_eq!(messages(&linked_selection.unowned), vec!["unowned"]);
}

#[test]
fn commits_by_package_root_declaration_owns_the_remainder() {
    let dir = package_repo();
    let root = crate::config::ManifestPath::parse("Cargo.toml").unwrap();
    let paths = declared_paths();
    let mut pairs = vec![("root", root.as_path())];
    pairs.extend(package_pairs(&["a", "sub", "b", "c"], &paths));

    let selection = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();

    // The root package owns everything except the nested declared subtrees (longest path wins).
    assert_eq!(messages(&selection.packages[0].commits), vec!["unowned"]);
    assert_eq!(messages(&selection.packages[1].commits), vec!["span", "a2"]);
    assert_eq!(messages(&selection.packages[2].commits), vec!["nested"]);
    assert_eq!(messages(&selection.packages[3].commits), vec!["span", "b1"]);
    // A root declaration leaves no unowned remainder (S7).
    assert!(selection.unowned.is_empty());
}

/// Repository whose mainline advances on an unowned path while a feature branch touches the
/// declared package path: the merge therefore differs from its first parent only for the package,
/// which is exactly the shape git's default history simplification prunes from a path-limited log.
fn merge_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    super::init_test_repo(dir.path());
    commit_files(
        dir.path(),
        &[
            ("crates/a/Cargo.toml", "[package]\nname = \"a\"\n"),
            ("crates/a/src/lib.rs", "1"),
        ],
        "base",
    );
    git_at(dir.path(), &["tag", "v1.0.0"]);
    let mainline = current_branch(dir.path()).unwrap();
    commit_files(dir.path(), &[("docs/guide.md", "readme")], "unowned");
    git_at(dir.path(), &["checkout", "-q", "-b", "feature", "v1.0.0"]);
    commit_files(dir.path(), &[("crates/a/src/lib.rs", "2")], "feature work");
    git_at(dir.path(), &["checkout", "-q", &mainline]);
    git_at(dir.path(), &["merge", "--no-ff", "-m", "merge feature", "feature"]);
    dir
}

#[test]
fn commits_by_package_keeps_a_merge_commit_that_touches_a_declared_path() {
    let dir = merge_repo();
    let paths = [crate::config::ManifestPath::parse("crates/a/Cargo.toml").unwrap()];
    let pairs = package_pairs(&["a"], &paths);

    let selection = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();

    // The merge carried the package change into the mainline, so it appears in that package once,
    // ahead of the branch commit it merged (R3-001).
    assert_eq!(
        messages(&selection.packages[0].commits),
        vec!["merge feature", "feature work"]
    );
    let merged = selection.packages[0]
        .commits
        .iter()
        .filter(|c| c.message == "merge feature")
        .count();
    assert_eq!(merged, 1);
}

/// Repository with one declared package `crates/a` and a single commit in range that changes a
/// file under that package **and** a file outside every declared path.
fn mixed_commit_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    super::init_test_repo(dir.path());
    commit_files(
        dir.path(),
        &[
            ("crates/a/Cargo.toml", "[package]\nname = \"a\"\n"),
            ("crates/a/src/lib.rs", "1"),
        ],
        "base",
    );
    git_at(dir.path(), &["tag", "v1.0.0"]);
    commit_files(
        dir.path(),
        &[("crates/a/src/lib.rs", "2"), ("docs/guide.md", "readme")],
        "mixed",
    );
    dir
}

#[test]
fn commits_by_package_places_a_mixed_commit_only_in_its_package() {
    let dir = mixed_commit_repo();
    let paths = [crate::config::ManifestPath::parse("crates/a/Cargo.toml").unwrap()];
    let pairs = package_pairs(&["a"], &paths);

    let selection = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();

    // The package owns at least one of the commit's files, so the commit is placed there (S4).
    assert_eq!(messages(&selection.packages[0].commits), vec!["mixed"]);
    // "Unowned" means "returned by no declared package", so the commit must not appear twice.
    assert!(
        selection.unowned.is_empty(),
        "unowned = {:?}",
        messages(&selection.unowned)
    );
    // Exactly once across the whole selection, under the package section only.
    let total = selection
        .packages
        .iter()
        .flat_map(|p| p.commits.iter())
        .chain(selection.unowned.iter())
        .filter(|c| c.message == "mixed")
        .count();
    assert_eq!(total, 1);
}

/// Repository with a declared package `pkg[1]`, whose directory name carries a glob character,
/// beside the sibling `pkg1` that the same bare argument also pattern-matches.
fn glob_name_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    super::init_test_repo(dir.path());
    commit_files(
        dir.path(),
        &[("pkg[1]/Cargo.toml", "[package]\n"), ("pkg1/Cargo.toml", "[package]\n")],
        "base",
    );
    git_at(dir.path(), &["tag", "v1.0.0"]);
    commit_files(dir.path(), &[("pkg[1]/src/lib.rs", "1")], "glob own");
    commit_files(dir.path(), &[("pkg1/src/lib.rs", "1")], "glob sibling");
    dir
}

#[test]
fn commits_by_package_anchors_a_glob_directory_literally() {
    let dir = glob_name_repo();
    let paths = [
        crate::config::ManifestPath::parse("pkg[1]/Cargo.toml").unwrap(),
        crate::config::ManifestPath::parse("pkg1/Cargo.toml").unwrap(),
    ];
    let pairs = package_pairs(&["glob", "sibling"], &paths);

    let selection = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();

    // S12: `pkg[1]` reaches git literally, so it owns only its own commit...
    assert_eq!(messages(&selection.packages[0].commits), vec!["glob own"]);
    // ...and never receives the sibling's.
    assert_eq!(messages(&selection.packages[1].commits), vec!["glob sibling"]);
}

#[test]
fn anchored_pathspec_keeps_metacharacters_literal() {
    use super::log::AnchoredPathspec;

    let nested = AnchoredPathspec::parse("crates/a").unwrap();
    assert_eq!(nested.selector(), ":(top,literal)crates/a");
    assert_eq!(nested.exclusion(), ":(exclude,top,literal)crates/a");

    // The root is the empty pattern after the magic prefix: the whole tree, changing paths only.
    assert_eq!(AnchoredPathspec::parse("").unwrap().selector(), ":(top,literal)");
    assert_eq!(
        AnchoredPathspec::parse("./").unwrap(),
        AnchoredPathspec::parse("").unwrap()
    );

    // Nesting compares whole components, so a sibling name sharing a prefix is not nested.
    let child = AnchoredPathspec::parse("crates/a/sub").unwrap();
    let sibling = AnchoredPathspec::parse("crates/ab").unwrap();
    assert!(nested.is_strictly_nested(&child));
    assert!(!nested.is_strictly_nested(&sibling));
    assert!(!child.is_strictly_nested(&nested));

    // A directory that escapes the repository is rejected at construction, never queried.
    assert!(AnchoredPathspec::parse("../outside").is_err());
    assert!(AnchoredPathspec::parse("crates/../../outside").is_err());
}

/// Repository with a declared package `:pkg`, whose directory name starts with git's pathspec
/// magic character, beside the sibling `pkg`.
fn magic_name_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    super::init_test_repo(dir.path());
    commit_files(
        dir.path(),
        &[(":pkg/Cargo.toml", "[package]\n"), ("pkg/Cargo.toml", "[package]\n")],
        "base",
    );
    git_at(dir.path(), &["tag", "v1.0.0"]);
    commit_files(dir.path(), &[(":pkg/src/lib.rs", "1")], "magic own");
    commit_files(dir.path(), &[("pkg/src/lib.rs", "1")], "plain own");
    dir
}

#[test]
#[cfg_attr(not(unix), ignore)]
fn commits_by_package_anchors_a_magic_directory_literally() {
    let dir = magic_name_repo();
    let paths = [
        crate::config::ManifestPath::parse(":pkg/Cargo.toml").unwrap(),
        crate::config::ManifestPath::parse("pkg/Cargo.toml").unwrap(),
    ];
    let pairs = package_pairs(&["magic", "plain"], &paths);

    let selection = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();

    // S12: a leading `:` is pathspec magic, so a bare `:pkg` argument selects nothing at all;
    // anchored literally the package owns exactly its own commit...
    assert_eq!(messages(&selection.packages[0].commits), vec!["magic own"]);
    // ...and nothing from the sibling package.
    assert_eq!(messages(&selection.packages[1].commits), vec!["plain own"]);
}

/// Repository with a root-level declared package, a nested package, and one commit in the range
/// that changes no path at all: the release-trigger commit an empty-tree commit produces.
fn root_and_pathless_commit_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    super::init_test_repo(dir.path());
    commit_files(
        dir.path(),
        &[("Cargo.toml", "[workspace]\n"), ("crates/a/Cargo.toml", "[package]\n")],
        "base",
    );
    git_at(dir.path(), &["tag", "v1.0.0"]);
    commit_files(dir.path(), &[("crates/a/src/lib.rs", "1")], "a work");
    git_at(dir.path(), &["commit", "--allow-empty", "-q", "-m", "release chore"]);
    dir
}

#[test]
fn commits_by_package_keeps_a_pathless_commit_with_a_root_package_declared() {
    let dir = root_and_pathless_commit_repo();
    let paths = [
        crate::config::ManifestPath::parse("Cargo.toml").unwrap(),
        crate::config::ManifestPath::parse("crates/a/Cargo.toml").unwrap(),
    ];
    let pairs = package_pairs(&["root", "a"], &paths);

    let selection = super::log::commits_by_package(dir.path(), Some("v1.0.0"), "HEAD", &pairs).unwrap();

    // The root package owns every path outside the nested declaration, and has no commit of its
    // own in this range: its section stays empty (S6).
    assert!(selection.packages[0].commits.is_empty());
    assert_eq!(messages(&selection.packages[1].commits), vec!["a work"]);
    // S13: no path-limited query can return a commit that changes no path, and no package claims
    // it, so the always-derived remainder is the only place it can survive.
    assert_eq!(messages(&selection.unowned), vec!["release chore"]);
}

#[test]
fn commits_by_package_surfaces_a_failing_log_query() {
    let dir = package_repo();
    let paths = declared_paths();
    let pairs = package_pairs(&["a"], &paths);

    // An unreadable `to_ref` fails every `git log` of the selection. Without a from-tag the legacy
    // helper answers with an empty list, which would render as an empty section instead of an
    // error (S15, Contract Pillar III.4).
    let error = super::log::commits_by_package(dir.path(), None, "no-such-ref", &pairs).unwrap_err();

    assert!(matches!(error, Error::Status { .. }), "unexpected error: {error}");
    assert!(
        error.to_string().contains("no-such-ref"),
        "the error must name the failing range for the user: {error}"
    );
}

#[test]
fn raw_commits_between_keeps_its_unfiltered_contract() {
    let dir = package_repo();

    // PRESERVE: the shared range/parse helpers keep `raw_commits_between` path-unfiltered, so every
    // commit in the range appears regardless of which declared directory it lives under.
    let raw = super::log::raw_commits_between(dir.path(), Some("v1.0.0"), "HEAD").unwrap();
    assert_eq!(messages(&raw), vec!["unowned", "span", "b1", "nested", "a2"]);
    assert_eq!(
        super::log::commits_between(dir.path(), Some("v1.0.0"), "HEAD").unwrap(),
        vec!["unowned", "span", "b1", "nested", "a2"]
    );

    // PRESERVE: an explicit to-ref with no from-tag still walks only that ref's reachable history.
    let at_tag = super::log::raw_commits_between(dir.path(), None, "v1.0.0").unwrap();
    assert_eq!(messages(&at_tag), vec!["a1"]);
}

/// #262: an unreachable remote is a typed failure, never "no tag on the remote".
#[test]
fn remote_tag_lookup_fails_closed_when_the_remote_is_unreachable() {
    let dir = tmp_repo();
    let missing = std::env::temp_dir().join(tmp_id("cutver-missing-remote"));
    let _ = fs::remove_dir_all(&missing);
    git(&dir, &["remote", "add", "origin", missing.to_str().unwrap()]);

    let err = remote_tag_exists(&dir, "origin", "v1.0.0").expect_err("an unreachable remote must not answer 'no tag'");

    assert_eq!(err.remote, "origin", "the error must name the remote");
    assert!(
        err.detail.contains("does not appear to be a git repository"),
        "the error must quote git's stderr: {}",
        err.detail
    );
}

/// #262: no remote configured stays a legitimate `Ok(None)`, cross-platform.
#[test]
fn remote_tag_lookup_answers_absent_without_a_remote() {
    let dir = tmp_repo();
    assert_eq!(remote_tag_exists(&dir, "origin", "v1.0.0").unwrap(), None);
}
