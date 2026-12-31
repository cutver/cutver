//! Transactional `doctor --fix` remediation for lockstep manifest drift (ADR-0018).
//!
//! Strictly limited to deterministic, unambiguous lockstep manifest version updates. Never modifies
//! `Independent` workspace members, template sinks, Git history, tags, or release notes prose.

use crate::bump::exec::manifest::read_effective_manifest;
use crate::bump::exec::manifest_set::{apply_prepared, prepare_one};
use crate::bump::{Drift, Error, doctor_full};
use crate::config::{Config, ManifestKind, VersioningMode};

/// One lockstep manifest remediation planned or applied by `doctor --fix`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFix {
    pub path: String,
    pub from: String,
    pub to: String,
    pub applied: bool,
}

/// Complete outcome of [`doctor_fix`].
#[derive(Debug)]
pub struct DoctorFixOutcome {
    pub fixed: Vec<ManifestFix>,
    pub remaining_drift: Vec<Drift>,
    pub dry_run: bool,
}

/// Repairs lockstep manifest version drift atomically under `MutationTransaction`.
///
/// Phase 1 computes every surgical edit in memory before writing a single byte; Phase 2 writes all
/// edits through `write_atomic` with full RAII rollback. Never stages, commits, tags, or pushes.
pub fn doctor_fix(config: &Config, dry_run: bool) -> Result<DoctorFixOutcome, Error> {
    let diagnosis = doctor_full(config)?;
    let expected = diagnosis.source_version;
    let mut prepared = Vec::new();
    let mut remaining_drift = Vec::new();

    for drift in diagnosis.version_drift {
        let Some(manifest) = config.manifest.iter().find(|m| m.path.as_str() == drift.path) else {
            remaining_drift.push(drift);
            continue;
        };
        if matches!(manifest.kind, ManifestKind::Template { .. })
            || config.manifest_versioning(manifest) != VersioningMode::Lockstep
        {
            remaining_drift.push(drift);
            continue;
        }
        let (editor, content, actual, inherited) = read_effective_manifest(config, manifest, None)?;
        if inherited {
            remaining_drift.push(drift);
            continue;
        }
        prepared.push(prepare_one(manifest, editor.as_ref(), &content, &actual, &expected)?);
    }

    let applied = !dry_run && !prepared.is_empty();
    if applied {
        apply_prepared(&config.root_dir, &prepared)?;
    }

    let fixed = prepared
        .into_iter()
        .map(|edit| ManifestFix {
            path: edit.path,
            from: edit.from,
            to: edit.to,
            applied,
        })
        .collect();
    Ok(DoctorFixOutcome {
        fixed,
        remaining_drift,
        dry_run,
    })
}
