use semver::Version;
use std::io;
use std::path::Path;

use crate::atomic;
use crate::bump::Error;
use crate::bump::exec::command::read_existing;
use crate::bump::exec::transaction::MutationTransaction;
use crate::changelog;
use crate::config::Config;
use crate::conventional;
use crate::git;

pub(crate) struct ChangelogPlanParams<'a> {
    pub(crate) config: &'a Config,
    pub(crate) repo: &'a Path,
    pub(crate) current: &'a Version,
    pub(crate) next: &'a Version,
    pub(crate) tag: &'a str,
    /// The date this release stamps, `YYYY-MM-DD`, settled by the caller (#288 S2).
    ///
    /// Threaded rather than read here: the entry a bump writes must carry the date the same run
    /// reported, which a second reading of the wall clock can no longer guarantee across midnight.
    pub(crate) release_date: &'a str,
    pub(crate) auto_commits: Option<Vec<conventional::ConventionalCommit>>,
    pub(crate) dry_run: bool,
    pub(crate) first_release: bool,
    pub(crate) plugin_manager: Option<&'a crate::plugin::PluginManager>,
    /// Release scope assembled before manifest compute, so template sinks can render with the same
    /// context the changelog uses. `None` on a dry run, where nothing is rendered.
    pub(crate) scope: Option<ReleaseScope>,
}

/// Everything one release needs from Git, assembled once per run.
///
/// The changelog and the `template` manifest kind both render from the release context, so it is
/// built here rather than inside the changelog path: a project with template sinks and no
/// `[changelog] path` still needs it (S2).
pub(crate) struct ReleaseScope {
    pub(crate) latest_tag: Option<String>,
    pub(crate) raw_commits: Option<Vec<git::RawCommit>>,
    pub(crate) commits: Vec<conventional::ConventionalCommit>,
    pub(crate) context: changelog::ReleaseContext,
    pub(crate) warnings: Vec<String>,
}

/// Assembles the release scope for `params`, recording every degradation as data.
pub(crate) fn assemble_scope(params: &ChangelogPlanParams<'_>) -> Result<ReleaseScope, Error> {
    let mut warnings = Vec::new();
    let latest_tag = if params.first_release {
        None
    } else {
        git::latest_tag(params.repo, Some(&params.config.git.tag_prefix))?
    };
    let raw_commits = git::raw_commits_since(params.repo, latest_tag.as_deref()).ok();
    let commits = match (params.first_release, params.auto_commits.as_ref()) {
        (true, _) => {
            let msgs = git::commits_since(params.repo, None)?;
            conventional::parse_and_deduce_bump(&msgs).1
        }
        (false, Some(parsed)) => parsed.clone(),
        (false, None) => {
            let msgs = git::commits_since(params.repo, latest_tag.as_deref())?;
            conventional::parse_and_deduce_bump(&msgs).1
        }
    };
    let contributors = contributor_list_or_warn(
        git::list_authors_since(params.repo, latest_tag.as_deref()),
        &mut warnings,
    );
    // Fail-safe policy lives in `git::first_time_contributors`: a first release marks
    // everyone new, but unreadable prior history announces nobody and is reported here.
    let first_time_contributors = first_time_contributors_or_warn(
        git::first_time_contributors(params.repo, latest_tag.as_deref(), &contributors),
        &mut warnings,
    );
    let repository = git::remote_url(params.repo);
    let (next_ver, curr_ver) = (params.next.to_string(), params.current.to_string());
    let context = changelog::assemble_release_context(changelog::AssembleContextParams {
        version: &next_ver,
        prev_version: Some(&curr_ver),
        tag: params.tag,
        prev_tag: latest_tag.as_deref(),
        date: params.release_date,
        repository,
        parsed_commits: &commits,
        raw_commits: raw_commits.as_deref(),
        contributors,
        first_time_contributors,
        changelog_config: &params.config.changelog,
    });
    Ok(ReleaseScope {
        latest_tag,
        raw_commits,
        commits,
        context,
        warnings,
    })
}

pub(crate) struct ChangelogUpdate {
    pub(crate) path: String,
    pub(crate) original: Option<String>,
    pub(crate) updated: Option<String>,
}

/// Result of planning a changelog update: the optional update plus every non-fatal degradation
/// recorded as data. Terminal output belongs to the boundary adapters (Pillar I.1).
pub(crate) struct ChangelogPlan {
    pub(crate) update: Option<ChangelogUpdate>,
    pub(crate) warnings: Vec<String>,
}

impl ChangelogPlan {
    /// A project that declares no changelog still carries a plan: no update, no degradation.
    pub(crate) fn none() -> Self {
        Self {
            update: None,
            warnings: Vec::new(),
        }
    }
}

