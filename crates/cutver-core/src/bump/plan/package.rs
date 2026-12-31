//! Independent per-package planning helpers for `[workspace] release_units = "independent"` (ADR-0017 Phase 3).

use std::path::Path;
use std::sync::Arc;

use semver::Version;

use crate::bump::Error;
use crate::bump::exec::package::{
    PackageUnit, list_package_units, missing_package_error, package_commits_since, resolve_package_unit,
};
use crate::bump::exec::read_effective_manifest;
use crate::bump::plan::document::{PackagePlan, relative};
use crate::bump::plan::request::ComputeRequest;
use crate::bump::plan::resolve::{FloatingTag, floating_tag, is_releasable, on_channel, resolve_next_version};
use crate::bump::types::BumpLevel;
use crate::config::{Config, ReleaseUnits};
use crate::conventional;
use crate::git;
use crate::plugin::PluginManager;
use crate::semver_bump::{self, Bump, Channel};

/// Resolved target fields shared across lockstep, independent single-package, and preview-all plans.
pub(super) struct PreparedTarget {
    pub source_path: String,
    pub current: Version,
    pub next: Version,
    pub prev_tag: Option<String>,
    pub auto_commits: Option<Vec<conventional::ConventionalCommit>>,
    pub rationale: Option<conventional::BumpRationale>,
    pub tag: String,
    pub tag_prefix: String,
    pub releasable: bool,
    pub packages: Option<Vec<PackagePlan>>,
    pub package_name: Option<String>,
    pub package_changelog_path: Option<String>,
    pub floating: FloatingTag,
}

