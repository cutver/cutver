//! `cutver manifest list|check|set`: inspect, validate, and surgically update manifests (ADR-0023).

use std::path::Path;

use serde::Serialize;

use crate::bump::{self, parse_target_version, set_manifest_versions};
use crate::cli::args::ManifestCommands;
use crate::cli::machine::FailureCode;
use crate::cli::path::relativize_path;
use crate::config::{Config, Manifest, ManifestKind, VersioningMode};
use crate::contract::Versioned;
use crate::manifest;

use super::dispatch::print_error;

#[derive(Serialize)]
struct ManifestEntryDoc {
    path: String,
    kind: String,
    package: Option<String>,
    primary: bool,
    versioning: String,
    version: Option<String>,
}

#[derive(Serialize)]
struct ListDoc {
    manifests: Vec<ManifestEntryDoc>,
}

#[derive(Serialize)]
struct CheckDriftDoc {
    path: String,
    expected: String,
    actual: String,
}

#[derive(Serialize)]
struct CheckDoc {
    ok: bool,
    source_version: String,
    drift: Vec<CheckDriftDoc>,
}

#[derive(Serialize)]
struct SetEntryDoc {
    path: String,
    from: String,
    to: String,
    applied: bool,
}

#[derive(Serialize)]
struct SetDoc {
    target: String,
    dry_run: bool,
    changed: Vec<SetEntryDoc>,
}

pub fn run_manifest(config: &Config, command: ManifestCommands) -> i32 {
    match command {
        ManifestCommands::List { json } => run_list(config, json),
        ManifestCommands::Check { json } => run_check(config, json),
        ManifestCommands::Set {
            version,
            path,
            dry_run,
            json,
        } => run_set(config, &version, path.as_deref(), dry_run, json),
        ManifestCommands::Diff { version, package, json } => run_diff(config, &version, package.as_deref(), json),
    }
}

fn run_list(config: &Config, json: bool) -> i32 {
    let primary_path = config
        .primary_manifest()
        .map(|m| relativize_path(m.path.as_str(), Some(&config.root_dir)));
    let mut rows = Vec::with_capacity(config.manifest.len());
    for entry in &config.manifest {
        let rel = relativize_path(entry.path.as_str(), Some(&config.root_dir));
        let version = read_manifest_version(entry);
        rows.push(ManifestEntryDoc {
            primary: primary_path.as_deref() == Some(rel.as_str()),
            path: rel,
            kind: kind_label(&entry.kind).to_string(),
            package: entry.package.as_ref().map(|p| p.as_str().to_string()),
            versioning: versioning_label(config.manifest_versioning(entry)).to_string(),
            version,
        });
    }
    if json {
        return print_json(ListDoc { manifests: rows });
    }
    for row in &rows {
        let ver = row.version.as_deref().unwrap_or("-");
        let mark = if row.primary { " (primary)" } else { "" };
        println!("{} [{}] {} ({}){mark}", row.path, row.kind, ver, row.versioning);
    }
    0
}

fn read_manifest_version(entry: &Manifest) -> Option<String> {
    if matches!(entry.kind, ManifestKind::Template { .. }) {
        return None;
    }
    let content = std::fs::read_to_string(entry.path.as_str()).ok()?;
    let editor = manifest::editor_for(entry).ok()?;
    editor.read_version(&content).ok().map(|v| v.to_string())
}

fn versioning_label(mode: VersioningMode) -> &'static str {
    match mode {
        VersioningMode::Lockstep => "lockstep",
        VersioningMode::Independent => "independent",
    }
}

fn kind_label(kind: &ManifestKind) -> &'static str {
    match kind {
        ManifestKind::CargoPackage => "cargo-package",
        ManifestKind::GoModule => "go-module",
        ManifestKind::Json { .. } => "json",
        ManifestKind::Pyproject { .. } => "pyproject",
        ManifestKind::Gradle { .. } => "gradle",
        ManifestKind::Regex { .. } => "regex",
        ManifestKind::Plugin { .. } => "plugin",
        ManifestKind::Template { .. } => "template",
    }
}