/// Records an unreadable contributor list as data instead of silently swallowing it (Pillar III.4).
fn contributor_list_or_warn(result: io::Result<Vec<String>>, warnings: &mut Vec<String>) -> Vec<String> {
    match result {
        Ok(authors) => authors,
        Err(err) => {
            warnings.push(format!(
                "contributor list omitted, could not read commit authors: {err}"
            ));
            Vec::new()
        }
    }
}

/// Records unreadable prior history as data instead of silently swallowing it (Pillar III.4).
fn first_time_contributors_or_warn(result: io::Result<Vec<String>>, warnings: &mut Vec<String>) -> Vec<String> {
    match result {
        Ok(names) => names,
        Err(err) => {
            warnings.push(format!(
                "\"New Contributors\" section omitted, prior history is unreadable: {err}"
            ));
            Vec::new()
        }
    }
}

/// Declared workspace packages as `(name, manifest path)` in declaration order.
///
/// The changelog only enters per-package routing when this is non-empty, so a configuration that
/// never declares `package` never asks git for path-filtered selection at all (S2).
fn declared_packages(config: &Config) -> Vec<(&str, &Path)> {
    config
        .manifest
        .iter()
        .filter_map(|manifest| {
            manifest
                .package
                .as_ref()
                .map(|package| (package.as_str(), manifest.path.as_path()))
        })
        .collect()
}

/// Parse the selected raw commits of one group into conventional commits.
fn parse_messages(commits: &[git::RawCommit]) -> Vec<conventional::ConventionalCommit> {
    let messages: Vec<&str> = commits.iter().map(|commit| commit.message.as_str()).collect();
    conventional::parse_and_deduce_bump(&messages).1
}

/// Render the changelog body, routing grouped package sections only when a package is declared
/// and the mode can express them (S3, S5, S6, S7).
///
/// This function is the single gate for per-package selection: with no declared package it calls
/// the flat renderer and never touches [`git::commits_by_package`]. Plugin and custom-template
/// modes keep today's flat rendering even when packages are declared.
fn render_changelog_body(
    config: &Config,
    repo: &Path,
    from_tag: Option<&str>,
    commits: &[conventional::ConventionalCommit],
    raw_commits: Option<&[git::RawCommit]>,
    context: &changelog::ReleaseContext,
    plugin_manager: Option<&crate::plugin::PluginManager>,
) -> Result<String, Error> {
    if !changelog::supports_package_sections(&config.changelog) {
        return Ok(changelog::render_body_with_plugin_at(
            &config.changelog,
            commits,
            context,
            plugin_manager,
            &config.root_dir,
        )?);
    }

    let packages = declared_packages(config);
    if packages.is_empty() {
        return Ok(changelog::render_body_with_plugin_at(
            &config.changelog,
            commits,
            context,
            plugin_manager,
            &config.root_dir,
        )?);
    }

    let selection = git::commits_by_package_with_range(repo, from_tag, "HEAD", &packages, raw_commits)?;
    let groups: Vec<(String, Vec<conventional::ConventionalCommit>)> = selection
        .packages
        .iter()
        .map(|package| (package.package.clone(), parse_messages(&package.commits)))
        .collect();
    let unowned = parse_messages(&selection.unowned);
    let sections: Vec<changelog::PackageSection<'_>> = groups
        .iter()
        .map(|(name, commits)| changelog::PackageSection {
            name: name.as_str(),
            commits,
        })
        .collect();
    Ok(changelog::render_body_with_packages(
        &config.changelog,
        &sections,
        &unowned,
        Some(context),
    ))
}

pub(crate) fn prepare_changelog(params: ChangelogPlanParams<'_>) -> Result<ChangelogPlan, Error> {
    let mut params = params;
    let Some(cl_path) = &params.config.changelog.path else {
        return Ok(ChangelogPlan::none());
    };
    let mut warnings = Vec::new();
    if params.dry_run {
        // A rehearsal records the path it would prepend to and renders nothing: `apply_changelog`
        // never writes on a dry run, so the bytes it would have written are never needed.
        return Ok(ChangelogPlan {
            update: Some(ChangelogUpdate {
                path: cl_path.clone(),
                original: None,
                updated: None,
            }),
            warnings,
        });
    }
    let original = read_existing(cl_path)?;
    let (updated, scope_warnings) = render_entry(&mut params, original.as_deref().unwrap_or_default())?;
    warnings.extend(scope_warnings);
    Ok(ChangelogPlan {
        update: Some(ChangelogUpdate {
            path: cl_path.clone(),
            original,
            updated,
        }),
        warnings,
    })
}

