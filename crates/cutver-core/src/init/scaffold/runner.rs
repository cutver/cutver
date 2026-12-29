//! The `cutver init` workflow: discover the workspace, then write the scaffold it configures.
//!
//! It renders nothing (#438, S8). What a run found and wrote comes back as [`InitOutcome`], and the
//! CLI layer renders that value on the channel the invocation asked for: the human summary and the
//! `--json` object are two readers of one run, so they cannot disagree about what it discovered or
//! wrote, and a library consumer reading the same value inherits no stdout at all.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

use super::config_gen::{generate_fresh_config, update_existing_config};
use super::templates::{DEFAULT_RELEASE_TEMPLATE, DEFAULT_TEMPLATE_PATH, STARTER_CHANGELOG};
use crate::init::discovery::{DiscoveredKind, DiscoveredManifest, DiscoveryResult, discover_project};
use crate::warnings::WarningSink;

/// Errors that can occur during the initialization workflow.
#[derive(Debug, Error)]
pub enum InitError {
    #[error(
        "cutver.toml already exists at '{path}'.\n  To discover and add new manifests without overwriting existing settings:\n    cutver config init --update\n  To overwrite the existing configuration:\n    cutver config init --force"
    )]
    AlreadyExists { path: String },

    #[error("cannot update: '{path}' does not exist.\n  Run 'cutver config init' to generate a new configuration.")]
    NotFoundForUpdate { path: String },

    #[error("failed to read existing '{path}': {source}")]
    ReadConfig { path: String, source: io::Error },

    #[error("failed to parse existing '{path}': {source}")]
    ParseConfig { path: String, source: toml_edit::TomlError },

    #[error("failed to discover manifests in '{path}': {source}")]
    Discovery { path: String, source: io::Error },

    #[error("failed to write '{path}': {source}")]
    WriteFile { path: String, source: crate::atomic::Error },

    #[error("io error: {0}")]
    Io(#[from] io::Error),
}

/// Returns a human-readable description of a discovered manifest kind.
pub fn describe_kind(kind: &DiscoveredKind) -> &'static str {
    match kind {
        DiscoveredKind::CargoPackage => "cargo-package",
        DiscoveredKind::GoModule => "go-module",
        DiscoveredKind::Json { .. } => "json: version",
        DiscoveredKind::Gradle { .. } => "gradle",
        DiscoveredKind::Pyproject => "pyproject",
    }
}

/// Executes the initialization workflow: discovers workspace manifests and writes `cutver.toml`.
///
/// `dry_run` rehearses it: the same discovery and the same plan, and no file written (ADR-0006 rule 1).
/// The refusals still stand — a rehearsal of a run that would refuse reports the same refusal, because
/// the user is reading the plan of that run.
///
/// `warnings` is the invocation's sink (`cutver::warnings::WarningSink`): an `--update` scans the
/// document it already parsed, and the sentence that scan produces is reported through the value the
/// CLI built for this run (#438, S7).
///
/// The return value is the run, not a report of it: which channel the reader sees is the caller's
/// decision, and this function knows of no channel (#438, S8).
pub fn run_init(
    warnings: &WarningSink,
    path: Option<PathBuf>,
    update: bool,
    force: bool,
    no_template: bool,
    dry_run: bool,
) -> Result<InitOutcome, InitError> {
    let target_dir = resolve_target_dir(path)?;
    let discovery = discover_project(&target_dir).map_err(|source| InitError::Discovery {
        path: target_dir.display().to_string(),
        source,
    })?;

    if update {
        return update_run(warnings, &target_dir, discovery, dry_run);
    }
    fresh_run(&target_dir, discovery, force, no_template, dry_run)
}

/// The directory a run works on: the one it was given, resolved against the process directory when it
/// is relative, or the process directory itself when it was given none.
fn resolve_target_dir(path: Option<PathBuf>) -> Result<PathBuf, InitError> {
    let Some(given) = path else {
        return Ok(std::env::current_dir()?);
    };
    if !given.is_relative() {
        return Ok(given);
    }
    Ok(std::env::current_dir()?.join(given))
}

