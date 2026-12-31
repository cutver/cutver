//! `cutver release status|commits|rollback`: read-only status/commits and local-only rollback (ADR-0023).

use serde::Serialize;

use crate::bump::doctor_full;
use crate::cli::machine::FailureCode;
use crate::config::Config;
use crate::contract::Versioned;
use crate::conventional::ConventionalCommit;
use crate::git;

use super::dispatch::print_error;

#[derive(Serialize)]
struct StatusDoc {
    version: String,
    branch: String,
    clean: bool,
    latest_tag: Option<String>,
    commits_since_tag: usize,
    required_gates: Vec<String>,
}

#[derive(Serialize)]
struct CommitDoc {
    hash: String,
    short_hash: String,
    author: String,
    kind: Option<String>,
    scope: Option<String>,
    breaking: bool,
    description: String,
}

#[derive(Serialize)]
struct CommitsDoc {
    from: Option<String>,
    to: String,
    commits: Vec<CommitDoc>,
}

#[derive(Serialize)]
struct RollbackDoc {
    dry_run: bool,
    tag_deleted: Option<String>,
    reset_from: String,
    reset_to: String,
}

pub fn run_release_status(config: &Config, json: bool) -> i32 {
    let diagnosis = match doctor_full(config) {
        Ok(d) => d,
        Err(err) => {
            print_error(FailureCode::Report, err);
            return 1;
        }
    };
    let branch = git::current_branch(&config.root_dir).unwrap_or_else(|_| "detached".to_string());
    let clean = git::status_files(&config.root_dir)
        .map(|f| f.is_empty())
        .unwrap_or(false);
    let latest_tag = git::latest_tag(&config.root_dir, Some(&config.git.tag_prefix))
        .ok()
        .flatten();
    let commits_since_tag = git::raw_commits_between(&config.root_dir, latest_tag.as_deref(), "HEAD")
        .map(|c| c.len())
        .unwrap_or(0);
    let required_gates: Vec<String> = config.gates.require.iter().map(ToString::to_string).collect();
    let doc = StatusDoc {
        version: diagnosis.source_version.to_string(),
        branch,
        clean,
        latest_tag,
        commits_since_tag,
        required_gates,
    };
    if json {
        return print_json(FailureCode::Report, doc);
    }
    let tag_label = doc.latest_tag.as_deref().unwrap_or("none");
    println!(
        "version={} branch={} clean={} latest_tag={} commits_since_tag={}",
        doc.version, doc.branch, doc.clean, tag_label, doc.commits_since_tag
    );
    0
}

pub fn run_release_commits(config: &Config, from: Option<String>, to: Option<String>, json: bool) -> i32 {
    let to_ref = to.unwrap_or_else(|| "HEAD".to_string());
    let from_ref = match from {
        Some(value) => Some(value),
        None => match git::latest_tag(&config.root_dir, Some(&config.git.tag_prefix)) {
            Ok(tag) => tag,
            Err(err) => {
                print_error(FailureCode::Report, err);
                return 1;
            }
        },
    };
    let raw = match git::raw_commits_between(&config.root_dir, from_ref.as_deref(), &to_ref) {
        Ok(list) => list,
        Err(err) => {
            print_error(FailureCode::Report, err);
            return 1;
        }
    };
    let commits: Vec<CommitDoc> = raw
        .into_iter()
        .map(|commit| {
            let parsed = ConventionalCommit::parse(&commit.message);
            let subject = commit.message.lines().next().unwrap_or("").trim().to_string();
            CommitDoc {
                hash: commit.hash,
                short_hash: commit.short_hash,
                author: git::resolve_author(&commit.author_name, &commit.author_email),
                kind: parsed.as_ref().map(|p| p.commit_type.clone()),
                scope: parsed.as_ref().and_then(|p| p.scope.clone()),
                breaking: parsed.as_ref().is_some_and(|p| p.is_breaking),
                description: parsed.map(|p| p.description).unwrap_or(subject),
            }
        })
        .collect();
    if json {
        return print_json(
            FailureCode::Report,
            CommitsDoc {
                from: from_ref,
                to: to_ref,
                commits,
            },
        );
    }
    for commit in &commits {
        let kind = commit.kind.as_deref().unwrap_or("other");
        println!(
            "{} [{}] {} ({})",
            commit.short_hash, kind, commit.description, commit.author
        );
    }
    0
}

