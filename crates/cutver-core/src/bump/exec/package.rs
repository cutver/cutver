//! Per-package release unit resolution for `[workspace] release_units = "independent"` (ADR-0017 Phase 3).

use std::path::Path;
use std::sync::Arc;

use semver::Version;

use crate::bump::Error;
use crate::config::{Config, Manifest, ManifestKind, ReleaseUnits};
use crate::git;
use crate::plugin::PluginManager;

/// One independently releasable package unit resolved from `cutver.toml` and its manifest adapter.
#[derive(Debug, Clone)]
pub(crate) struct PackageUnit<'a> {
    pub name: String,
    pub manifest: &'a Manifest,
    pub tag_prefix: String,
    pub tag_template: Option<&'a str>,
    pub config_tag_prefix: &'a str,
}

impl<'a> PackageUnit<'a> {
    /// Renders the Git tag name for `version`.
    pub(crate) fn tag_for(&self, version: &Version) -> String {
        match self.tag_template {
            Some(template) => template
                .replace("{package}", &self.name)
                .replace("{tag_prefix}", self.config_tag_prefix)
                .replace("{version}", &version.to_string()),
            None => format!("{}-{}{}", self.name, self.config_tag_prefix, version),
        }
    }

    /// Returns the per-package changelog path if declared, else the repository changelog path.
    pub(crate) fn changelog_path<'b>(&'b self, config: &'b Config) -> Option<&'b str> {
        self.manifest.changelog.as_deref().or(config.changelog.path.as_deref())
    }
}

/// Computes the tag prefix preceding `{version}` for tag discovery.
pub(crate) fn tag_prefix_for(name: &str, config_tag_prefix: &str, tag_template: Option<&str>) -> String {
    let Some(template) = tag_template else {
        return format!("{name}-{config_tag_prefix}");
    };
    let expanded = template
        .replace("{package}", name)
        .replace("{tag_prefix}", config_tag_prefix);
    match expanded.split_once("{version}") {
        Some((before, _after)) => before.to_string(),
        None => format!("{name}-{config_tag_prefix}"),
    }
}

/// Lists every releasable package unit in declaration order.
pub(crate) fn list_package_units<'a>(
    config: &'a Config,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<Vec<PackageUnit<'a>>, Error> {
    let mut units = Vec::new();
    let tag_template = config.workspace.tag_template.as_deref();
    for manifest in &config.manifest {
        if matches!(manifest.kind, ManifestKind::Template { .. }) {
            continue;
        }
        let name = resolve_manifest_package_name(manifest, &config.root_dir, plugin_manager)?;
        let Some(name) = name else {
            continue;
        };
        let tag_prefix = tag_prefix_for(&name, &config.git.tag_prefix, tag_template);
        units.push(PackageUnit {
            name,
            manifest,
            tag_prefix,
            tag_template,
            config_tag_prefix: &config.git.tag_prefix,
        });
    }
    Ok(units)
}

/// Resolves `--package <NAME>` strictly when `[workspace] release_units = "independent"`.
pub(crate) fn resolve_package_unit<'a>(
    config: &'a Config,
    package_name: &str,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<PackageUnit<'a>, Error> {
    if config.workspace.release_units != ReleaseUnits::Independent {
        return Err(Error::WorkspaceGraph(format!(
            "`--package {package_name}` requires `[workspace] release_units = \"independent\"` in cutver.toml\n  Where: CLI `--package` flag\n  Fix: set `[workspace] release_units = \"independent\"` in cutver.toml, or omit `--package` for lockstep releases."
        )));
    }
    let units = list_package_units(config, plugin_manager)?;
    let available: Vec<String> = units.iter().map(|u| u.name.clone()).collect();
    units.into_iter().find(|u| u.name == package_name).ok_or_else(|| {
            let list = if available.is_empty() {
                "(none declared)".to_string()
            } else {
                available.join(", ")
            };
            Error::WorkspaceGraph(format!(
                "unknown package '{package_name}'\n  Where: `--package {package_name}`\n  Fix: choose one of the declared workspace packages: {list}."
            ))
        })
}

/// Returns an actionable error refusing an independent `bump` or `publish` missing `--package`.
pub(crate) fn missing_package_error(
    config: &Config,
    command: &str,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<Error, Error> {
    let units = list_package_units(config, plugin_manager)?;
    let available: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
    let list = if available.is_empty() {
        "(none declared)".to_string()
    } else {
        available.join(", ")
    };
    Ok(Error::WorkspaceGraph(format!(
        "`{command}` requires `--package <NAME>` when `[workspace] release_units = \"independent\"`\n  Where: [workspace] in cutver.toml\n  Fix: pass `--package <NAME>` with one of: {list}."
    )))
}

/// Selects commits owned by `unit` since `previous_tag`, honoring nested package exclusions.
pub(crate) fn package_commits_since(
    repo: &Path,
    unit: &PackageUnit<'_>,
    all_units: &[PackageUnit<'_>],
    previous_tag: Option<&str>,
) -> Result<Vec<git::RawCommit>, Error> {
    let pairs: Vec<(&str, &Path)> = all_units
        .iter()
        .map(|u| (u.name.as_str(), u.manifest.path.as_path()))
        .collect();
    let selection = git::commits_by_package_with_range(repo, previous_tag, "HEAD", &pairs, None)?;
    Ok(selection
        .packages
        .into_iter()
        .find(|p| p.package == unit.name)
        .map(|p| p.commits)
        .unwrap_or_default())
}

/// Returns the default commit message for an independent package release unless customized.
pub(crate) fn package_commit_message(template: &str, tag: &str) -> Option<String> {
    if template == "chore(release): v{{ version }}" || template == "chore(release): v{version}" {
        return Some(format!("chore(release): {tag}"));
    }
    None
}

fn resolve_manifest_package_name(
    manifest: &Manifest,
    _root_dir: &Path,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<Option<String>, Error> {
    if let Some(package) = &manifest.package {
        return Ok(Some(package.as_str().to_string()));
    }
    let content = crate::bump::exec::command::read(&manifest.path)?;
    let editor =
        crate::manifest::editor_for_with_manager(manifest, plugin_manager).map_err(|source| Error::Manifest {
            path: manifest.path.to_string(),
            source,
        })?;
    let declared = editor.read_dependencies(&content).map_err(|source| Error::Manifest {
        path: manifest.path.to_string(),
        source,
    })?;
    Ok(declared.and_then(|d| d.package_id))
}
