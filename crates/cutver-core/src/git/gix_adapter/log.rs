//! Single-pass revwalk, mailmap author resolution, and per-package tree-diff selection via `gix`.

use std::collections::HashSet;
use std::io;
use std::path::Path;

use gix::bstr::ByteSlice;
use gix::object::tree::diff::Action;

use super::super::log::{AnchoredPathspec, PackageCommitSelection, PackageCommits, is_bot, resolve_author};
use super::super::types::{Error, RawCommit};

pub(super) fn raw_commits_between(
    repo: &gix::Repository,
    from_tag: Option<&str>,
    to_ref: &str,
) -> Result<Vec<RawCommit>, Error> {
    let tip = match resolve_commit_id(repo, to_ref) {
        Ok(id) => id,
        Err(_) if from_tag.is_none() => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let hidden = match from_tag {
        Some(tag) => vec![resolve_commit_id(repo, tag)?],
        None => Vec::new(),
    };
    walk_commits(repo, tip, hidden)
}

pub(super) fn commits_by_package_with_range(
    repo: &gix::Repository,
    repo_path: &Path,
    from_tag: Option<&str>,
    to_ref: &str,
    packages: &[(&str, &Path)],
    range: Option<&[RawCommit]>,
) -> Result<PackageCommitSelection, Error> {
    let dirs: Vec<AnchoredPathspec> = packages
        .iter()
        .map(|(_, declared)| parse_package_dir(repo_path, declared))
        .collect::<Result<_, _>>()?;
    let all_commits = match range {
        Some(existing) => existing.to_vec(),
        None => raw_commits_between_checked(repo, from_tag, to_ref)?,
    };
    let mut selected: Vec<PackageCommits> = packages
        .iter()
        .map(|(name, _)| PackageCommits {
            package: (*name).to_string(),
            commits: Vec::new(),
        })
        .collect();
    let mut owned = HashSet::new();

    for commit in &all_commits {
        let changed = changed_paths_for_commit(repo, &commit.hash)?;
        for (idx, dir) in dirs.iter().enumerate() {
            if matches_package(&changed, &dirs, idx, dir) {
                selected[idx].commits.push(commit.clone());
                owned.insert(commit.hash.clone());
            }
        }
    }

    let unowned = all_commits
        .into_iter()
        .filter(|c| !owned.contains(c.hash.as_str()))
        .collect();
    Ok(PackageCommitSelection {
        packages: selected,
        unowned,
    })
}

pub(super) fn list_authors_between(
    repo: &gix::Repository,
    from_tag: Option<&str>,
    to_ref: &str,
) -> io::Result<Vec<String>> {
    match list_authors_from_ref(repo, from_tag, to_ref) {
        Ok(authors) => Ok(authors),
        Err(_) if from_tag.is_none() => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

pub(super) fn list_authors_before(repo: &gix::Repository, before_ref: &str) -> io::Result<Vec<String>> {
    list_authors_from_ref(repo, None, before_ref)
}

fn list_authors_from_ref(repo: &gix::Repository, from_tag: Option<&str>, to_ref: &str) -> io::Result<Vec<String>> {
    let commits =
        raw_commits_between_checked(repo, from_tag, to_ref).map_err(|err| io::Error::other(err.to_string()))?;
    let mut seen = HashSet::new();
    let mut authors = Vec::new();
    for commit in commits {
        let author = resolve_author(&commit.author_name, &commit.author_email);
        if !author.is_empty() && !is_bot(&author) && seen.insert(author.clone()) {
            authors.push(author);
        }
    }
    Ok(authors)
}

fn raw_commits_between_checked(
    repo: &gix::Repository,
    from_tag: Option<&str>,
    to_ref: &str,
) -> Result<Vec<RawCommit>, Error> {
    let tip = resolve_commit_id(repo, to_ref)?;
    let hidden = match from_tag {
        Some(tag) => vec![resolve_commit_id(repo, tag)?],
        None => Vec::new(),
    };
    walk_commits(repo, tip, hidden)
}

fn resolve_commit_id(repo: &gix::Repository, rev: &str) -> Result<gix::ObjectId, Error> {
    let peeled = repo.rev_parse_single(rev).map_err(gix_err)?.object().map_err(gix_err)?;
    Ok(peeled.peel_to_commit().map_err(gix_err)?.id)
}

fn walk_commits(
    repo: &gix::Repository,
    tip: gix::ObjectId,
    hidden: Vec<gix::ObjectId>,
) -> Result<Vec<RawCommit>, Error> {
    let mailmap = repo.open_mailmap();
    let mut walk = repo.rev_walk([tip]);
    if !hidden.is_empty() {
        walk = walk.with_hidden(hidden);
    }
    let iter = walk.all().map_err(gix_err)?;
    let mut commits = Vec::new();
    for entry in iter {
        let info = entry.map_err(gix_err)?;
        let commit = info.object().map_err(gix_err)?;
        let author = mailmap.resolve(commit.author().map_err(gix_err)?);
        let hash = commit.id.to_string();
        let short_hash = commit.id.to_hex_with_len(7).to_string();
        let message = commit.message_raw_sloppy().to_str_lossy().trim().to_string();
        commits.push(RawCommit {
            hash,
            short_hash,
            author_name: author.name.to_str_lossy().trim().to_string(),
            author_email: author.email.to_str_lossy().trim().to_string(),
            message,
        });
    }
    Ok(commits)
}

fn changed_paths_for_commit(repo: &gix::Repository, hash: &str) -> Result<Vec<String>, Error> {
    let oid = gix::ObjectId::from_hex(hash.as_bytes()).map_err(gix_err)?;
    let commit = repo.find_commit(oid).map_err(gix_err)?;
    let tree = commit.tree().map_err(gix_err)?;
    let parent_ids: Vec<gix::ObjectId> = commit.parent_ids().map(|id| id.detach()).collect();
    if parent_ids.is_empty() {
        return diff_trees(repo, repo.empty_tree(), tree);
    }
    let mut changed = Vec::new();
    for parent_id in parent_ids {
        let parent_tree = repo.find_commit(parent_id).map_err(gix_err)?.tree().map_err(gix_err)?;
        changed.extend(diff_trees(repo, parent_tree, tree.clone())?);
    }
    Ok(changed)
}

fn diff_trees(repo: &gix::Repository, from: gix::Tree<'_>, to: gix::Tree<'_>) -> Result<Vec<String>, Error> {
    let _ = repo;
    let mut paths = Vec::new();
    from.changes()
        .map_err(gix_err)?
        .for_each_to_obtain_tree(&to, |change| {
            if change.entry_mode().is_tree() {
                return Ok::<_, gix::Error>(Action::Continue(()));
            }
            let rel = change.location().to_str_lossy().into_owned();
            if !rel.is_empty() {
                paths.push(rel);
            }
            Ok::<_, gix::Error>(Action::Continue(()))
        })
        .map_err(gix_err)?;
    Ok(paths)
}

fn matches_package(changed: &[String], all_dirs: &[AnchoredPathspec], idx: usize, dir: &AnchoredPathspec) -> bool {
    let selector = dir.selector();
    let prefix = selector.strip_prefix(":(top,literal)").unwrap_or("");
    let nested_prefixes: Vec<String> = all_dirs
        .iter()
        .enumerate()
        .filter(|(other, other_dir)| *other != idx && dir.is_strictly_nested(other_dir))
        .map(|(_, other_dir)| {
            other_dir
                .selector()
                .strip_prefix(":(top,literal)")
                .unwrap_or("")
                .to_string()
        })
        .collect();
    changed.iter().any(|path| {
        path_under_prefix(path, prefix) && !nested_prefixes.iter().any(|nested| path_under_prefix(path, nested))
    })
}

fn path_under_prefix(path: &str, prefix: &str) -> bool {
    if prefix.is_empty() {
        return true;
    }
    path == prefix || path.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('/'))
}

fn parse_package_dir(repo_path: &Path, declared: &Path) -> Result<AnchoredPathspec, Error> {
    let relative = crate::config::ManifestPath::rebase_onto_repo(repo_path, declared).ok_or_else(|| Error::Guard {
        detail: format!(
            "declared manifest path '{}' is outside repository '{}'",
            declared.display(),
            repo_path.display()
        ),
    })?;
    let dir = relative.rsplit_once('/').map_or("", |(dir, _)| dir);
    AnchoredPathspec::parse(dir)
}

fn gix_err(err: impl std::fmt::Display) -> Error {
    Error::Output {
        source: io::Error::other(format!("gix log error: {err}")),
    }
}
