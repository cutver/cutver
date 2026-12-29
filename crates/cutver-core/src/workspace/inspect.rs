//! Imperative shell that builds a [`WorkspaceGraph`] strictly through [`ManifestEditor`].

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::sync::Arc;

use semver::Version;

use super::checks::{WorkspaceDiagnostics, evaluate_scoped};
use super::model::{DeclaredDependencies, InternalDependency, LockfileEntry, WorkspaceGraph, WorkspacePackage};
use super::req::normalize_pkg_alias;
use crate::bump::Error;
use crate::bump::exec::read_effective_manifest;
use crate::config::{Config, Manifest, VersioningMode};
use crate::manifest::ManifestEditor;
use crate::plugin::PluginManager;

/// Already-read manifest snapshot passed by callers (`doctor`, `plan`) so manifests and process
/// plugins are never read or spawned twice.
pub struct LoadedManifest<'a> {
    pub manifest: &'a Manifest,
    pub editor: &'a dyn ManifestEditor,
    pub content: &'a str,
    pub version: &'a Version,
    pub versioning: VersioningMode,
}

/// Inspects a workspace from disk and evaluates all read-only ADR-0017 Phase 1 guards.
pub fn inspect_workspace(
    config: &Config,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<WorkspaceDiagnostics, Error> {
    let mut opened = Vec::with_capacity(config.manifest.len());
    for manifest in &config.manifest {
        if matches!(manifest.kind, crate::config::ManifestKind::Template { .. }) {
            continue;
        }
        let (editor, content, version, _inherited) =
            read_effective_manifest(manifest, &config.root_dir, plugin_manager)?;
        opened.push((manifest, editor, content, version));
    }
    let loaded: Vec<LoadedManifest<'_>> = opened
        .iter()
        .map(|(manifest, editor, content, version)| LoadedManifest {
            manifest,
            editor: editor.as_ref(),
            content: content.as_str(),
            version,
            versioning: config.manifest_versioning(manifest),
        })
        .collect();
    analyze_loaded(&config.root_dir, &loaded)
}

/// Builds the workspace graph and runs all read-only checks over already-loaded manifests.
pub fn analyze_loaded(root_dir: &Path, loaded: &[LoadedManifest<'_>]) -> Result<WorkspaceDiagnostics, Error> {
    let mut packages = Vec::new();
    let mut raw_deps: Vec<(String, String, DeclaredDependencies)> = Vec::new();
    let mut lockfile_readers: BTreeMap<String, &dyn ManifestEditor> = BTreeMap::new();
    let mut lockfile_owners: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut alias_map: BTreeMap<String, String> = BTreeMap::new();

    for entry in loaded {
        let rel_path = relative_path(entry.manifest.path.as_str(), root_dir);
        let declared = entry
            .editor
            .read_dependencies(entry.content)
            .map_err(|source| Error::Manifest {
                path: entry.manifest.path.to_string(),
                source,
            })?;
        let pkg_id = entry
            .manifest
            .package
            .as_ref()
            .map(|p| p.as_str().to_string())
            .or_else(|| declared.as_ref().and_then(|d| d.package_id.clone()));
        for lock_rel in entry.editor.lockfile_paths() {
            lockfile_readers.entry(lock_rel.clone()).or_insert(entry.editor);
            if let Some(id) = &pkg_id {
                lockfile_owners.entry(lock_rel).or_default().insert(id.clone());
            }
        }
        let Some(declared) = declared else {
            continue;
        };
        let source_label = pkg_id.clone().unwrap_or_else(|| rel_path.clone());
        if let Some(id) = pkg_id {
            alias_map.entry(id.clone()).or_insert_with(|| id.clone());
            alias_map.entry(normalize_pkg_alias(&id)).or_insert_with(|| id.clone());
            if let Some(declared_id) = &declared.package_id {
                alias_map.entry(declared_id.clone()).or_insert_with(|| id.clone());
                alias_map
                    .entry(normalize_pkg_alias(declared_id))
                    .or_insert_with(|| id.clone());
            }
            packages.push(WorkspacePackage {
                id,
                manifest_path: rel_path.clone(),
                version: entry.version.clone(),
                versioning: entry.versioning,
            });
        }
        raw_deps.push((source_label, rel_path, declared));
    }

    let mut edges = Vec::new();
    for (from, from_manifest, declared) in raw_deps {
        for dep in declared.dependencies {
            let target = alias_map
                .get(&dep.name)
                .or_else(|| alias_map.get(&normalize_pkg_alias(&dep.name)));
            let Some(canonical_to) = target else {
                continue;
            };
            let declared_to = (dep.name != *canonical_to).then_some(dep.name);
            edges.push(InternalDependency {
                from: from.clone(),
                from_manifest: from_manifest.clone(),
                to: canonical_to.clone(),
                declared_to,
                requirement: dep.requirement,
                kind: dep.kind,
                optional: dep.optional,
            });
        }
    }

    let mut lockfiles = read_lockfiles(root_dir, &lockfile_readers)?;
    for (_path, entries) in &mut lockfiles {
        for entry in entries {
            if let Some(canonical) = alias_map
                .get(&entry.package)
                .or_else(|| alias_map.get(&normalize_pkg_alias(&entry.package)))
            {
                entry.package = canonical.clone();
            }
        }
    }
    let graph = WorkspaceGraph::new(packages, edges);
    Ok(evaluate_scoped(graph, &lockfiles, &lockfile_owners))
}

fn read_lockfiles(
    root_dir: &Path,
    readers: &BTreeMap<String, &dyn ManifestEditor>,
) -> Result<Vec<(String, Vec<LockfileEntry>)>, Error> {
    let mut found = Vec::new();
    for (rel_path, editor) in readers {
        let full_path = root_dir.join(rel_path);
        let content = match std::fs::read_to_string(&full_path) {
            Ok(text) => text,
            Err(source) if source.kind() == io::ErrorKind::NotFound => continue,
            Err(source) => {
                return Err(Error::Read {
                    path: rel_path.clone(),
                    source,
                });
            }
        };
        let Some(entries) = editor.read_lockfile(&content).map_err(|source| Error::Manifest {
            path: rel_path.clone(),
            source,
        })?
        else {
            continue;
        };
        found.push((rel_path.clone(), entries));
    }
    Ok(found)
}

fn relative_path(path: &str, root_dir: &Path) -> String {
    match Path::new(path).strip_prefix(root_dir) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.replace('\\', "/"),
    }
}
