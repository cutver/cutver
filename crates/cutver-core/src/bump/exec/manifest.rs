use rayon::prelude::*;
use semver::Version;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::Arc;

use crate::atomic;
use crate::bump::exec::cascade::{ComputedManifests, LoadedComputeEntry, apply_cascade};
use crate::bump::exec::command::{read, read_existing};
use crate::bump::exec::transaction::MutationTransaction;
use crate::bump::{Change, Error, Touched};
use crate::changelog;
use crate::config::{Config, VersioningMode};
use crate::manifest;
use crate::plugin::PluginManager;

pub struct SourceEntry<'a> {
    pub manifest: &'a crate::config::Manifest,
    pub path: String,
}

impl<'a> std::ops::Deref for SourceEntry<'a> {
    type Target = crate::config::Manifest;

    fn deref(&self) -> &Self::Target {
        self.manifest
    }
}

/// Single source of truth for mapping `config.version.current_source` to its
/// manifest entry, editor, and current version. Used by both `run` and `doctor`
/// to eliminate the previously duplicated lookup and error-mapping blocks.
pub(crate) fn current_source<'a>(
    config: &'a Config,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<(SourceEntry<'a>, Box<dyn manifest::ManifestEditor>, Version), Error> {
    let (entry, editor, version, _content) = current_source_with_content(config, plugin_manager)?;
    Ok((entry, editor, version))
}

pub(crate) fn current_source_with_content<'a>(
    config: &'a Config,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<(SourceEntry<'a>, Box<dyn manifest::ManifestEditor>, Version, String), Error> {
    let entry = config.primary_manifest().ok_or_else(|| Error::Read {
        path: config.version.current_source.clone(),
        source: io::Error::new(io::ErrorKind::NotFound, "current_source manifest entry not found"),
    })?;
    let content = read(&entry.path)?;
    let editor = manifest::editor_for_with_manager(entry, plugin_manager).map_err(|e| Error::CurrentSource {
        path: entry.path.to_string(),
        source: e,
    })?;
    let version = if editor.uses_git_tag_version() {
        resolve_git_tag_version(config, entry, editor.as_ref(), &content)?
    } else {
        editor.read_version(&content).map_err(|e| Error::CurrentSource {
            path: entry.path.to_string(),
            source: e,
        })?
    };
    let source_entry = SourceEntry {
        manifest: entry,
        path: entry.path.to_string(),
    };
    Ok((source_entry, editor, version, content))
}

/// Reads a manifest's effective version, resolving Cargo `version.workspace = true`
/// from the nearest enclosing `Cargo.toml` inside `root_dir`.
pub(crate) fn read_effective_manifest(
    config: &Config,
    m: &crate::config::Manifest,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<(Box<dyn manifest::ManifestEditor>, String, Version, bool), Error> {
    let content = read(&m.path)?;
    let editor = manifest::editor_for_with_manager(m, plugin_manager).map_err(|e| Error::Manifest {
        path: m.path.to_string(),
        source: e,
    })?;
    if editor.uses_git_tag_version() {
        let version = resolve_git_tag_version(config, m, editor.as_ref(), &content)?;
        return Ok((editor, content, version, false));
    }
    let inherited = editor
        .inherits_workspace_version(&content)
        .map_err(|e| Error::Manifest {
            path: m.path.to_string(),
            source: e,
        })?;
    let version = if inherited {
        resolve_inherited_version(m.path.as_str(), &config.root_dir)?
    } else {
        editor.read_version(&content).map_err(|e| Error::Manifest {
            path: m.path.to_string(),
            source: e,
        })?
    };
    Ok((editor, content, version, inherited))
}

fn resolve_git_tag_version(
    config: &Config,
    m: &crate::config::Manifest,
    editor: &dyn manifest::ManifestEditor,
    content: &str,
) -> Result<Version, Error> {
    let prefix = if config.workspace.release_units == crate::config::ReleaseUnits::Independent {
        let name = match &m.package {
            Some(pkg) => Some(pkg.as_str().to_string()),
            None => editor
                .read_dependencies(content)
                .map_err(|source| Error::Manifest {
                    path: m.path.to_string(),
                    source,
                })?
                .and_then(|d| d.package_id),
        };
        match name {
            Some(pkg) => crate::bump::exec::package::tag_prefix_for(
                &pkg,
                &config.git.tag_prefix,
                config.workspace.tag_template.as_deref(),
            ),
            None => config.git.tag_prefix.as_str().to_string(),
        }
    } else {
        config.git.tag_prefix.as_str().to_string()
    };
    let latest = crate::git::latest_tag(&config.root_dir, Some(&prefix))?;
    let Some(tag) = latest else {
        return Ok(Version::new(0, 0, 0));
    };
    let stripped = tag.strip_prefix(&prefix).unwrap_or(tag.as_str());
    Version::parse(stripped).map_err(|e| Error::Manifest {
        path: m.path.to_string(),
        source: manifest::Error::InvalidVersion(tag, e),
    })
}

fn resolve_inherited_version(manifest_path: &str, root_dir: &Path) -> Result<Version, Error> {
    let own = Path::new(manifest_path);
    let mut current = own.parent();
    while let Some(dir) = current {
        if !dir.starts_with(root_dir) {
            break;
        }
        let candidate = dir.join("Cargo.toml");
        if candidate != own
            && let Some(version) = read_candidate_workspace_version(&candidate)?
        {
            return Ok(version);
        }
        if dir == root_dir {
            break;
        }
        current = dir.parent();
    }
    Err(Error::Manifest {
        path: manifest_path.to_string(),
        source: manifest::Error::WorkspaceInheritedVersion,
    })
}

fn read_candidate_workspace_version(candidate: &Path) -> Result<Option<Version>, Error> {
    let content = match std::fs::read_to_string(candidate) {
        Ok(text) => text,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(Error::Read {
                path: candidate.to_string_lossy().replace('\\', "/"),
                source,
            });
        }
    };
    manifest::cargo_toml::read_workspace_package_version(&content).map_err(|e| Error::Manifest {
        path: candidate.to_string_lossy().replace('\\', "/"),
        source: e,
    })
}