/// The rendered entry the release would prepend, computed without writing the changelog (#326 S3).
///
/// `cutver plan` cannot show notes a real run would not write, so this renders the same entry
/// [`prepare_changelog`] prepends and returns its newest section. It reads the changelog through the
/// same [`read_existing`], so an absent file renders against empty content exactly as the run that
/// would create it does: a plan must not refuse what the bump would do (#289 S1b). `Ok(None)` means
/// no entry could be rendered — the configuration declares no changelog, the changelog already
/// carries this version (`compute_update` returns `None`), or the rendered changelog holds no
/// section to extract. The caller fails closed on it rather than printing a plan that claims notes
/// it never rendered.
pub(crate) fn preview_notes(params: ChangelogPlanParams<'_>) -> Result<Option<String>, Error> {
    let mut params = params;
    let Some(cl_path) = &params.config.changelog.path else {
        return Ok(None);
    };
    let content = read_existing(cl_path)?;
    let (updated, _warnings) = render_entry(&mut params, content.as_deref().unwrap_or_default())?;
    Ok(updated.as_deref().and_then(changelog::release_notes))
}

/// Renders the changelog content one release would produce from `content`, in memory.
///
/// The single render authority: [`prepare_changelog`] writes what it returns, [`preview_notes`]
/// reads the entry out of it, and neither can drift from the other.
fn render_entry(params: &mut ChangelogPlanParams<'_>, content: &str) -> Result<(Option<String>, Vec<String>), Error> {
    let scope = match params.scope.take() {
        Some(s) => s,
        None => assemble_scope(params)?,
    };
    let ReleaseScope {
        latest_tag,
        raw_commits,
        commits,
        context,
        warnings,
    } = scope;
    let body = render_changelog_body(
        params.config,
        params.repo,
        latest_tag.as_deref(),
        &commits,
        raw_commits.as_deref(),
        &context,
        params.plugin_manager,
    )?;
    let updated = changelog::compute_update(
        content,
        params.tag,
        &body,
        params.config.changelog.full_template,
        params.config.changelog.header_template.as_deref(),
        &context,
    )?;
    Ok((updated, warnings))
}

pub(crate) fn apply_changelog(
    changelog_update: Option<ChangelogUpdate>,
    dry_run: bool,
    transaction: &mut MutationTransaction<'_>,
    paths_to_stage: &mut Vec<String>,
) -> Result<(), Error> {
    let Some(update) = changelog_update else {
        return Ok(());
    };
    if !dry_run && let Some(new_content) = update.updated {
        // Unconditional: `None` is the state "this file did not exist when the run started", which
        // rollback restores by removing it (#289). Recording only an existing file made a changelog
        // the run created impossible to undo — the remaining half of the fail-closed transaction
        // #261 fixed for a manifest sink.
        transaction.record_backup(update.path.clone(), update.original.clone());
        if let Err(e) = atomic::write_atomic(&update.path, &new_content) {
            return Err(Error::Changelog(changelog::Error::Write {
                path: update.path,
                source: e,
            }));
        }
    }
    paths_to_stage.push(update.path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_declared_package_never_enters_per_package_selection() {
        // This is the structural half of the backward-compatibility invariant: the pipeline only
        // calls `git::commits_by_package` when this list is non-empty, so a config without any
        // `package` key keeps the flat path (and its byte-identical output).
        let config = Config::default();
        assert!(declared_packages(&config).is_empty());

        let config = Config {
            manifest: vec![
                crate::config::Manifest {
                    path: crate::config::ManifestPath::parse("crates/alpha/Cargo.toml").unwrap(),
                    package: Some(crate::config::PackageName::parse("alpha").unwrap()),
                    primary: false,
                    versioning: None,
                    kind: crate::config::ManifestKind::CargoPackage,
                },
                crate::config::Manifest {
                    path: crate::config::ManifestPath::parse("package.json").unwrap(),
                    package: None,
                    primary: false,
                    versioning: None,
                    kind: crate::config::ManifestKind::Json {
                        field: "version".into(),
                    },
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            declared_packages(&config),
            vec![("alpha", Path::new("crates/alpha/Cargo.toml"))]
        );
    }

    #[test]
    fn unreadable_prior_history_is_captured_as_warning_data() {
        let mut warnings = Vec::new();
        let cause = io::Error::other("git log failed");

        let names = first_time_contributors_or_warn(Err(cause), &mut warnings);

        assert!(names.is_empty());
        assert_eq!(
            warnings,
            vec!["\"New Contributors\" section omitted, prior history is unreadable: git log failed".to_string()]
        );
    }
}
