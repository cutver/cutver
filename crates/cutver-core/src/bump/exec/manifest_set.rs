//! Transactional surgical manifest version setter shared by `manifest set` and `doctor --fix`.

use std::path::Path;

use semver::Version;

use crate::atomic;
use crate::bump::Error;
use crate::bump::exec::command::read;
use crate::bump::exec::manifest::read_effective_manifest;
use crate::bump::exec::transaction::MutationTransaction;
use crate::config::{Config, Manifest, ManifestKind, VersioningMode};
use crate::manifest::ManifestEditor;

/// One planned or applied manifest version edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestSetEntry {
    pub path: String,
    pub from: String,
    pub to: String,
    pub applied: bool,
}

/// Outcome of [`set_manifest_versions`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestSetOutcome {
    pub target: String,
    pub dry_run: bool,
    pub entries: Vec<ManifestSetEntry>,
}

/// Planned edit held in memory during Phase 1 before any byte reaches disk.
pub(crate) struct PreparedEdit {
    pub path: String,
    pub from: String,
    pub to: String,
    pub original: String,
    pub updated: String,
}

/// Parses a SemVer version string (allowing an optional leading `v`).
pub fn parse_target_version(raw: &str) -> Result<Version, String> {
    Version::parse(raw.trim_start_matches('v')).map_err(|err| format!("invalid SemVer version '{raw}': {err}"))
}

/// Validates, computes in memory, and atomically applies `target` to matching non-template manifests.
///
/// When `path_filter` is `None`, targets every non-template `Lockstep` manifest. When `path_filter`
/// is `Some(path)`, fails closed if no declared non-template manifest matches that path.
pub fn set_manifest_versions(
    config: &Config,
    target: &Version,
    path_filter: Option<&Path>,
    dry_run: bool,
) -> Result<ManifestSetOutcome, Error> {
    let targets = select_targets(config, path_filter)?;
    let mut prepared = Vec::new();

    for manifest in targets {
        let (editor, content, current, inherited) = read_effective_manifest(config, manifest, None)?;
        if inherited || current == *target {
            continue;
        }
        prepared.push(prepare_one(manifest, editor.as_ref(), &content, &current, target)?);
    }

    let applied = !dry_run && !prepared.is_empty();
    if applied {
        apply_prepared(&config.root_dir, &prepared)?;
    }

    let entries = prepared
        .into_iter()
        .map(|edit| ManifestSetEntry {
            path: edit.path,
            from: edit.from,
            to: edit.to,
            applied,
        })
        .collect();
    Ok(ManifestSetOutcome {
        target: target.to_string(),
        dry_run,
        entries,
    })
}

fn select_targets<'a>(config: &'a Config, path_filter: Option<&Path>) -> Result<Vec<&'a Manifest>, Error> {
    let Some(filter) = path_filter else {
        return Ok(config
            .manifest
            .iter()
            .filter(|m| {
                !matches!(m.kind, ManifestKind::Template { .. })
                    && config.manifest_versioning(m) == VersioningMode::Lockstep
            })
            .collect());
    };
    let canonical_filter = resolve_candidate(&config.root_dir, filter);
    let matched: Vec<&Manifest> = config
        .manifest
        .iter()
        .filter(|m| {
            !matches!(m.kind, ManifestKind::Template { .. })
                && resolve_candidate(&config.root_dir, m.path.as_path()) == canonical_filter
        })
        .collect();
    if matched.is_empty() {
        return Err(Error::Read {
            path: filter.display().to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "path does not match any declared non-template manifest",
            ),
        });
    }
    Ok(matched)
}

fn resolve_candidate(root_dir: &Path, path: &Path) -> std::path::PathBuf {
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root_dir.join(path)
    };
    std::fs::canonicalize(&full).unwrap_or(full)
}

pub(crate) fn prepare_one(
    manifest: &Manifest,
    editor: &dyn ManifestEditor,
    content: &str,
    current: &Version,
    target: &Version,
) -> Result<PreparedEdit, Error> {
    let path = manifest.path.to_string();
    let updated = editor
        .write_version(content, target)
        .map_err(|source| Error::Manifest {
            path: path.clone(),
            source,
        })?;
    let original = read(&path)?;
    Ok(PreparedEdit {
        path,
        from: current.to_string(),
        to: target.to_string(),
        original,
        updated,
    })
}

pub(crate) fn apply_prepared(root_dir: &Path, prepared: &[PreparedEdit]) -> Result<(), Error> {
    let mut tx = MutationTransaction::new(root_dir);
    for edit in prepared {
        tx.record_backup(edit.path.clone(), Some(edit.original.clone()));
        if let Err(source) = atomic::write_atomic(&edit.path, edit.updated.as_bytes()) {
            let err = Error::WriteRollback {
                path: edit.path.clone(),
                source,
                rollback: "restored prior manifest contents".to_string(),
            };
            return Err(tx.abort(err));
        }
    }
    tx.commit();
    Ok(())
}
