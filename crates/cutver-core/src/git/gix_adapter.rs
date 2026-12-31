//! Pure-Rust read-only `gix` adapter behind [`GitReader`] (ADR-0022).
//!
//! Opens SHA-1 files-ref repositories directly in-process to eliminate repeated `git`
//! subprocess spawns on hot read paths. Unsupported extensions (`reftable`, SHA-256),
//! working-tree status exemptions, and network `ls-remote` fall back cleanly to
//! [`GitCliAdapter`].

#![forbid(unsafe_code)]

mod log;
mod refs;

use std::io;
use std::path::{Path, PathBuf};

use super::log::PackageCommitSelection;
use super::port::{GitCliAdapter, GitReader, HybridGitAdapter};
use super::tags::RemoteUnreachable;
use super::types::{Error, RawCommit};

/// Opt-in pure-Rust `gix` implementation of [`GitReader`].
#[derive(Debug, Default, Clone, Copy)]
pub struct GixReadAdapter;

impl GixReadAdapter {
    pub fn new() -> Self {
        Self
    }

    /// Returns the ADR-0022 hybrid adapter: `gix` for local reads, `git` CLI for mutations.
    pub fn hybrid() -> HybridGitAdapter<Self, GitCliAdapter> {
        HybridGitAdapter::new(Self, GitCliAdapter)
    }
}

/// Opens `repo` via `gix` when it uses supported SHA-1 files-based storage.
/// Returns `None` for `reftable`, SHA-256, or unopenable repositories so callers
/// fall back transparently to [`GitCliAdapter`].
pub(super) fn open_supported_repo(repo: &Path) -> Option<gix::Repository> {
    let opened = gix::open(repo).ok()?;
    if opened.object_hash() != gix::hash::Kind::Sha1 {
        return None;
    }
    let config = opened.config_snapshot();
    if is_unsupported_value(
        config.string("extensions.refStorage").as_deref().map(Vec::as_slice),
        "reftable",
    ) {
        return None;
    }
    if is_unsupported_value(
        config.string("extensions.objectFormat").as_deref().map(Vec::as_slice),
        "sha256",
    ) {
        return None;
    }
    Some(opened)
}

fn is_unsupported_value(raw: Option<&[u8]>, forbidden: &str) -> bool {
    raw.is_some_and(|value| std::str::from_utf8(value).is_ok_and(|text| text.trim().eq_ignore_ascii_case(forbidden)))
}

impl GitReader for GixReadAdapter {
    fn rev_parse(&self, repo: &Path, rev: &str) -> Result<String, Error> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.rev_parse(repo, rev);
        };
        refs::rev_parse(&opened, rev)
    }

    fn current_branch(&self, repo: &Path) -> Result<String, Error> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.current_branch(repo);
        };
        refs::current_branch(&opened)
    }

    fn require_branch(&self, repo: &Path, expected: Option<&str>) -> Result<(), Error> {
        let Some(branch) = expected else {
            return Ok(());
        };
        let current = self.current_branch(repo)?;
        if current == branch {
            return Ok(());
        }
        Err(Error::Guard {
            detail: format!("on branch '{current}', expected '{branch}'"),
        })
    }

    fn require_clean_tree_except(&self, repo: &Path, require: bool, declared_inputs: &[PathBuf]) -> Result<(), Error> {
        GitCliAdapter.require_clean_tree_except(repo, require, declared_inputs)
    }

    fn status_files(&self, repo: &Path) -> Result<Vec<String>, Error> {
        GitCliAdapter.status_files(repo)
    }

    fn remote_url(&self, repo: &Path) -> Option<String> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.remote_url(repo);
        };
        refs::remote_url(&opened)
    }

    fn has_remote(&self, repo: &Path, remote: &str) -> bool {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.has_remote(repo, remote);
        };
        refs::has_remote(&opened, remote)
    }

    fn tag_exists(&self, repo: &Path, tag_name: &str) -> Result<bool, Error> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.tag_exists(repo, tag_name);
        };
        refs::tag_exists(&opened, tag_name)
    }

    fn list_tags(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Vec<String>, Error> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.list_tags(repo, tag_prefix);
        };
        refs::list_tags(&opened, tag_prefix)
    }

    fn latest_tag(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Option<String>, Error> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.latest_tag(repo, tag_prefix);
        };
        refs::latest_tag(&opened, repo, tag_prefix)
    }

    fn remote_tag_exists(
        &self,
        repo: &Path,
        remote: &str,
        tag_name: &str,
    ) -> Result<Option<String>, RemoteUnreachable> {
        GitCliAdapter.remote_tag_exists(repo, remote, tag_name)
    }

    fn raw_commits_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> Result<Vec<RawCommit>, Error> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.raw_commits_between(repo, from_tag, to_ref);
        };
        log::raw_commits_between(&opened, from_tag, to_ref)
    }

    fn commits_by_package_with_range(
        &self,
        repo: &Path,
        from_tag: Option<&str>,
        to_ref: &str,
        packages: &[(&str, &Path)],
        range: Option<&[RawCommit]>,
    ) -> Result<PackageCommitSelection, Error> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.commits_by_package_with_range(repo, from_tag, to_ref, packages, range);
        };
        log::commits_by_package_with_range(&opened, repo, from_tag, to_ref, packages, range)
    }

    fn list_authors_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> io::Result<Vec<String>> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.list_authors_between(repo, from_tag, to_ref);
        };
        log::list_authors_between(&opened, from_tag, to_ref)
    }

    fn list_authors_before(&self, repo: &Path, before_ref: &str) -> io::Result<Vec<String>> {
        let Some(opened) = open_supported_repo(repo) else {
            return GitCliAdapter.list_authors_before(repo, before_ref);
        };
        log::list_authors_before(&opened, before_ref)
    }

    fn first_time_contributors(
        &self,
        repo: &Path,
        prev_tag: Option<&str>,
        contributors: &[String],
    ) -> io::Result<Vec<String>> {
        let Some(before) = prev_tag else {
            return Ok(contributors.to_vec());
        };
        let prior = self.list_authors_before(repo, before)?;
        Ok(contributors.iter().filter(|c| !prior.contains(c)).cloned().collect())
    }
}