/// Resolves the release target for lockstep or independent workspace configurations.
pub(super) fn resolve_prepared_target(
    config: &Config,
    repo: &Path,
    source_path: &str,
    current: Version,
    request: ComputeRequest<'_>,
    read_only: bool,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<PreparedTarget, Error> {
    if let Some(name) = request.package {
        let t = resolve_independent_target(config, repo, name, request, plugin_manager)?;
        let packages = Some(vec![PackagePlan {
            name: t.unit_name.clone(),
            manifest: relative(&t.manifest_path, repo),
            from: t.current.to_string(),
            to: t.next.to_string(),
            tag: t.tag.clone(),
        }]);
        return Ok(PreparedTarget {
            source_path: t.manifest_path,
            current: t.current,
            next: t.next,
            prev_tag: t.prev_tag,
            auto_commits: t.parsed_commits,
            rationale: t.rationale,
            tag: t.tag,
            tag_prefix: t.tag_prefix,
            releasable: t.releasable,
            packages,
            package_name: Some(t.unit_name),
            package_changelog_path: t.changelog_path,
            floating: FloatingTag {
                tag: None,
                skipped: None,
            },
        });
    }
    if config.workspace.release_units == ReleaseUnits::Independent {
        if !read_only {
            require_package_for_write(config, plugin_manager)?;
        }
        let (plans, any_rel) = preview_all_packages(config, repo, request, plugin_manager)?;
        let tag = git::tag_name(&config.git.tag_prefix, &current.to_string());
        return Ok(PreparedTarget {
            source_path: source_path.to_string(),
            current: current.clone(),
            next: current,
            prev_tag: None,
            auto_commits: None,
            rationale: None,
            tag,
            tag_prefix: config.git.tag_prefix.as_str().to_string(),
            releasable: any_rel,
            packages: Some(plans),
            package_name: None,
            package_changelog_path: None,
            floating: FloatingTag {
                tag: None,
                skipped: None,
            },
        });
    }
    let (next, prev_tag, auto_commits, rationale) =
        resolve_next_version(config, repo, &current, request, plugin_manager)?;
    let no_op = next == current && !request.first_release;
    let tag = git::tag_name(&config.git.tag_prefix, &next.to_string());
    let releasable = is_releasable(config, repo, &current, &next, request)?;
    let floating = floating_tag(config, &next, no_op);
    Ok(PreparedTarget {
        source_path: source_path.to_string(),
        current,
        next,
        prev_tag,
        auto_commits,
        rationale,
        tag,
        tag_prefix: config.git.tag_prefix.as_str().to_string(),
        releasable,
        packages: None,
        package_name: None,
        package_changelog_path: None,
        floating,
    })
}

/// Resolved version state for one independently released package.
pub(super) struct IndependentTarget {
    pub unit_name: String,
    pub manifest_path: String,
    pub changelog_path: Option<String>,
    pub tag_prefix: String,
    pub tag: String,
    pub current: Version,
    pub next: Version,
    pub prev_tag: Option<String>,
    pub parsed_commits: Option<Vec<conventional::ConventionalCommit>>,
    pub rationale: Option<conventional::BumpRationale>,
    pub releasable: bool,
}

/// Resolves version, previous tag, pathspec commits, and tag name for `--package <NAME>`.
pub(super) fn resolve_independent_target(
    config: &Config,
    repo: &Path,
    package_name: &str,
    request: ComputeRequest<'_>,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<IndependentTarget, Error> {
    let unit = resolve_package_unit(config, package_name, plugin_manager)?;
    let all_units = list_package_units(config, plugin_manager)?;
    resolve_one_unit(config, repo, &unit, &all_units, request, plugin_manager)
}

/// Computes `PackagePlan` entries for every workspace package in preview mode without `--package`.
pub(super) fn preview_all_packages(
    config: &Config,
    repo: &Path,
    request: ComputeRequest<'_>,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<(Vec<PackagePlan>, bool), Error> {
    if config.workspace.release_units != ReleaseUnits::Independent {
        return Ok((Vec::new(), false));
    }
    let all_units = list_package_units(config, plugin_manager)?;
    let mut plans = Vec::with_capacity(all_units.len());
    let mut any_releasable = false;
    for unit in &all_units {
        let target = resolve_one_unit(config, repo, unit, &all_units, request, plugin_manager)?;
        any_releasable |= target.releasable;
        plans.push(PackagePlan {
            name: target.unit_name,
            manifest: relative(&target.manifest_path, repo),
            from: target.current.to_string(),
            to: target.next.to_string(),
            tag: target.tag,
        });
    }
    Ok((plans, any_releasable))
}

/// Rejects independent-mode `bump` invocations that omit `--package <NAME>`.
pub(super) fn require_package_for_write(
    config: &Config,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<(), Error> {
    if config.workspace.release_units != ReleaseUnits::Independent {
        return Ok(());
    }
    Err(missing_package_error(config, "cutver release bump", plugin_manager)?)
}

fn resolve_one_unit(
    config: &Config,
    repo: &Path,
    unit: &PackageUnit<'_>,
    all_units: &[PackageUnit<'_>],
    request: ComputeRequest<'_>,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<IndependentTarget, Error> {
    let (_editor, _content, current, _inherited) = read_effective_manifest(config, unit.manifest, plugin_manager)?;
    let prev_tag = if request.first_release {
        None
    } else {
        git::latest_tag(repo, Some(&unit.tag_prefix))?
    };
    let raw_commits = package_commits_since(repo, unit, all_units, prev_tag.as_deref())?;
    let messages: Vec<String> = raw_commits.into_iter().map(|c| c.message).collect();
    let (deduced_rationale, parsed) = conventional::parse_and_deduce_with_rationale(&messages);

    let (next, rationale) = if request.promote_only {
        let target = request.channel.unwrap_or(&Channel::Stable);
        (semver_bump::promote(&current, target)?, Some(deduced_rationale))
    } else if request.first_release {
        let next = match request.channel {
            Some(ch) => semver_bump::apply_channel(&current, ch),
            None => current.clone(),
        };
        (next, None)
    } else {
        let (bump_semver, rat) = match request.level {
            BumpLevel::Patch => (Bump::Patch, None),
            BumpLevel::Minor => (Bump::Minor, None),
            BumpLevel::Major => (Bump::Major, None),
            BumpLevel::Auto => (deduced_rationale.level, Some(deduced_rationale)),
        };
        let no_level_named = matches!(request.level, BumpLevel::Auto);
        let next = if request.channel.is_some_and(Channel::is_stable) && no_level_named && current.pre.is_empty() {
            current.clone()
        } else {
            on_channel(&current, semver_bump::bump(&current, bump_semver), request.channel)?
        };
        (next, rat)
    };

    let no_op = next == current && !request.first_release;
    let releasable = if request.first_release || request.promote_only {
        true
    } else if no_op {
        false
    } else {
        match &prev_tag {
            Some(tag) if *tag == unit.tag_for(&current) => !messages.is_empty(),
            Some(_) | None => true,
        }
    };
    let tag = unit.tag_for(&next);
    let changelog_path = unit.changelog_path(config).map(str::to_string);

    Ok(IndependentTarget {
        unit_name: unit.name.clone(),
        manifest_path: unit.manifest.path.to_string(),
        changelog_path,
        tag_prefix: unit.tag_prefix.clone(),
        tag,
        current,
        next,
        prev_tag,
        parsed_commits: Some(parsed),
        rationale,
        releasable,
    })
}
