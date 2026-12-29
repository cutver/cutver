//! Atomic workspace dependency cascade applied purely in memory during `compute` (ADR-0017 Phase 2).

use std::collections::BTreeMap;
use std::path::Path;

use semver::Version;

use crate::bump::{Change, Error};
use crate::config::{Config, Manifest, VersioningMode};
use crate::manifest::ManifestEditor;
use crate::workspace::{CascadeUpdate, LoadedManifest, analyze_loaded, plan_cascade};

/// Manifest changes computed for a release together with each entry's truthful target version.
pub(crate) struct ComputedManifests {
    pub changes: Vec<Change>,
    pub target_versions: BTreeMap<String, Version>,
}

/// One already-read manifest passed from `compute` into the cascade planner.
pub(crate) struct LoadedComputeEntry<'a> {
    pub manifest: &'a Manifest,
    pub editor: Box<dyn ManifestEditor>,
    pub content: String,
    pub version: Version,
    pub versioning: VersioningMode,
    pub change: Option<Change>,
}

/// Computes changes for one independently released package plus its reverse-dependent cascades.
pub(crate) fn compute_for_package(
    config: &Config,
    target_manifest: &Manifest,
    target_package_id: &str,
    next: &Version,
    plugin_manager: Option<&std::sync::Arc<crate::plugin::PluginManager>>,
) -> Result<ComputedManifests, Error> {
    use crate::bump::exec::manifest::read_effective_manifest;
    use crate::config::ManifestKind;

    let mut loaded = Vec::with_capacity(config.manifest.len());
    for m in &config.manifest {
        if matches!(m.kind, ManifestKind::Template { .. }) {
            continue;
        }
        let (editor, content, version, _inherited) = read_effective_manifest(m, &config.root_dir, plugin_manager)?;
        let change = if m.path == target_manifest.path {
            let new = editor.write_version(&content, next).map_err(|source| Error::Manifest {
                path: m.path.to_string(),
                source,
            })?;
            let changed = content != new;
            Some(Change {
                path: m.path.to_string(),
                old: version.clone(),
                original: Some(content.clone()),
                new,
                changed,
            })
        } else {
            None
        };
        loaded.push(LoadedComputeEntry {
            manifest: m,
            editor,
            content,
            version,
            versioning: config.manifest_versioning(m),
            change,
        });
    }
    let bumped = BTreeMap::from([(target_package_id.to_string(), next.clone())]);
    apply_cascade_with_bumped(config, next, loaded, Vec::new(), &bumped)
}

/// Applies ADR-0017 Phase 2 dependency constraint cascades across already-loaded manifests.
///
/// Reuses the exact editors and file bytes `compute` already loaded so no manifest or process
/// plugin is read or invoked twice.
pub(crate) fn apply_cascade(
    config: &Config,
    next: &Version,
    loaded: Vec<LoadedComputeEntry<'_>>,
    template_changes: Vec<Change>,
) -> Result<ComputedManifests, Error> {
    let loaded_refs: Vec<LoadedManifest<'_>> = loaded
        .iter()
        .map(|entry| LoadedManifest {
            manifest: entry.manifest,
            editor: entry.editor.as_ref(),
            content: entry.content.as_str(),
            version: &entry.version,
            versioning: entry.versioning,
        })
        .collect();
    let diag = analyze_loaded(&config.root_dir, &loaded_refs)?;
    let bumped: BTreeMap<String, Version> = diag
        .graph
        .packages
        .iter()
        .filter(|pkg| pkg.versioning == VersioningMode::Lockstep && pkg.version != *next)
        .map(|pkg| (pkg.id.clone(), next.clone()))
        .collect();
    apply_cascade_with_bumped(config, next, loaded, template_changes, &bumped)
}

fn apply_cascade_with_bumped(
    config: &Config,
    next: &Version,
    mut loaded: Vec<LoadedComputeEntry<'_>>,
    template_changes: Vec<Change>,
    bumped: &BTreeMap<String, Version>,
) -> Result<ComputedManifests, Error> {
    let loaded_refs: Vec<LoadedManifest<'_>> = loaded
        .iter()
        .map(|entry| LoadedManifest {
            manifest: entry.manifest,
            editor: entry.editor.as_ref(),
            content: entry.content.as_str(),
            version: &entry.version,
            versioning: entry.versioning,
        })
        .collect();
    let diag = analyze_loaded(&config.root_dir, &loaded_refs)?;
    let updates = plan_cascade(&diag.graph, bumped).map_err(|err| Error::WorkspaceGraph(err.to_string()))?;

    let mut grouped: BTreeMap<String, Vec<CascadeUpdate>> = BTreeMap::new();
    for update in updates {
        grouped.entry(update.from_manifest.clone()).or_default().push(update);
    }

    let mut changes = Vec::with_capacity(loaded.len() + template_changes.len());
    let mut target_versions = BTreeMap::new();

    for entry in &mut loaded {
        let rel = relative_key(entry.manifest.path.as_str(), &config.root_dir);
        let path_str = entry.manifest.path.to_string();
        let entry_updates = grouped.remove(&rel).unwrap_or_default();
        if entry_updates.is_empty() {
            if let Some(change) = entry.change.take() {
                target_versions.insert(change.path.clone(), next.clone());
                changes.push(change);
            }
            continue;
        }
        let mut current_content = match &entry.change {
            Some(change) => change.new.clone(),
            None => entry.content.clone(),
        };
        for update in entry_updates {
            current_content = entry
                .editor
                .write_dependency_requirement(
                    &current_content,
                    update.declared_name(),
                    update.kind,
                    &update.current_requirement,
                    &update.next_requirement,
                )
                .map_err(|source| Error::Manifest {
                    path: path_str.clone(),
                    source,
                })?;
        }
        match entry.change.take() {
            Some(mut change) => {
                change.changed = change.original.as_deref() != Some(current_content.as_str());
                change.new = current_content;
                target_versions.insert(change.path.clone(), next.clone());
                changes.push(change);
            }
            None => {
                let changed = entry.content != current_content;
                target_versions.insert(path_str.clone(), entry.version.clone());
                changes.push(Change {
                    path: path_str,
                    old: entry.version.clone(),
                    original: Some(entry.content.clone()),
                    new: current_content,
                    changed,
                });
            }
        }
    }

    for change in template_changes {
        target_versions.insert(change.path.clone(), next.clone());
        changes.push(change);
    }

    Ok(ComputedManifests {
        changes,
        target_versions,
    })
}

fn relative_key(path: &str, root_dir: &Path) -> String {
    match Path::new(path).strip_prefix(root_dir) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.replace('\\', "/"),
    }
}