/// The `--update` shape: append the manifests the document does not declare yet, and write nothing
/// else. Every refusal comes before the write, so a refused run leaves the document byte for byte.
fn update_run(
    warnings: &WarningSink,
    target_dir: &Path,
    discovery: DiscoveryResult,
    dry_run: bool,
) -> Result<InitOutcome, InitError> {
    let config_path = target_dir.join("cutver.toml");
    if !config_path.is_file() {
        return Err(InitError::NotFoundForUpdate {
            path: config_path.display().to_string(),
        });
    }
    let (added, primary) = update_existing_config(warnings, &config_path, &discovery.manifests, dry_run)?;
    // An update that appended nothing wrote nothing, so the outcome reports no file instead of
    // claiming a configuration it never touched. A rehearsal of an update that would append reports
    // the configuration it would change, in the same list, with `dry_run` saying so.
    let written = if added.is_empty() {
        Vec::new()
    } else {
        vec!["cutver.toml".to_string()]
    };
    Ok(InitOutcome {
        manifests: discovery.manifests,
        primary,
        written,
        target_dir: target_dir.to_path_buf(),
        kind: InitKind::Updated { added },
        dry_run,
    })
}

/// The scaffold shape: a new configuration, a starter changelog when there is none, and the release
/// template unless the run asked for none.
fn fresh_run(
    target_dir: &Path,
    discovery: DiscoveryResult,
    force: bool,
    no_template: bool,
    dry_run: bool,
) -> Result<InitOutcome, InitError> {
    let config_path = target_dir.join("cutver.toml");
    if config_path.exists() && !force {
        return Err(InitError::AlreadyExists {
            path: config_path.display().to_string(),
        });
    }

    let config_content = generate_fresh_config(&discovery, no_template);
    if !dry_run {
        write(&config_path, config_content.as_bytes())?;
    }

    let mut written = vec!["cutver.toml".to_string()];
    let changelog_path = target_dir.join("CHANGELOG.md");
    if !changelog_path.exists() {
        if !dry_run {
            write(&changelog_path, STARTER_CHANGELOG.as_bytes())?;
        }
        written.push("CHANGELOG.md".to_string());
    }

    let template_path = target_dir.join(DEFAULT_TEMPLATE_PATH);
    if !no_template && (!template_path.exists() || force) {
        if !dry_run {
            scaffold_template_dir(&template_path)?;
            write(&template_path, DEFAULT_RELEASE_TEMPLATE.as_bytes())?;
        }
        written.push(DEFAULT_TEMPLATE_PATH.to_string());
    }

    // The first manifest a fresh configuration declares is its source of truth, which is the one its
    // own comment names.
    let primary = discovery.manifests.first().map(|manifest| manifest.path.clone());
    Ok(InitOutcome {
        manifests: discovery.manifests,
        primary,
        written,
        target_dir: target_dir.to_path_buf(),
        kind: InitKind::Fresh,
        dry_run,
    })
}

/// Creates the directory the release template lives in, which a project root does not have yet.
fn scaffold_template_dir(template_path: &Path) -> Result<(), InitError> {
    let Some(parent) = template_path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent)?;
    Ok(())
}

/// Writes one scaffold file, naming it in the error so the caller can report which write failed.
fn write(path: &Path, content: &[u8]) -> Result<(), InitError> {
    crate::atomic::write_atomic(path, content).map_err(|source| InitError::WriteFile {
        path: path.display().to_string(),
        source,
    })
}

/// What one `cutver init` run found and did (#438, S8).
///
/// Every fact either channel needs is here, and none of them is a rendered byte: a JSON wrapper reads
/// the lists, a human reads the summary the CLI builds from the same lists, and a library consumer of
/// `cutver` reads them directly instead of parsing the summary.
///
/// `written` holds the files *this* run wrote, relative to the target directory with forward slashes.
/// An `--update` writes no scaffold, so its list carries nothing but the configuration it appended
/// to: the value never claims a file the run did not create. Under `--dry-run` the same list carries
/// the plan instead, and `dry_run` is what says no file was touched — the shape the release tail
/// already uses for a rehearsed `publish` (S5), so one value with one flag describes both a plan and
/// a result.
#[derive(Debug)]
pub struct InitOutcome {
    /// The manifests discovery found, in the order the configuration declares them.
    pub manifests: Vec<DiscoveredManifest>,
    /// The primary source of truth, spelled as the configuration spells it; `None` when nothing was
    /// detected.
    pub primary: Option<String>,
    /// The files this run wrote, or would write under `--dry-run`.
    pub written: Vec<String>,
    /// The directory the run inspected and initialized.
    pub target_dir: PathBuf,
    /// What separates a scaffold from an update.
    pub kind: InitKind,
    /// Whether the run rehearsed instead of writing.
    pub dry_run: bool,
}

/// The two shapes one `init` run takes.
#[derive(Debug)]
pub enum InitKind {
    /// A new configuration, with the scaffold around it.
    Fresh,
    /// An append to a configuration that already existed, carrying the manifests it added.
    Updated { added: Vec<DiscoveredManifest> },
}
