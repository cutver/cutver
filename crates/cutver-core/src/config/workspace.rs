//! Workspace configuration, manifest glob expansion, and effective versioning mode.
//!
//! Independent per-package *releases* (`--package`, per-package tags) remain deferred per
//! ADR-0002; this module covers `[workspace] versioning`, `[[manifest]] glob`, and
//! per-member `versioning` overrides inside one repository release configuration.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

use super::artifact::Artifact;
use super::gates::Gates;
use super::git::Git;
use super::glob::{self, GlobError};
use super::hooks::Hooks;
use super::needs::Needs;
use super::path::{ManifestPath, PackageName};
use super::publish::Publish;
use super::release_notes::ReleaseNotes;
use super::types::{Changelog, Config, ConfigError, Manifest, ManifestKind, VersionSection};

/// How a manifest's version relates to the repository's primary version source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VersioningMode {
    /// Synchronized to the primary version source on every bump and checked for drift.
    #[default]
    Lockstep,
    /// Keeps its own version across repository bumps; validated by `doctor`, never rewritten.
    Independent,
}

/// How a workspace cuts releases: one shared repository release or independent per-package releases.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReleaseUnits {
    /// One shared repository version and tag per release (default, byte-compatible).
    #[default]
    Lockstep,
    /// Independent per-package releases selected via `--package <NAME>` (ADR-0017 Phase 3).
    Independent,
}

/// Optional `[workspace]` table in `cutver.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Workspace {
    /// Default versioning mode applied to non-primary manifests without an explicit override.
    #[serde(default)]
    pub versioning: VersioningMode,
    /// Release unit mode (`lockstep` default or `independent` for per-package `--package` releases).
    #[serde(default)]
    pub release_units: ReleaseUnits,
    /// Optional per-package tag template requiring `{package}` and `{version}` placeholders.
    #[serde(default)]
    pub tag_template: Option<String>,
}

/// Errors produced while parsing, expanding, or validating workspace declarations.
#[derive(Debug, Error)]
pub enum WorkspaceConfigError {
    #[error(
        "manifest declares both path = '{path}' and glob = '{glob}'\n  Where: [[manifest]] in cutver.toml\n  Fix: keep either 'path' for one file or 'glob' for a pattern, not both."
    )]
    ManifestPathAndGlob { path: String, glob: String },
    #[error(
        "manifest glob '{pattern}' escapes the workspace root '{root}'\n  Where: [[manifest]] in cutver.toml\n  Fix: use a workspace-relative glob without a leading separator, drive letter, or '..'."
    )]
    ManifestGlobEscapes { pattern: String, root: String },
    #[error(
        "failed to read '{path}' while expanding manifest glob '{pattern}': {source}\n  Where: [[manifest]] in cutver.toml\n  Fix: make the directory readable and re-run."
    )]
    ManifestGlobRead {
        pattern: String,
        path: String,
        #[source]
        source: io::Error,
    },
    #[error(
        "manifest glob '{pattern}' matched no files\n  Where: [[manifest]] in cutver.toml\n  Fix: fix the pattern or remove the unused [[manifest]] entry."
    )]
    ManifestGlobNoMatches { pattern: String },
    #[error(
        "manifest glob '{pattern}' cannot set primary = true\n  Where: [[manifest]] in cutver.toml\n  Fix: declare the primary manifest with an explicit 'path' entry instead."
    )]
    PrimaryOnManifestGlob { pattern: String },
    #[error(
        "manifest glob '{pattern}' cannot set package = '{package}'\n  Where: [[manifest]] in cutver.toml\n  Fix: package names must be unique; declare named packages with explicit 'path' entries."
    )]
    PackageOnManifestGlob { pattern: String, package: String },
    #[error(
        "manifest glob '{pattern}' cannot use kind = \"template\"\n  Where: [[manifest]] in cutver.toml\n  Fix: declare each template sink with an explicit 'path' entry."
    )]
    TemplateOnManifestGlob { pattern: String },
    #[error(
        "primary manifest '{path}' cannot set versioning = \"independent\"\n  Where: [[manifest]] in cutver.toml\n  Fix: remove versioning = \"independent\" from the primary version source or pick another primary."
    )]
    PrimaryManifestIndependent { path: String },
    #[error(
        "template sink '{path}' cannot set versioning = \"independent\"\n  Where: [[manifest]] in cutver.toml\n  Fix: template sinks render from the release version; remove versioning = \"independent\"."
    )]
    TemplateManifestIndependent { path: String },
    #[error(
        "invalid `[workspace] tag_template = \"{template}\"`\n  Where: [workspace] in cutver.toml\n  Fix: include both '{{package}}' and '{{version}}' placeholders (for example \"{{package}}-{{tag_prefix}}{{version}}\")."
    )]
    InvalidTagTemplate { template: String },
}

