//! Main initialization execution workflow and terminal reporting for `cutver init`.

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
        "cutver.toml already exists at '{path}'.\n  To discover and add new manifests without overwriting existing settings:\n    cutver init --update\n  To overwrite the existing configuration:\n    cutver init --force"
    )]
    AlreadyExists { path: String },

    #[error("cannot update: '{path}' does not exist.\n  Run 'cutver init' to generate a new configuration.")]
    NotFoundForUpdate { path: String },

    #[error("failed to read existing '{path}': {source}")]
    ReadConfig { path: String, source: io::Error },

    #[error("failed to parse existing '{path}': {source}")]
    ParseConfig { path: String, source: toml_edit::TomlError },

    #[error("failed to discover manifests in '{path}': {source}")]
    Discovery { path: String, source: io::Error },

    #[error("failed to write '{path}': {source}")]
    WriteFile { path: String, source: crate::atomic::Error },

    #[error("failed to render the JSON object: {source}")]
    Serialize {
        #[source]
        source: serde_json::Error,
    },

    #[error("io error: {0}")]
    Io(#[from] io::Error),
}

/// Returns a human-readable description of a discovered manifest kind.
pub fn describe_kind(kind: &DiscoveredKind) -> &'static str {
    match kind {
        DiscoveredKind::CargoPackage => "cargo-package",
        DiscoveredKind::Json { .. } => "json: version",
        DiscoveredKind::Gradle { .. } => "gradle",
        DiscoveredKind::Pyproject => "pyproject",
    }
}

/// Prints summary of initialized configuration and created files.
///
/// `dry_run` switches the same summary from the past to the conditional: `--dry-run` reports the files
/// the run would create and writes none of them (ADR-0006 rule 1), so the files are named under
/// `Would create files:` and the recommendation is the command that writes them, never the next steps
/// of a release — `cutver doctor` on a directory with no `cutver.toml` would fail, and a flag that
/// sends the reader into a failure it caused is worse than no flag.
pub fn print_fresh_summary(target_dir: &Path, discovery: &DiscoveryResult, created_files: &[String], dry_run: bool) {
    if discovery.manifests.is_empty() {
        println!(
            "⚠ {} cutver in {}\n",
            if dry_run { "Would initialize" } else { "Initialized" },
            target_dir.display()
        );
        println!("No package manifests were automatically discovered.");
        println!(
            "A starter configuration {} been created. Declare your manifests under [[manifest]].\n",
            if dry_run { "would have" } else { "has" }
        );
    } else {
        println!(
            "✔ {} cutver configuration in {}\n",
            if dry_run { "Would initialize" } else { "Initialized" },
            target_dir.display()
        );
        println!("Discovered manifests:");
        for (i, m) in discovery.manifests.iter().enumerate() {
            let primary_badge = if i == 0 { " [primary source of truth]" } else { "" };
            println!("  ✔ {} ({}){}", m.path, describe_kind(&m.kind), primary_badge);
        }
        println!();
    }

    println!(
        "{}",
        if dry_run {
            "Would create files:"
        } else {
            "Created files:"
        }
    );
    for f in created_files {
        println!("  ✔ {f}");
    }
    println!();

    if dry_run {
        print_plan_only("cutver init");
    } else {
        print_next_steps();
    }
}

/// Prints the summary of an `--update` that appended to an existing configuration.
pub fn print_update_summary(added: &[DiscoveredManifest], dry_run: bool) {
    if added.is_empty() {
        println!("ℹ cutver.toml is already up to date (no new manifests discovered).");
        return;
    }
    println!(
        "✔ {} cutver.toml with {} new manifest(s):\n",
        if dry_run { "Would update" } else { "Updated" },
        added.len()
    );
    for m in added {
        println!("  ✔ {} ({})", m.path, describe_kind(&m.kind));
    }
    println!();
    if dry_run {
        print_plan_only("cutver init --update");
    } else {
        print_next_steps();
    }
}

/// The last line of a rehearsal: that nothing was written, and the command that writes it.
fn print_plan_only(follow_up: &str) {
    println!("No files were written. Run '{follow_up}' to write them.");
}

