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

/// Applies ADR-0017 Phase 2 dependency constraint cascades across already-loaded manifests.
///
/// Reuses the exact editors and file bytes `compute` already loaded so no manifest or process
/// plugin is read or invoked twice.
pub(crate) fn apply_cascade(
    config: &Config,
    next: &Version,
    mut loaded: Vec<LoadedComputeEntry<'_>>,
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
    let updates = plan_cascade(&diag.graph, &bumped).map_err(|err| Error::WorkspaceGraph(err.to_string()))?;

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
                    &update.to_package,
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