impl Config {
    /// Effective versioning mode for `manifest`.
    ///
    /// The primary version source and template sinks always follow lockstep because the
    /// primary supplies the release version and a template sink renders from it.
    pub fn manifest_versioning(&self, manifest: &Manifest) -> VersioningMode {
        if manifest.path == self.version.current_source {
            return VersioningMode::Lockstep;
        }
        if matches!(manifest.kind, ManifestKind::Template { .. }) {
            return VersioningMode::Lockstep;
        }
        manifest.versioning.unwrap_or(self.workspace.versioning)
    }
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    #[serde(default)]
    path: Option<ManifestPath>,
    #[serde(default)]
    glob: Option<String>,
    #[serde(default)]
    package: Option<PackageName>,
    #[serde(default)]
    primary: bool,
    #[serde(default)]
    versioning: Option<VersioningMode>,
    #[serde(default)]
    changelog: Option<String>,
    #[serde(flatten)]
    kind: ManifestKind,
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    #[serde(default)]
    version: VersionSection,
    #[serde(default)]
    workspace: Workspace,
    #[serde(default)]
    manifest: Vec<RawManifest>,
    #[serde(default)]
    artifact: Vec<Artifact>,
    #[serde(default)]
    gates: Gates,
    #[serde(default)]
    needs: Needs,
    #[serde(default)]
    changelog: Changelog,
    #[serde(default)]
    git: Git,
    #[serde(default)]
    release_notes: ReleaseNotes,
    #[serde(default)]
    hooks: Hooks,
    #[serde(default)]
    publish: Publish,
    #[serde(default)]
    plugins: HashMap<crate::plugin::PluginName, crate::plugin::PluginConfig>,
}

/// Parses `cutver.toml` directly so `toml::de::Error` preserves line/column spans,
/// then expands any `[[manifest]] glob` entries against `root_dir`.
///
/// Explicit `path` entries take precedence over matching globs so a member can carry
/// `primary = true`, `package = "..."`, or a `versioning` override without colliding
/// with a broad pattern. Two globs matching the same unclaimed path remain duplicates
/// so [`super::validation::validate`] rejects them.
pub(crate) fn parse_and_expand(text: &str, root_dir: &Path) -> Result<Config, ConfigError> {
    let raw: RawConfig = toml::from_str(text)?;
    let explicit_paths = collect_explicit_paths(&raw.manifest, root_dir);
    let mut manifests = Vec::with_capacity(raw.manifest.len());
    for entry in raw.manifest {
        expand_entry(entry, root_dir, &explicit_paths, &mut manifests)?;
    }
    Ok(Config {
        root_dir: PathBuf::new(),
        version: raw.version,
        workspace: raw.workspace,
        manifest: manifests,
        artifact: raw.artifact,
        gates: raw.gates,
        needs: raw.needs,
        preflight: Vec::new(),
        preflight_default_timeout: None,
        deprecations: Vec::new(),
        changelog: raw.changelog,
        git: raw.git,
        release_notes: raw.release_notes,
        hooks: raw.hooks,
        publish: raw.publish,
        plugins: raw.plugins,
    })
}