/// The next steps `cutver init` prints, kept as data instead of loose `println!` calls so a test can
/// hold them to the flow the documentation recommends: read the plan before anything mutates, then cut
/// the release in two phases so the artifacts can be verified in between. A recommendation nobody
/// checks is how the first-run page and the first-run command drift apart.
pub const NEXT_STEPS: [&str; 7] = [
    "Next steps:",
    "  1. Validate your configuration:",
    "     cutver doctor",
    "  2. Read the release before it happens:",
    "     cutver plan",
    "  3. Cut it in two phases, so the artifacts can be verified in between:",
    "     cutver bump --defer-publish",
];

/// Prints actionable next steps for the user after initialization.
pub fn print_next_steps() {
    for line in NEXT_STEPS {
        println!("{line}");
    }
}

/// Executes the initialization workflow: discovers workspace manifests and writes `cutver.toml`.
///
/// `dry_run` rehearses it: the same discovery and the same plan, and no file written (ADR-0006 rule 1).
/// The refusals still stand — a rehearsal of a run that would refuse reports the same refusal, because
/// the user is reading the plan of that run.
///
/// `json` selects the machine channel: one compact object on stdout instead of the summary, both
/// describing the same run (#404 S4). The facts the object carries are threaded out of the workflow
/// as [`InitOutcome`] rather than printed where they are computed, so the two channels cannot
/// disagree about what the run found or wrote.
///
/// `warnings` is the invocation's sink (`cutver::warnings::WarningSink`): an `--update` scans the
/// document it already parsed, and the sentence that scan produces is reported through the value the
/// CLI built for this run (#438, S7).
pub fn run_init(
    warnings: &WarningSink,
    path: Option<PathBuf>,
    update: bool,
    force: bool,
    no_template: bool,
    dry_run: bool,
    json: bool,
) -> Result<(), InitError> {
    let target_dir = match path {
        Some(p) => {
            if p.is_relative() {
                std::env::current_dir()?.join(p)
            } else {
                p
            }
        }
        None => std::env::current_dir()?,
    };

    let config_path = target_dir.join("cutver.toml");
    let changelog_path = target_dir.join("CHANGELOG.md");
    let template_path = target_dir.join(DEFAULT_TEMPLATE_PATH);

    let discovery = discover_project(&target_dir).map_err(|e| InitError::Discovery {
        path: target_dir.display().to_string(),
        source: e,
    })?;

    let outcome = if update {
        if !config_path.is_file() {
            return Err(InitError::NotFoundForUpdate {
                path: config_path.display().to_string(),
            });
        }
        let (added, primary) = update_existing_config(warnings, &config_path, &discovery.manifests, dry_run)?;
        // An update that appended nothing wrote nothing, so the object reports no file instead of
        // claiming a configuration it never touched. A rehearsal of an update that would append
        // reports the configuration it would change, in the same key, with `dry_run` saying so.
        let written = if added.is_empty() {
            Vec::new()
        } else {
            vec!["cutver.toml".to_string()]
        };
        InitOutcome {
            discovery,
            primary,
            written,
            kind: InitKind::Updated { added },
            dry_run,
        }
    } else {
        if config_path.exists() && !force {
            return Err(InitError::AlreadyExists {
                path: config_path.display().to_string(),
            });
        }

        let config_content = generate_fresh_config(&discovery, no_template);
        if !dry_run {
            crate::atomic::write_atomic(&config_path, config_content.as_bytes()).map_err(|e| InitError::WriteFile {
                path: config_path.display().to_string(),
                source: e,
            })?;
        }

        let mut written = vec!["cutver.toml".to_string()];
        if !changelog_path.exists() {
            if !dry_run {
                crate::atomic::write_atomic(&changelog_path, STARTER_CHANGELOG.as_bytes()).map_err(|e| {
                    InitError::WriteFile {
                        path: changelog_path.display().to_string(),
                        source: e,
                    }
                })?;
            }
            written.push("CHANGELOG.md".to_string());
        }

        if !no_template && (!template_path.exists() || force) {
            if !dry_run {
                if let Some(parent) = template_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                crate::atomic::write_atomic(&template_path, DEFAULT_RELEASE_TEMPLATE.as_bytes()).map_err(|e| {
                    InitError::WriteFile {
                        path: template_path.display().to_string(),
                        source: e,
                    }
                })?;
            }
            written.push(DEFAULT_TEMPLATE_PATH.to_string());
        }

        // The first manifest a fresh configuration declares is its source of truth, which is the one
        // its own comment and the summary's badge name.
        let primary = discovery.manifests.first().map(|m| m.path.clone());
        InitOutcome {
            discovery,
            primary,
            written,
            kind: InitKind::Fresh { target_dir },
            dry_run,
        }
    };

    report(&outcome, json)
}

