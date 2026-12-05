use std::path::{Path, PathBuf};

use crate::changelog::ReleaseContext;
use crate::cli::args::ChangelogCommands;
use crate::cli::changelog::{self, ChangelogFormat};
use crate::cli::path::relativize_path;
use crate::cli::style::Theme;
use crate::config;
use crate::git::types::strip_one_version_marker;
use crate::warnings::WarningSink;

pub use super::changelog_context::{
    extract_heading_date, find_raw_heading_version, load_optional_config, load_template_file, resolve_prefix,
    resolve_release_tag_and_prefix,
};
use super::dispatch::print_error;
use super::loading::resolve_changelog_path;
use super::open::run_open;
use crate::cli::machine::FailureCode;

pub struct ReleaseTargetInfo {
    pub version: String,
    pub prev_version: Option<String>,
    pub raw_commits: Vec<crate::git::RawCommit>,
}

/// What the read surface does when the commit range behind the requested version cannot be read.
///
/// `--json` is a machine contract: `"commits": []` must mean "the range is empty", so an
/// unreadable range fails closed with exit `1` and the git error on stderr. Template rendering
/// keeps its long-standing degradation — the rendered entry carries the changelog body, and the
/// commit list it iterates over is simply empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHistoryFailure {
    /// Print the git error and exit `1` instead of reporting an empty range.
    FailClosed,
    /// Keep the pre-existing degradation: no commits, exit `0`.
    Degrade,
}

impl GitHistoryFailure {
    fn for_format(format: &ChangelogFormat) -> Self {
        match format {
            ChangelogFormat::Json => Self::FailClosed,
            ChangelogFormat::Template(_) | ChangelogFormat::Markdown { .. } => Self::Degrade,
        }
    }
}

/// Reads the commits in `from_tag..to_ref` through the checked `git log` runner, which propagates
/// every failure instead of reading a failing status as an empty history.
fn read_raw_commits(
    root_dir: &Path,
    from_tag: Option<&str>,
    to_ref: &str,
    on_failure: GitHistoryFailure,
) -> Result<Vec<crate::git::RawCommit>, i32> {
    let args = crate::git::range_args(from_tag, to_ref);
    match crate::git::run_log_checked(root_dir, &args) {
        Ok(commits) => Ok(commits),
        Err(_) if on_failure == GitHistoryFailure::Degrade => Ok(Vec::new()),
        Err(err) => {
            print_error(FailureCode::Changelog, git_history_error(&err));
            Err(1)
        }
    }
}

fn git_history_error(err: &crate::git::Error) -> String {
    format!(
        "failed to read the release commit range from git: {err}\n  Where: reading the commits behind the requested version, through `git log` in the workspace root\n  Fix: run the command inside the repository that holds the tags, and check that the tags the range names exist (`git tag --list`)."
    )
}

pub fn resolve_latest_target_info(
    content: &str,
    target_path: &Path,
    root_dir: &Path,
    cfg: Option<&config::Config>,
    on_git_failure: GitHistoryFailure,
) -> Result<ReleaseTargetInfo, i32> {
    let mut versions = crate::changelog::list_versions_with_prefix(content, &resolve_prefix(cfg));
    if versions.is_empty() {
        let display_path = relativize_path(&target_path.to_string_lossy(), Some(root_dir));
        print_error(
            FailureCode::Changelog,
            format!("no release section found in changelog '{display_path}'"),
        );
        return Err(1);
    }

    let prev_ver = versions.get(1).cloned();
    let prev_tag = prev_ver
        .as_deref()
        .map(|pv| resolve_release_tag_and_prefix(cfg, root_dir, content, pv).0);
    let raw_commits = read_raw_commits(root_dir, prev_tag.as_deref(), "HEAD", on_git_failure)?;
    let latest_ver = versions.remove(0);

    Ok(ReleaseTargetInfo {
        version: latest_ver,
        prev_version: prev_ver,
        raw_commits,
    })
}