/// Validates workspace-level constraints after `current_source` has been deduced.
pub(crate) fn validate(config: &Config) -> Result<(), ConfigError> {
    if let Some(template) = config.workspace.tag_template.as_deref()
        && (!template.contains("{package}") || !template.contains("{version}"))
    {
        return Err(WorkspaceConfigError::InvalidTagTemplate {
            template: template.to_string(),
        }
        .into());
    }
    for manifest in &config.manifest {
        if manifest.versioning != Some(VersioningMode::Independent) {
            continue;
        }
        if manifest.path == config.version.current_source {
            return Err(WorkspaceConfigError::PrimaryManifestIndependent {
                path: manifest.path.to_string(),
            }
            .into());
        }
        if matches!(manifest.kind, ManifestKind::Template { .. }) {
            return Err(WorkspaceConfigError::TemplateManifestIndependent {
                path: manifest.path.to_string(),
            }
            .into());
        }
    }
    Ok(())
}

fn collect_explicit_paths(entries: &[RawManifest], root_dir: &Path) -> HashSet<String> {
    entries
        .iter()
        .filter_map(|entry| entry.path.as_ref())
        .map(|path| relative_key(path.as_str(), root_dir))
        .collect()
}

fn expand_entry(
    entry: RawManifest,
    root_dir: &Path,
    explicit_paths: &HashSet<String>,
    out: &mut Vec<Manifest>,
) -> Result<(), ConfigError> {
    match (entry.path, entry.glob) {
        (Some(path), Some(glob)) => Err(WorkspaceConfigError::ManifestPathAndGlob {
            path: path.to_string(),
            glob,
        }
        .into()),
        (None, None) => Err(ConfigError::EmptyManifestPath),
        (Some(path), None) => {
            out.push(Manifest {
                path,
                package: entry.package,
                primary: entry.primary,
                versioning: entry.versioning,
                changelog: entry.changelog,
                kind: entry.kind,
            });
            Ok(())
        }
        (None, Some(pattern)) => expand_glob_entry(
            entry.package,
            entry.primary,
            entry.versioning,
            entry.kind,
            pattern,
            root_dir,
            explicit_paths,
            out,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn expand_glob_entry(
    package: Option<PackageName>,
    primary: bool,
    versioning: Option<VersioningMode>,
    kind: ManifestKind,
    pattern: String,
    root_dir: &Path,
    explicit_paths: &HashSet<String>,
    out: &mut Vec<Manifest>,
) -> Result<(), ConfigError> {
    if primary {
        return Err(WorkspaceConfigError::PrimaryOnManifestGlob { pattern }.into());
    }
    if let Some(package) = package {
        return Err(WorkspaceConfigError::PackageOnManifestGlob {
            pattern,
            package: package.to_string(),
        }
        .into());
    }
    if matches!(kind, ManifestKind::Template { .. }) {
        return Err(WorkspaceConfigError::TemplateOnManifestGlob { pattern }.into());
    }
    let matched = glob::expand(root_dir, &pattern).map_err(map_glob_error)?;
    if matched.is_empty() {
        return Err(WorkspaceConfigError::ManifestGlobNoMatches { pattern }.into());
    }
    for path in matched {
        let Ok(rel) = path.strip_prefix(root_dir) else {
            continue;
        };
        let key = normalize_relative(rel);
        if explicit_paths.contains(&key) {
            continue;
        }
        out.push(Manifest {
            path: ManifestPath::parse(key)?,
            package: None,
            primary: false,
            versioning,
            changelog: None,
            kind: kind.clone(),
        });
    }
    Ok(())
}

fn map_glob_error(err: GlobError) -> ConfigError {
    match err {
        GlobError::OutsideWorkspace { pattern, root } => {
            WorkspaceConfigError::ManifestGlobEscapes { pattern, root }.into()
        }
        GlobError::Read { pattern, path, source } => {
            WorkspaceConfigError::ManifestGlobRead { pattern, path, source }.into()
        }
    }
}

/// Resolves per-manifest `changelog` paths relative to `config.root_dir`.
pub(crate) fn resolve_manifest_changelogs(config: &mut Config) {
    let root = config.root_dir.clone();
    for m in &mut config.manifest {
        if let Some(ref mut path) = m.changelog {
            *path = super::discovery::resolve(&root, path);
        }
    }
}

fn relative_key(raw: &str, root_dir: &Path) -> String {
    let path = Path::new(raw);
    let stripped = if path.is_absolute() {
        path.strip_prefix(root_dir).unwrap_or(path)
    } else {
        path
    };
    normalize_relative(stripped)
}

fn normalize_relative(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    let mut trimmed = normalized.as_str();
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests;