fn run_check(config: &Config, json: bool) -> i32 {
    let diagnosis = match bump::doctor_full(config) {
        Ok(d) => d,
        Err(err) => {
            print_error(FailureCode::Doctor, err);
            return 1;
        }
    };
    let drift: Vec<CheckDriftDoc> = diagnosis
        .version_drift
        .iter()
        .map(|d| CheckDriftDoc {
            path: relativize_path(&d.path, Some(&config.root_dir)),
            expected: d.expected.clone(),
            actual: d.actual.clone(),
        })
        .collect();
    let ok = drift.is_empty();
    if json {
        let code = print_json(CheckDoc {
            ok,
            source_version: diagnosis.source_version.to_string(),
            drift,
        });
        return if code != 0 { code } else { if ok { 0 } else { 2 } };
    }
    if ok {
        println!("all lockstep manifests match {}", diagnosis.source_version);
        return 0;
    }
    for d in &drift {
        println!("{}: expected {}, found {}", d.path, d.expected, d.actual);
    }
    2
}

fn run_set(config: &Config, raw_version: &str, path: Option<&Path>, dry_run: bool, json: bool) -> i32 {
    let target = match parse_target_version(raw_version) {
        Ok(v) => v,
        Err(message) => {
            print_error(FailureCode::Config, message);
            return 1;
        }
    };
    let outcome = match set_manifest_versions(config, &target, path, dry_run) {
        Ok(outcome) => outcome,
        Err(err) => {
            print_error(FailureCode::Bump, err);
            return 1;
        }
    };
    let changed: Vec<SetEntryDoc> = outcome
        .entries
        .into_iter()
        .map(|e| SetEntryDoc {
            path: relativize_path(&e.path, Some(&config.root_dir)),
            from: e.from,
            to: e.to,
            applied: e.applied,
        })
        .collect();
    if json {
        return print_json(SetDoc {
            target: outcome.target,
            dry_run: outcome.dry_run,
            changed,
        });
    }
    if changed.is_empty() {
        println!("no manifest changes required for {}", outcome.target);
        return 0;
    }
    let verb = if outcome.dry_run { "would update" } else { "updated" };
    for entry in &changed {
        println!("{verb} {}: {} -> {}", entry.path, entry.from, entry.to);
    }
    0
}

#[derive(Serialize)]
struct DiffEntryDoc {
    path: String,
    unified: String,
}

#[derive(Serialize)]
struct DiffDoc {
    target: String,
    diffs: Vec<DiffEntryDoc>,
}

fn run_diff(config: &Config, raw_version: &str, package: Option<&str>, json: bool) -> i32 {
    let target = match parse_target_version(raw_version) {
        Ok(v) => v,
        Err(message) => {
            print_error(FailureCode::Config, message);
            return 1;
        }
    };
    let ports = crate::ports::EnginePorts::system().with_events(crate::cli::events::sink());
    let engine = crate::engine::CutverEngine::new(ports, crate::engine::PolicyEngine::default());
    let diffs = match engine.manifest_diff(config, &target, package) {
        Ok(diffs) => diffs,
        Err(err) => {
            print_error(FailureCode::Bump, err);
            return 1;
        }
    };
    let entries: Vec<DiffEntryDoc> = diffs
        .into_iter()
        .map(|d| DiffEntryDoc {
            path: relativize_path(&d.path.to_string_lossy(), Some(&config.root_dir)),
            unified: d.unified,
        })
        .collect();
    if json {
        return print_json(DiffDoc {
            target: target.to_string(),
            diffs: entries,
        });
    }
    if entries.is_empty() {
        println!("no manifest changes for {target}");
        return 0;
    }
    for entry in &entries {
        print!("{}", entry.unified);
    }
    0
}

fn print_json<T: Serialize>(doc: T) -> i32 {
    match serde_json::to_string(&Versioned::new(&doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(FailureCode::Doctor, format!("failed to render manifest JSON: {err}"));
            1
        }
    }
}