pub fn resolve_show_target_info(
    content: &str,
    requested_version: &str,
    target_path: &Path,
    root_dir: &Path,
    cfg: Option<&config::Config>,
    on_git_failure: GitHistoryFailure,
) -> Result<ReleaseTargetInfo, i32> {
    let prefix = resolve_prefix(cfg);
    let target_norm = strip_one_version_marker(requested_version, &prefix);
    let versions = crate::changelog::list_versions_with_prefix(content, &prefix);
    let Some(idx) = versions
        .iter()
        .position(|v| strip_one_version_marker(v, &prefix) == target_norm)
    else {
        let display_path = relativize_path(&target_path.to_string_lossy(), Some(root_dir));
        print_error(
            FailureCode::Changelog,
            format!("version '{requested_version}' not found in changelog '{display_path}'"),
        );
        return Err(1);
    };

    let matched_ver = versions[idx].clone();
    let prev_ver = versions.get(idx + 1).cloned();
    let (tag, _) = resolve_release_tag_and_prefix(cfg, root_dir, content, &matched_ver);
    let prev_tag = prev_ver
        .as_deref()
        .map(|pv| resolve_release_tag_and_prefix(cfg, root_dir, content, pv).0);
    let raw_commits = read_raw_commits(root_dir, prev_tag.as_deref(), tag.as_str(), on_git_failure)?;

    Ok(ReleaseTargetInfo {
        version: matched_ver,
        prev_version: prev_ver,
        raw_commits,
    })
}

pub fn resolve_changelog_context(
    cfg: Option<&config::Config>,
    target_path: &Path,
    content: &str,
    target: ReleaseTargetInfo,
) -> ReleaseContext {
    let default_changelog = crate::config::Changelog::default();
    let changelog_config = cfg.map(|c| &c.changelog).unwrap_or(&default_changelog);
    let dummy_root = PathBuf::from(".");
    let root_dir = cfg
        .map(|c| c.root_dir.as_path())
        .or_else(|| target_path.parent())
        .unwrap_or(&dummy_root);

    let (tag, _) = resolve_release_tag_and_prefix(cfg, root_dir, content, &target.version);
    let prev_tag = target
        .prev_version
        .as_deref()
        .map(|pv| resolve_release_tag_and_prefix(cfg, root_dir, content, pv).0);
    let prefix = resolve_prefix(cfg);

    let commit_messages: Vec<String> = target.raw_commits.iter().map(|r| r.message.clone()).collect();
    let (_bump, parsed_commits) = crate::conventional::parse_and_deduce_bump(&commit_messages);
    let contributors = match crate::git::list_authors_between(root_dir, prev_tag.as_deref(), &tag) {
        Ok(authors) => authors,
        Err(err) => {
            crate::cli::style::warn_degradation(format!(
                "contributor list omitted, could not read commit authors: {err}"
            ));
            Vec::new()
        }
    };
    // Fail-safe policy lives in `crate::git::first_time_contributors`: a first release marks
    // everyone new, but unreadable prior history announces nobody and is reported here.
    let first_time_contributors =
        match crate::git::first_time_contributors(root_dir, prev_tag.as_deref(), &contributors) {
            Ok(names) => names,
            Err(err) => {
                crate::cli::style::warn_degradation(format!(
                    "\"New Contributors\" section omitted, prior history is unreadable: {err}"
                ));
                Vec::new()
            }
        };
    let repository = crate::git::remote_url(root_dir);
    let date_str = extract_heading_date(content, &target.version, &prefix)
        .unwrap_or_else(|| crate::changelog::format_date(std::time::SystemTime::now()));

    let mut ctx = crate::changelog::assemble_release_context(crate::changelog::AssembleContextParams {
        version: &target.version,
        prev_version: target.prev_version.as_deref(),
        tag: &tag,
        prev_tag: prev_tag.as_deref(),
        date: &date_str,
        repository,
        parsed_commits: &parsed_commits,
        raw_commits: Some(&target.raw_commits),
        contributors,
        first_time_contributors,
        changelog_config,
    });

    if parsed_commits.is_empty()
        && let Some(body) = crate::changelog::extract_version_with_prefix(content, &target.version, false, &prefix)
        && !body.is_empty()
    {
        ctx.all_changes = body;
    }

    ctx
}

pub fn execute_changelog_output(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    format: ChangelogFormat,
    context_supplier: impl FnOnce() -> Result<ReleaseContext, i32>,
    markdown_supplier: impl FnOnce(bool) -> Result<String, crate::changelog::Error>,
) -> i32 {
    match format {
        ChangelogFormat::Json => {
            let ctx = match context_supplier() {
                Ok(c) => c,
                Err(code) => return code,
            };
            if let Err(e) = changelog::print_release_context_json(&ctx) {
                print_error(FailureCode::Changelog, e);
                return 1;
            }
            0
        }
        ChangelogFormat::Template(ref t_path) => {
            let template_str = match load_template_file(warnings, root, config_override, t_path) {
                Ok(s) => s,
                Err(e) => {
                    print_error(FailureCode::Changelog, e);
                    return 1;
                }
            };
            let ctx = match context_supplier() {
                Ok(c) => c,
                Err(code) => return code,
            };
            match crate::changelog::render_template(&template_str, &ctx) {
                Ok(rendered) => {
                    changelog::print_changelog_output(&rendered, &Theme::stdout());
                    0
                }
                Err(e) => {
                    print_error(FailureCode::Changelog, e);
                    1
                }
            }
        }
        ChangelogFormat::Markdown { include_header } => match markdown_supplier(include_header) {
            Ok(output) => {
                changelog::print_changelog_output(&output, &Theme::stdout());
                0
            }
            Err(e) => {
                print_error(FailureCode::Changelog, e);
                1
            }
        },
    }
}