pub(crate) fn compute(
    config: &Config,
    next: &Version,
    context: Option<&changelog::ReleaseContext>,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<ComputedManifests, Error> {
    let computed: Vec<ComputeItem<'_>> = config
        .manifest
        .par_iter()
        .map(|m| compute_one(config, m, next, context, plugin_manager))
        .collect::<Result<Vec<_>, Error>>()?;
    let mut loaded = Vec::new();
    let mut templates = Vec::new();
    for item in computed {
        match item {
            ComputeItem::Loaded(entry) => loaded.push(entry),
            ComputeItem::Template(change) => templates.push(change),
        }
    }
    apply_cascade(config, next, loaded, templates)
}

enum ComputeItem<'a> {
    Loaded(LoadedComputeEntry<'a>),
    Template(Change),
}

fn compute_one<'a>(
    config: &Config,
    m: &'a crate::config::Manifest,
    next: &Version,
    context: Option<&changelog::ReleaseContext>,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<ComputeItem<'a>, Error> {
    let versioning = config.manifest_versioning(m);
    match versioning {
        VersioningMode::Independent => {
            let (editor, content, version, _inherited) = read_effective_manifest(config, m, plugin_manager)?;
            Ok(ComputeItem::Loaded(LoadedComputeEntry {
                manifest: m,
                editor,
                content,
                version,
                versioning,
                change: None,
            }))
        }
        VersioningMode::Lockstep => {
            if matches!(m.kind, crate::config::ManifestKind::Template { .. }) {
                return compute_template_sink(m, next, context, plugin_manager).map(ComputeItem::Template);
            }
            let (editor, content, old, inherited) = read_effective_manifest(config, m, plugin_manager)?;
            if inherited {
                return Ok(ComputeItem::Loaded(LoadedComputeEntry {
                    manifest: m,
                    editor,
                    content,
                    version: old,
                    versioning,
                    change: None,
                }));
            }
            let new = editor.write_version(&content, next).map_err(|e| Error::Manifest {
                path: m.path.to_string(),
                source: e,
            })?;
            let changed = content != new;
            Ok(ComputeItem::Loaded(LoadedComputeEntry {
                manifest: m,
                editor,
                content: content.clone(),
                version: old.clone(),
                versioning,
                change: Some(Change {
                    path: m.path.to_string(),
                    old,
                    original: Some(content),
                    new,
                    changed,
                }),
            }))
        }
    }
}

/// Renders one `kind = "template"` sink into a [`Change`] without reading a version from it.
///
/// `old` carries `next`: a sink has no version of its own, so the summary reports the version it was
/// generated for, and `changed` is what tells the pipeline whether a write is needed. A target that
/// does not exist yet is generated from scratch, with `original` empty so a rollback removes it
/// again: recreating a zero-byte file for something that was never there is a wrong restore, not a
/// safe one (#261).
fn compute_template_sink(
    m: &crate::config::Manifest,
    next: &Version,
    context: Option<&changelog::ReleaseContext>,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<Change, Error> {
    let path = m.path.to_string();
    let editor = manifest::editor_for_with_manager(m, plugin_manager).map_err(|e| Error::Manifest {
        path: path.clone(),
        source: e,
    })?;
    let Some(template_editor) = editor.as_template() else {
        return Err(Error::Manifest {
            path,
            source: manifest::Error::TemplateNeedsReleaseContext {
                path: m.path.to_string(),
            },
        });
    };
    let context = context.ok_or_else(|| Error::Manifest {
        path: path.clone(),
        source: manifest::Error::TemplateNeedsReleaseContext {
            path: m.path.to_string(),
        },
    })?;
    let new = template_editor.render(context).map_err(|e| Error::Manifest {
        path: path.clone(),
        source: e,
    })?;
    let original = read_existing(&path)?;
    let changed = original.as_deref().unwrap_or_default() != new;
    Ok(Change {
        path,
        old: next.clone(),
        original,
        new,
        changed,
    })
}

pub(crate) fn apply(
    computed: &[Change],
    target_versions: &BTreeMap<String, Version>,
    next: &Version,
    dry_run: bool,
    transaction: &mut MutationTransaction<'_>,
) -> Result<(Vec<Touched>, Vec<String>), Error> {
    let mut touched = Vec::new();
    let mut paths = Vec::new();
    for c in computed {
        let target = target_versions.get(&c.path).unwrap_or(next);
        touched.push(Touched {
            path: c.path.clone(),
            old: c.old.to_string(),
            new: target.to_string(),
        });
        if !c.changed {
            continue;
        }
        if !dry_run {
            transaction.record_backup(c.path.clone(), c.original.clone());
            atomic::write_atomic(&c.path, &c.new).map_err(|e| Error::WriteRollback {
                path: c.path.clone(),
                source: e,
                rollback: "transaction rollback on drop.".into(),
            })?;
        }
        paths.push(c.path.clone());
    }
    Ok((touched, paths))
}