/// What one `cutver init` run did, so both channels describe the same run instead of each deriving
/// its own version of it (#404 S4).
///
/// `written` holds the files *this* run wrote, relative to the target directory with forward slashes.
/// An `--update` writes no scaffold, so its list carries nothing but the configuration it appended
/// to: the object never claims a file the run did not create.
///
/// Under `--dry-run` the same list carries the plan instead, and `dry_run` is what says no file was
/// touched — the shape the release tail already uses for a rehearsed `publish` (S5), so one object
/// with one flag describes both a plan and a result.
struct InitOutcome {
    /// The manifests discovery found, in the order the configuration declares them.
    discovery: DiscoveryResult,
    /// The primary source of truth, spelled as the configuration spells it; `None` when nothing was
    /// detected.
    primary: Option<String>,
    /// The files this run wrote, or would write under `--dry-run`.
    written: Vec<String>,
    /// What separates a scaffold from an update, for the human summary.
    kind: InitKind,
    /// Whether the run rehearsed instead of writing.
    dry_run: bool,
}

/// The two shapes one `init` run takes.
enum InitKind {
    Fresh { target_dir: PathBuf },
    Updated { added: Vec<DiscoveredManifest> },
}

impl InitOutcome {
    /// The summary a human reads, byte for byte what `init` always printed, or the same summary in the
    /// conditional when the run was a rehearsal.
    fn print_human(&self) {
        match &self.kind {
            InitKind::Fresh { target_dir } => {
                print_fresh_summary(target_dir, &self.discovery, &self.written, self.dry_run)
            }
            InitKind::Updated { added } => print_update_summary(added, self.dry_run),
        }
    }
}

/// The machine-readable result of `cutver init` (#404 S4).
///
/// Field order is part of the contract, so the shape is a struct rather than a map; `src/cli/json.rs`
/// owns the `schemaVersion` this object opens with. Both lists are ordered lists rather than maps:
/// the configuration declares the manifests in the order reported, and the first is the source of
/// truth a wrapper would otherwise have to guess.
#[derive(serde::Serialize)]
struct InitJson<'a> {
    manifests: Vec<ManifestJson<'a>>,
    primary: Option<&'a str>,
    files_written: &'a [String],
    dry_run: bool,
}

/// One detected manifest: where it is, whether it sits at the target directory's root, and the kind
/// the configuration spells.
#[derive(serde::Serialize)]
struct ManifestJson<'a> {
    path: &'a str,
    is_root: bool,
    kind: &'a str,
}

/// The kind a manifest is declared as in `cutver.toml`, which is the closed set a wrapper maps to the
/// file it has to edit. [`describe_kind`] is the human flavour of the same fact and is not this:
/// `json: version` names a field, not a kind.
fn config_kind(kind: &DiscoveredKind) -> &'static str {
    match kind {
        DiscoveredKind::CargoPackage => "cargo-package",
        DiscoveredKind::Json { .. } => "json",
        DiscoveredKind::Gradle { .. } => "gradle",
        DiscoveredKind::Pyproject => "pyproject",
    }
}

/// Renders the run as the compact object `--json` prints: one line, `schemaVersion` first.
fn render_init_json(outcome: &InitOutcome) -> Result<String, serde_json::Error> {
    let fields = InitJson {
        manifests: outcome
            .discovery
            .manifests
            .iter()
            .map(|manifest| ManifestJson {
                path: &manifest.path,
                is_root: manifest.is_root,
                kind: config_kind(&manifest.kind),
            })
            .collect(),
        primary: outcome.primary.as_deref(),
        files_written: &outcome.written,
        dry_run: outcome.dry_run,
    };
    serde_json::to_string(&crate::contract::Versioned::new(&fields))
}

/// Reports the run on the channel the invocation asked for: one JSON object on stdout, or the
/// summary a human reads. A render that fails is an [`InitError`], so it reaches the caller's failure
/// envelope instead of printing half a document.
fn report(outcome: &InitOutcome, json: bool) -> Result<(), InitError> {
    if !json {
        outcome.print_human();
        return Ok(());
    }
    let object = render_init_json(outcome).map_err(|source| InitError::Serialize { source })?;
    println!("{object}");
    Ok(())
}