/// Local-only rollback (Pillar II.2): refuses if working tree is dirty, HEAD reached any remote
/// tracking branch, or the target tag exists on `origin`.
pub fn run_release_rollback(config: &Config, requested_tag: Option<String>, dry_run: bool, json: bool) -> i32 {
    if let Err(err) = ensure_local_only_rollback(config, requested_tag.as_deref()) {
        print_error(FailureCode::Bump, err);
        return 1;
    }
    let head = match git::rev_parse(&config.root_dir, "HEAD") {
        Ok(sha) => sha,
        Err(err) => {
            print_error(FailureCode::Bump, err);
            return 1;
        }
    };
    let parent = match git::rev_parse(&config.root_dir, "HEAD~1") {
        Ok(sha) => sha,
        Err(err) => {
            print_error(FailureCode::Bump, format!("cannot rollback root commit: {err}"));
            return 1;
        }
    };
    let tag_to_delete = requested_tag.or_else(|| find_local_tag_at_head(config, &head));
    if !dry_run && let Err(err) = execute_local_rollback(config, tag_to_delete.as_deref()) {
        print_error(FailureCode::Bump, err);
        return 1;
    }
    let doc = RollbackDoc {
        dry_run,
        tag_deleted: tag_to_delete,
        reset_from: head,
        reset_to: parent,
    };
    if json {
        return print_json(FailureCode::Bump, doc);
    }
    let verb = if dry_run { "would rollback" } else { "rolled back" };
    println!(
        "{verb} HEAD {} -> {}",
        &doc.reset_from[..7.min(doc.reset_from.len())],
        &doc.reset_to[..7.min(doc.reset_to.len())]
    );
    if let Some(tag) = &doc.tag_deleted {
        let tag_verb = if dry_run {
            "would delete local tag"
        } else {
            "deleted local tag"
        };
        println!("{tag_verb} '{tag}'");
    }
    0
}

fn ensure_local_only_rollback(config: &Config, requested_tag: Option<&str>) -> Result<(), String> {
    git::require_clean_tree(&config.root_dir, true).map_err(|e| e.to_string())?;
    let output = git::run_git(&config.root_dir, &["branch", "-r", "--contains", "HEAD"]).map_err(|e| e.to_string())?;
    let branches = git::stdout_text(output, "branch -r --contains HEAD").map_err(|e| e.to_string())?;
    if !branches.trim().is_empty() {
        return Err(format!(
            "refusing rollback: HEAD is already published on remote branch(es): {}",
            branches.lines().map(str::trim).collect::<Vec<_>>().join(", ")
        ));
    }
    if let Some(tag) = requested_tag
        && let Some(remote_sha) = git::remote_tag_exists(&config.root_dir, "origin", tag).map_err(|e| e.to_string())?
    {
        return Err(format!(
            "refusing rollback: tag '{tag}' already exists on origin at {remote_sha}"
        ));
    }
    Ok(())
}

fn find_local_tag_at_head(config: &Config, head: &str) -> Option<String> {
    let output = git::run_git(&config.root_dir, &["tag", "--points-at", "HEAD"]).ok()?;
    let text = git::stdout_text(output, "tag --points-at HEAD").ok()?;
    let tag = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    if git::remote_tag_exists(&config.root_dir, "origin", tag)
        .ok()
        .flatten()
        .is_some()
    {
        return None;
    }
    let _ = head;
    Some(tag.to_string())
}

fn execute_local_rollback(config: &Config, tag: Option<&str>) -> Result<(), String> {
    if let Some(tag_name) = tag {
        let out = git::run_git(&config.root_dir, &["tag", "-d", tag_name]).map_err(|e| e.to_string())?;
        git::stdout_text(out, "tag -d").map_err(|e| e.to_string())?;
    }
    let reset = git::run_git(&config.root_dir, &["reset", "--hard", "HEAD~1"]).map_err(|e| e.to_string())?;
    git::stdout_text(reset, "reset --hard HEAD~1").map_err(|e| e.to_string())?;
    Ok(())
}

fn print_json<T: Serialize>(code: FailureCode, doc: T) -> i32 {
    match serde_json::to_string(&Versioned::new(&doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(code, format!("failed to render release JSON: {err}"));
            1
        }
    }
}
