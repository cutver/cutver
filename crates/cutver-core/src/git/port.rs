//! Hexagonal Git port traits (`GitReader`, `GitWriter`, `GitPort`), default CLI adapter,
//! and composable [`HybridGitAdapter`] (ADR-0022, ADR-0023).

use std::io;
use std::path::{Path, PathBuf};

use super::log::{self, PackageCommitSelection};
use super::ops;
use super::remote;
use super::status;
use super::tags::{self, RemoteUnreachable};
use super::types::{Error, RawCommit};

/// Read-only Git operations behind the hexagonal `GitPort` boundary.
pub trait GitReader: Send + Sync {
    fn rev_parse(&self, repo: &Path, rev: &str) -> Result<String, Error>;
    fn current_branch(&self, repo: &Path) -> Result<String, Error>;
    fn require_branch(&self, repo: &Path, expected: Option<&str>) -> Result<(), Error>;
    fn require_clean_tree_except(&self, repo: &Path, require: bool, declared_inputs: &[PathBuf]) -> Result<(), Error>;
    fn status_files(&self, repo: &Path) -> Result<Vec<String>, Error>;
    fn remote_url(&self, repo: &Path) -> Option<String>;
    fn has_remote(&self, repo: &Path, remote: &str) -> bool;
    fn tag_exists(&self, repo: &Path, tag_name: &str) -> Result<bool, Error>;
    fn list_tags(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Vec<String>, Error>;
    fn latest_tag(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Option<String>, Error>;
    fn remote_tag_exists(&self, repo: &Path, remote: &str, tag_name: &str)
    -> Result<Option<String>, RemoteUnreachable>;
    fn raw_commits_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> Result<Vec<RawCommit>, Error>;
    fn commits_by_package_with_range(
        &self,
        repo: &Path,
        from_tag: Option<&str>,
        to_ref: &str,
        packages: &[(&str, &Path)],
        range: Option<&[RawCommit]>,
    ) -> Result<PackageCommitSelection, Error>;
    fn list_authors_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> io::Result<Vec<String>>;
    fn list_authors_before(&self, repo: &Path, before_ref: &str) -> io::Result<Vec<String>>;
    fn first_time_contributors(
        &self,
        repo: &Path,
        prev_tag: Option<&str>,
        contributors: &[String],
    ) -> io::Result<Vec<String>>;
}

/// Mutating Git operations kept on the subprocess adapter for signing, hooks, and push safety.
pub trait GitWriter: Send + Sync {
    fn stage(&self, repo: &Path, paths: &[String], dry_run: bool) -> Result<Option<String>, Error>;
    fn commit_ext(&self, repo: &Path, message: &str, dry_run: bool, allow_empty: bool)
    -> Result<Option<String>, Error>;
    fn tag(&self, repo: &Path, tag_name: &str, version: &str, dry_run: bool) -> Result<Option<String>, Error>;
    fn update_floating_tag(
        &self,
        repo: &Path,
        tag_name: &str,
        target_commit: &str,
        dry_run: bool,
    ) -> Result<Option<String>, Error>;
    fn push(&self, repo: &Path, branch: Option<&str>, dry_run: bool) -> Result<Option<String>, Error>;
    fn push_tag(&self, repo: &Path, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error>;
    fn push_tag_force(&self, repo: &Path, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error>;
}

/// Unified read/write Git boundary implemented by any `GitReader + GitWriter`.
pub trait GitPort: GitReader + GitWriter {}

impl<T: GitReader + GitWriter> GitPort for T {}

/// Default adapter delegating every operation to the system `git` binary.
#[derive(Debug, Default, Clone, Copy)]
pub struct GitCliAdapter;

impl GitReader for GitCliAdapter {
    fn rev_parse(&self, repo: &Path, rev: &str) -> Result<String, Error> {
        status::rev_parse(repo, rev)
    }

    fn current_branch(&self, repo: &Path) -> Result<String, Error> {
        status::current_branch(repo)
    }

    fn require_branch(&self, repo: &Path, expected: Option<&str>) -> Result<(), Error> {
        status::require_branch(repo, expected)
    }

    fn require_clean_tree_except(&self, repo: &Path, require: bool, declared_inputs: &[PathBuf]) -> Result<(), Error> {
        status::require_clean_tree_except(repo, require, declared_inputs)
    }

    fn status_files(&self, repo: &Path) -> Result<Vec<String>, Error> {
        status::status_files(repo)
    }

    fn remote_url(&self, repo: &Path) -> Option<String> {
        remote::remote_url(repo)
    }

    fn has_remote(&self, repo: &Path, remote_name: &str) -> bool {
        tags::has_remote(repo, remote_name)
    }

    fn tag_exists(&self, repo: &Path, tag_name: &str) -> Result<bool, Error> {
        tags::tag_exists(repo, tag_name)
    }

    fn list_tags(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Vec<String>, Error> {
        tags::list_tags(repo, tag_prefix)
    }

    fn latest_tag(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Option<String>, Error> {
        tags::latest_tag(repo, tag_prefix)
    }

    fn remote_tag_exists(
        &self,
        repo: &Path,
        remote_name: &str,
        tag_name: &str,
    ) -> Result<Option<String>, RemoteUnreachable> {
        tags::remote_tag_exists(repo, remote_name, tag_name)
    }

    fn raw_commits_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> Result<Vec<RawCommit>, Error> {
        log::raw_commits_between(repo, from_tag, to_ref)
    }

    fn commits_by_package_with_range(
        &self,
        repo: &Path,
        from_tag: Option<&str>,
        to_ref: &str,
        packages: &[(&str, &Path)],
        range: Option<&[RawCommit]>,
    ) -> Result<PackageCommitSelection, Error> {
        log::commits_by_package_with_range(repo, from_tag, to_ref, packages, range)
    }

    fn list_authors_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> io::Result<Vec<String>> {
        log::list_authors_between(repo, from_tag, to_ref)
    }

    fn list_authors_before(&self, repo: &Path, before_ref: &str) -> io::Result<Vec<String>> {
        log::list_authors_before(repo, before_ref)
    }

    fn first_time_contributors(
        &self,
        repo: &Path,
        prev_tag: Option<&str>,
        contributors: &[String],
    ) -> io::Result<Vec<String>> {
        log::first_time_contributors(repo, prev_tag, contributors)
    }
}

impl GitWriter for GitCliAdapter {
    fn stage(&self, repo: &Path, paths: &[String], dry_run: bool) -> Result<Option<String>, Error> {
        ops::stage(repo, paths, dry_run)
    }

    fn commit_ext(
        &self,
        repo: &Path,
        message: &str,
        dry_run: bool,
        allow_empty: bool,
    ) -> Result<Option<String>, Error> {
        ops::commit_ext(repo, message, dry_run, allow_empty)
    }

    fn tag(&self, repo: &Path, tag_name: &str, version: &str, dry_run: bool) -> Result<Option<String>, Error> {
        ops::tag(repo, tag_name, version, dry_run)
    }

    fn update_floating_tag(
        &self,
        repo: &Path,
        tag_name: &str,
        target_commit: &str,
        dry_run: bool,
    ) -> Result<Option<String>, Error> {
        ops::update_floating_tag(repo, tag_name, target_commit, dry_run)
    }

    fn push(&self, repo: &Path, branch: Option<&str>, dry_run: bool) -> Result<Option<String>, Error> {
        ops::push(repo, branch, dry_run)
    }

    fn push_tag(&self, repo: &Path, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error> {
        ops::push_tag(repo, tag_name, dry_run)
    }

    fn push_tag_force(&self, repo: &Path, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error> {
        ops::push_tag_force(repo, tag_name, dry_run)
    }
}

/// Composes an independent [`GitReader`] with a [`GitWriter`] (for example `GixReadAdapter` +
/// `GitCliAdapter` as specified in ADR-0022).
#[derive(Debug, Default, Clone)]
pub struct HybridGitAdapter<R = GitCliAdapter, W = GitCliAdapter> {
    reader: R,
    writer: W,
}

impl<R, W> HybridGitAdapter<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self { reader, writer }
    }

    pub fn reader(&self) -> &R {
        &self.reader
    }

    pub fn writer(&self) -> &W {
        &self.writer
    }
}

impl<R: GitReader, W: Send + Sync> GitReader for HybridGitAdapter<R, W> {
    fn rev_parse(&self, repo: &Path, rev: &str) -> Result<String, Error> {
        self.reader.rev_parse(repo, rev)
    }

    fn current_branch(&self, repo: &Path) -> Result<String, Error> {
        self.reader.current_branch(repo)
    }

    fn require_branch(&self, repo: &Path, expected: Option<&str>) -> Result<(), Error> {
        self.reader.require_branch(repo, expected)
    }

    fn require_clean_tree_except(&self, repo: &Path, require: bool, declared_inputs: &[PathBuf]) -> Result<(), Error> {
        self.reader.require_clean_tree_except(repo, require, declared_inputs)
    }

    fn status_files(&self, repo: &Path) -> Result<Vec<String>, Error> {
        self.reader.status_files(repo)
    }

    fn remote_url(&self, repo: &Path) -> Option<String> {
        self.reader.remote_url(repo)
    }

    fn has_remote(&self, repo: &Path, remote: &str) -> bool {
        self.reader.has_remote(repo, remote)
    }

    fn tag_exists(&self, repo: &Path, tag_name: &str) -> Result<bool, Error> {
        self.reader.tag_exists(repo, tag_name)
    }

    fn list_tags(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Vec<String>, Error> {
        self.reader.list_tags(repo, tag_prefix)
    }

    fn latest_tag(&self, repo: &Path, tag_prefix: Option<&str>) -> Result<Option<String>, Error> {
        self.reader.latest_tag(repo, tag_prefix)
    }

    fn remote_tag_exists(
        &self,
        repo: &Path,
        remote: &str,
        tag_name: &str,
    ) -> Result<Option<String>, RemoteUnreachable> {
        self.reader.remote_tag_exists(repo, remote, tag_name)
    }

    fn raw_commits_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> Result<Vec<RawCommit>, Error> {
        self.reader.raw_commits_between(repo, from_tag, to_ref)
    }

    fn commits_by_package_with_range(
        &self,
        repo: &Path,
        from_tag: Option<&str>,
        to_ref: &str,
        packages: &[(&str, &Path)],
        range: Option<&[RawCommit]>,
    ) -> Result<PackageCommitSelection, Error> {
        self.reader
            .commits_by_package_with_range(repo, from_tag, to_ref, packages, range)
    }

    fn list_authors_between(&self, repo: &Path, from_tag: Option<&str>, to_ref: &str) -> io::Result<Vec<String>> {
        self.reader.list_authors_between(repo, from_tag, to_ref)
    }

    fn list_authors_before(&self, repo: &Path, before_ref: &str) -> io::Result<Vec<String>> {
        self.reader.list_authors_before(repo, before_ref)
    }

    fn first_time_contributors(
        &self,
        repo: &Path,
        prev_tag: Option<&str>,
        contributors: &[String],
    ) -> io::Result<Vec<String>> {
        self.reader.first_time_contributors(repo, prev_tag, contributors)
    }
}

impl<R: Send + Sync, W: GitWriter> GitWriter for HybridGitAdapter<R, W> {
    fn stage(&self, repo: &Path, paths: &[String], dry_run: bool) -> Result<Option<String>, Error> {
        self.writer.stage(repo, paths, dry_run)
    }

    fn commit_ext(
        &self,
        repo: &Path,
        message: &str,
        dry_run: bool,
        allow_empty: bool,
    ) -> Result<Option<String>, Error> {
        self.writer.commit_ext(repo, message, dry_run, allow_empty)
    }

    fn tag(&self, repo: &Path, tag_name: &str, version: &str, dry_run: bool) -> Result<Option<String>, Error> {
        self.writer.tag(repo, tag_name, version, dry_run)
    }

    fn update_floating_tag(
        &self,
        repo: &Path,
        tag_name: &str,
        target_commit: &str,
        dry_run: bool,
    ) -> Result<Option<String>, Error> {
        self.writer.update_floating_tag(repo, tag_name, target_commit, dry_run)
    }

    fn push(&self, repo: &Path, branch: Option<&str>, dry_run: bool) -> Result<Option<String>, Error> {
        self.writer.push(repo, branch, dry_run)
    }

    fn push_tag(&self, repo: &Path, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error> {
        self.writer.push_tag(repo, tag_name, dry_run)
    }

    fn push_tag_force(&self, repo: &Path, tag_name: &str, dry_run: bool) -> Result<Option<String>, Error> {
        self.writer.push_tag_force(repo, tag_name, dry_run)
    }
}
