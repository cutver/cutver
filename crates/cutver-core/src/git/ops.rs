use super::status::{current_branch, rev_parse};
use super::tags::tag_exists;
use super::types::{Error, TagName, TagPrefix};
use std::path::Path;
use std::process::Output;

pub fn stage(repo: impl AsRef<Path>, paths: &[String], dry_run: bool) -> Result<Option<String>, Error> {
    if paths.is_empty() {
        return Ok(None);
    }
    let mut args = vec!["add".to_string()];
    args.extend(paths.iter().cloned());
    if dry_run {
        return Ok(Some(format!("git add {}", paths.join(" "))));
    }
    let mut cmd = crate::ports::process::build_command("git");
    cmd.current_dir(&repo).args(&args);
    crate::proc::apply_child_stdio(&mut cmd);
    let status = cmd.status().map_err(|e| Error::Command {
        command: args.join(" "),
        source: e,
    })?;
    if status.success() {
        Ok(None)
    } else {
        Err(Error::Status {
            command: args.join(" "),
            status,
        })
    }
}

pub fn commit(repo: impl AsRef<Path>, message: &str, dry_run: bool) -> Result<Option<String>, Error> {
    commit_ext(repo, message, dry_run, false)
}

pub fn commit_ext(
    repo: impl AsRef<Path>,
    message: &str,
    dry_run: bool,
    allow_empty: bool,
) -> Result<Option<String>, Error> {
    if dry_run {
        let flag = if allow_empty { " --allow-empty" } else { "" };
        return Ok(Some(format!(r#"git commit{flag} -m "{}""#, message)));
    }
    let mut args = vec!["commit"];
    if allow_empty {
        args.push("--allow-empty");
    }
    args.extend(["-m", message]);

    let mut cmd = crate::ports::process::build_command("git");
    cmd.current_dir(&repo).args(&args);
    crate::proc::apply_child_stdio(&mut cmd);
    let status = cmd.status().map_err(|e| Error::Command {
        command: args.join(" "),
        source: e,
    })?;
    if status.success() {
        Ok(None)
    } else {
        Err(Error::Status {
            command: args.join(" "),
            status,
        })
    }
}

pub fn tag(repo: impl AsRef<Path>, tag_name: &str, version: &str, dry_run: bool) -> Result<Option<String>, Error> {
    let msg = format!("Release {version}");
    if dry_run {
        return Ok(Some(format!(r#"git tag -a {tag_name} -m "{msg}""#)));
    }
    if tag_exists(&repo, tag_name)? {
        let tag_commit = rev_parse(&repo, &format!("{tag_name}^{{commit}}"))?;
        let head = rev_parse(&repo, "HEAD")?;
        if tag_commit == head {
            return Ok(Some(format!("skipped (already points at HEAD): {tag_name}")));
        }
        return Err(Error::Guard {
            detail: format!("tag '{tag_name}' already exists at {tag_commit}, not HEAD ({head})"),
        });
    }
    let mut cmd = crate::ports::process::build_command("git");
    cmd.current_dir(&repo).args(["tag", "-a", tag_name, "-m", &msg]);
    crate::proc::apply_child_stdio(&mut cmd);
    let status = cmd.status().map_err(|e| Error::Command {
        command: "tag".into(),
        source: e,
    })?;
    if status.success() {
        Ok(None)
    } else {
        Err(Error::Status {
            command: "tag".into(),
            status,
        })
    }
}

pub fn push(repo: impl AsRef<Path>, branch: Option<&str>, dry_run: bool) -> Result<Option<String>, Error> {
    let repo = repo.as_ref();
    // A push must name the branch it sends. There is no safe fallback: `HEAD` is not a branch
    // ref, so git rejects it with 'fatal: You are not currently on a branch' after the local
    // commit and tag already exist (#263).
    let branch = match branch {
        Some(branch) => branch.to_string(),
        None => current_branch(repo).map_err(|source| Error::PushBranchUnresolved {
            reason: source.to_string(),
            where_: BRANCH_PUSH_WHERE.to_string(),
        })?,
    };
    run_push(
        repo,
        &branch_push_args(&branch),
        &format!("refs/heads/{branch}"),
        BRANCH_PUSH_WHERE,
        BRANCH_PUSH_FIX,
        dry_run,
    )
}

pub fn push_tag(repo: impl AsRef<Path>, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error> {
    run_push(
        repo.as_ref(),
        &tag_push_args(tag_name),
        &format!("refs/tags/{tag_name}"),
        TAG_PUSH_WHERE,
        TAG_PUSH_FIX,
        dry_run,
    )
}

pub fn push_tag_force(repo: impl AsRef<Path>, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error> {
    run_push(
        repo.as_ref(),
        &tag_force_push_args(tag_name),
        &format!("+refs/tags/{tag_name}:refs/tags/{tag_name}"),
        FLOATING_PUSH_WHERE,
        FLOATING_PUSH_FIX,
        dry_run,
    )
}

// Publishing sends three pushes in dependency order, so each failure names the step it stopped at
// and what the remote already holds.
const BRANCH_PUSH_WHERE: &str = "publish push, step 1 of 3 (branch)";
const TAG_PUSH_WHERE: &str = "publish push, step 2 of 3 (release tag)";
const FLOATING_PUSH_WHERE: &str = "publish push, step 3 of 3 (floating major tag)";

const BRANCH_PUSH_FIX: &str = "nothing was published and the floating major tag did not move; resolve the branch push (ruleset, permissions, or a diverging remote) and re-run.";

const TAG_PUSH_FIX: &str = "the branch is already published; once tag creation is allowed, push the release tag on its own — the floating major tag did not move and no publish command ran.";

const FLOATING_PUSH_FIX: &str = "the branch and release tag are already published; move the floating major tag by hand once the force push is allowed.";

/// The exact `git push` argv for one branch ref.
///
/// No `--tags`: a push sends exactly the refs it names, so a rejected tag can never take a branch
/// update down with it. No `+`: a branch update is never forced.
pub(crate) fn branch_push_args(branch: &str) -> Vec<String> {
    vec!["push".to_string(), "origin".to_string(), format!("refs/heads/{branch}")]
}

/// The exact `git push` argv for one release tag. Names that tag and nothing else.
pub(crate) fn tag_push_args(tag_name: &str) -> Vec<String> {
    vec![
        "push".to_string(),
        "origin".to_string(),
        format!("refs/tags/{tag_name}"),
    ]
}

/// The force refspec, reachable only from the floating-major-tag path and only after the release
/// push succeeded (Pillar II.2).
pub(crate) fn tag_force_push_args(tag_name: &str) -> Vec<String> {
    vec![
        "push".to_string(),
        "origin".to_string(),
        format!("+refs/tags/{tag_name}:refs/tags/{tag_name}"),
    ]
}

/// Runs one push. A dry run reports the command without sending anything.
///
/// A live push captures both streams instead of inheriting them the way `status()` does, because
/// the refusal that matters is the remote's: a rejected receive-pack writes
/// `! [remote rejected] v1 -> v1 (failed)` on stderr, and discarding it left the detail saying only
/// that the command exited (#490). This is the capture `remote_tag_exists` already uses for
/// `ls-remote`, so the server's own words reach the error, its remedy and the `--json` envelope.
fn run_push(
    repo: &Path,
    argv: &[String],
    refspec: &str,
    where_: &str,
    fix: &str,
    dry_run: bool,
) -> Result<Option<String>, Error> {
    let command = format!("git {}", argv.join(" "));
    if dry_run {
        return Ok(Some(command));
    }
    let output = crate::ports::process::build_command("git")
        .current_dir(repo)
        .args(argv)
        .output()
        .map_err(|source| Error::PushRef {
            refspec: refspec.to_string(),
            detail: format!("the git process could not be started: {source}"),
            where_: where_.to_string(),
            fix: fix.to_string(),
        })?;
    if output.status.success() {
        // An accepted push reports no detail: the capture ran, and nothing it holds reaches the
        // success path.
        return Ok(None);
    }
    Err(Error::PushRef {
        refspec: refspec.to_string(),
        detail: push_refusal_detail(&command, &output),
        where_: where_.to_string(),
        fix: fix.to_string(),
    })
}

/// The longest stderr excerpt a refusal quotes, in characters. A receive-pack refusal measured at
/// 1.1 KB (the branch a non-bare remote has checked out, with git's whole explanation of it), so the
/// cap keeps a real refusal whole and only bounds a transport that repeats itself. An excerpt that
/// reaches it ends in `…`, so a truncated quote never reads as the whole answer.
const STDERR_QUOTE_LIMIT: usize = 1200;

/// The detail one refused push reports: the command, its status, and git's own stderr.
///
/// stderr is folded onto **one** line — each line trimmed, blank lines dropped, the rest joined
/// with ` | ` — because the detail is one field of a message that already carries `Where:` and
/// `Fix:` lines, and a multi-line server answer would push the remedy out of shape.
fn push_refusal_detail(command: &str, output: &Output) -> String {
    let quoted = quoted_stderr(&output.stderr);
    if quoted.is_empty() {
        format!("`{command}` exited with {}", output.status)
    } else {
        format!("`{command}` exited with {}: {quoted}", output.status)
    }
}

/// One bounded line of git's stderr, or an empty string when it said nothing.
fn quoted_stderr(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let folded = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" | ");
    if folded.chars().count() <= STDERR_QUOTE_LIMIT {
        return folded;
    }
    let kept: String = folded.chars().take(STDERR_QUOTE_LIMIT).collect();
    format!("{kept}…")
}

pub fn update_floating_tag(
    repo: impl AsRef<Path>,
    tag_name: &str,
    target_commit: &str,
    dry_run: bool,
) -> Result<Option<String>, Error> {
    if dry_run {
        return Ok(Some(format!(r#"git tag -f -a {tag_name} -m "{tag_name}""#)));
    }
    let mut cmd = crate::ports::process::build_command("git");
    cmd.current_dir(&repo)
        .args(["tag", "-f", "-a", tag_name, target_commit, "-m", tag_name]);
    crate::proc::apply_child_stdio(&mut cmd);
    let status = cmd.status().map_err(|e| Error::Command {
        command: format!("git tag -f -a {tag_name} {target_commit} -m {tag_name}"),
        source: e,
    })?;
    if status.success() {
        Ok(None)
    } else {
        Err(Error::Status {
            command: format!("git tag -f -a {tag_name} {target_commit} -m {tag_name}"),
            status,
        })
    }
}

pub fn is_floating_major_tag(tag: &str, prefix: Option<&str>) -> bool {
    let p = TagPrefix::new(prefix.unwrap_or_default());
    if let Ok(tag_name) = TagName::parse(tag) {
        tag_name.is_floating_major(&p)
    } else {
        false
    }
}

pub fn commit_message(template: &str, version: &str) -> String {
    template.replace("{version}", version)
}