pub fn run_changelog(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    command: ChangelogCommands,
) -> i32 {
    match command {
        ChangelogCommands::Latest {
            include_header,
            path,
            template,
            json,
        } => {
            let target_path = match resolve_changelog_path(warnings, root, config_override, path) {
                Ok(p) => p,
                Err(code) => return code,
            };
            let format = ChangelogFormat::from_options(json, template, include_header);
            run_changelog_latest(warnings, root, config_override, &target_path, format)
        }
        ChangelogCommands::Show {
            version,
            include_header,
            path,
            template,
            json,
        } => {
            let target_path = match resolve_changelog_path(warnings, root, config_override, path) {
                Ok(p) => p,
                Err(code) => return code,
            };
            let format = ChangelogFormat::from_options(json, template, include_header);
            run_changelog_show(warnings, root, config_override, &target_path, &version, format)
        }
        ChangelogCommands::Open {
            target,
            print_url,
            browser,
        } => run_open(
            warnings,
            root,
            config_override,
            target.as_deref(),
            print_url,
            browser.as_deref(),
        ),
    }
}

pub fn read_file_content(path: &Path) -> Result<String, i32> {
    std::fs::read_to_string(path).map_err(|e| {
        print_error(
            FailureCode::Changelog,
            format!("failed to read changelog '{}': {e}", path.display()),
        );
        1
    })
}

pub fn run_changelog_latest(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    target_path: &Path,
    format: ChangelogFormat,
) -> i32 {
    let cfg = match load_optional_config(warnings, root, config_override) {
        Ok(cfg) => cfg,
        Err(code) => return code,
    };
    let prefix = resolve_prefix(cfg.as_ref());
    let on_git_failure = GitHistoryFailure::for_format(&format);

    let context_supplier = || {
        let content = read_file_content(target_path)?;
        let root_dir = root_dir_for(cfg.as_ref(), target_path, root);
        let target = resolve_latest_target_info(&content, target_path, &root_dir, cfg.as_ref(), on_git_failure)?;
        Ok(resolve_changelog_context(cfg.as_ref(), target_path, &content, target))
    };

    let markdown_supplier =
        |include_header| crate::changelog::read_latest_with_prefix(target_path, include_header, &prefix);

    execute_changelog_output(
        warnings,
        root,
        config_override,
        format,
        context_supplier,
        markdown_supplier,
    )
}

pub fn run_changelog_show(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    target_path: &Path,
    version: &str,
    format: ChangelogFormat,
) -> i32 {
    let cfg = match load_optional_config(warnings, root, config_override) {
        Ok(cfg) => cfg,
        Err(code) => return code,
    };
    let prefix = resolve_prefix(cfg.as_ref());
    let on_git_failure = GitHistoryFailure::for_format(&format);

    let context_supplier = || {
        let content = read_file_content(target_path)?;
        let root_dir = root_dir_for(cfg.as_ref(), target_path, root);
        let target = resolve_show_target_info(&content, version, target_path, &root_dir, cfg.as_ref(), on_git_failure)?;
        Ok(resolve_changelog_context(cfg.as_ref(), target_path, &content, target))
    };

    let markdown_supplier =
        |include_header| crate::changelog::read_version_with_prefix(target_path, version, include_header, &prefix);

    execute_changelog_output(
        warnings,
        root,
        config_override,
        format,
        context_supplier,
        markdown_supplier,
    )
}

/// The directory git queries run against.
///
/// A relative `--path` has an empty parent, and an empty path is not a directory: handing it to `git`
/// as the working directory failed with an opaque OS error instead of the `"."` this fallback means.
fn root_dir_for(cfg: Option<&config::Config>, target_path: &Path, root: Option<&Path>) -> PathBuf {
    cfg.map(|c| c.root_dir.clone())
        .or_else(|| {
            target_path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_path_buf)
        })
        // A read that resolved no configuration still runs its git queries somewhere: the repository
        // the invocation named, when it named one, and else the `"."` this fallback always meant.
        .or_else(|| root.map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests;
