//! `cutver config init` in the CLI layer: the invocation, and the channel its outcome is rendered on.
//!
//! The workflow itself is `cutver::init::run_init`, which computes the run and returns it (#438, S8).
//! This module decides how a reader sees it, and it is the only place that does: the summary is built
//! as a string before it is printed, so its bytes are a value a test holds rather than a stream a test
//! has to capture, and the machine channel is one `Versioned` envelope with `schemaVersion` first
//! (#404 S4).
//!
//! Two properties are deliberate rather than incidental. A refusal renders the failure and nothing
//! else, so no partial success block precedes it — the exit code and the stream do the talking. And
//! the human text, its `✔`/`ℹ` marks, its blank lines and its stdout/stderr split are unchanged byte
//! for byte: the rendering moved layers, it did not move readers.

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::cli::machine::FailureCode;
use crate::init::discovery::{DiscoveredKind, DiscoveredManifest};
use crate::init::scaffold::describe_kind;
use crate::init::{InitKind, InitOutcome};
use crate::warnings::WarningSink;

use super::dispatch::print_error;

/// Runs `cutver config init` and renders the outcome on the channel the invocation asked for.
///
/// Returns the process exit code: `0` for a run or a rehearsal, `1` for a refusal.
pub fn run_init(
    warnings: &WarningSink,
    path: Option<PathBuf>,
    update: bool,
    force: bool,
    no_template: bool,
    dry_run: bool,
    json: bool,
) -> i32 {
    match crate::init::run_init(warnings, path, update, force, no_template, dry_run) {
        Ok(outcome) => report(&outcome, json),
        Err(error) => {
            print_error(FailureCode::Init, error);
            1
        }
    }
}

/// Prints the run on the channel the invocation asked for: one JSON object on stdout, or the summary
/// a human reads.
///
/// A render that fails is reported as the failure of the command, so it reaches the caller's failure
/// envelope instead of printing half a document.
fn report(outcome: &InitOutcome, json: bool) -> i32 {
    if !json {
        print!("{}", render_human(outcome));
        return 0;
    }
    let object = match render_json(outcome) {
        Ok(object) => object,
        Err(error) => {
            print_error(FailureCode::Init, format!("failed to render the JSON object: {error}"));
            return 1;
        }
    };
    println!("{object}");
    0
}

/// The summary a human reads, byte for byte what `init` always printed, or the same summary in the
/// conditional when the run was a rehearsal.
fn render_human(outcome: &InitOutcome) -> String {
    let mut out = String::new();
    match &outcome.kind {
        InitKind::Fresh => render_fresh_summary(&mut out, outcome),
        InitKind::Updated { added } => render_update_summary(&mut out, added, outcome.dry_run),
    }
    out
}

/// The scaffold summary: what was discovered, what was created, and what to do next.
///
/// `outcome.dry_run` switches the same summary from the past to the conditional: `--dry-run` reports
/// the files the run would create and writes none of them (ADR-0006 rule 1), so the files are named
/// under `Would create files:` and the recommendation is the command that writes them, never the next
/// steps of a release — `cutver doctor` on a directory with no `cutver.toml` would fail, and a flag
/// that sends the reader into a failure it caused is worse than no flag.
fn render_fresh_summary(out: &mut String, outcome: &InitOutcome) {
    if outcome.manifests.is_empty() {
        let _ = writeln!(
            out,
            "⚠ {} cutver in {}\n",
            tense(outcome.dry_run, "Would initialize", "Initialized"),
            outcome.target_dir.display()
        );
        let _ = writeln!(out, "No package manifests were automatically discovered.");
        let _ = writeln!(
            out,
            "A starter configuration {} been created. Declare your manifests under [[manifest]].\n",
            tense(outcome.dry_run, "would have", "has")
        );
    } else {
        let _ = writeln!(
            out,
            "✔ {} cutver configuration in {}\n",
            tense(outcome.dry_run, "Would initialize", "Initialized"),
            outcome.target_dir.display()
        );
        let _ = writeln!(out, "Discovered manifests:");
        for (index, manifest) in outcome.manifests.iter().enumerate() {
            let primary_badge = if index == 0 { " [primary source of truth]" } else { "" };
            let _ = writeln!(
                out,
                "  ✔ {} ({}){}",
                manifest.path,
                describe_kind(&manifest.kind),
                primary_badge
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(
        out,
        "{}",
        tense(outcome.dry_run, "Would create files:", "Created files:")
    );
    for file in &outcome.written {
        let _ = writeln!(out, "  ✔ {file}");
    }
    let _ = writeln!(out);

    if outcome.dry_run {
        render_plan_only(out, "cutver config init");
    } else {
        render_next_steps(out);
    }
}

/// The summary of an `--update` that appended to an existing configuration.
fn render_update_summary(out: &mut String, added: &[DiscoveredManifest], dry_run: bool) {
    if added.is_empty() {
        let _ = writeln!(
            out,
            "ℹ cutver.toml is already up to date (no new manifests discovered)."
        );
        return;
    }
    let _ = writeln!(
        out,
        "✔ {} cutver.toml with {} new manifest(s):\n",
        tense(dry_run, "Would update", "Updated"),
        added.len()
    );
    for manifest in added {
        let _ = writeln!(out, "  ✔ {} ({})", manifest.path, describe_kind(&manifest.kind));
    }
    let _ = writeln!(out);
    if dry_run {
        render_plan_only(out, "cutver config init --update");
    } else {
        render_next_steps(out);
    }
}

/// One word for one fact: whether the sentence describes a result or a rehearsal.
fn tense<'a>(dry_run: bool, rehearsal: &'a str, result: &'a str) -> &'a str {
    if dry_run { rehearsal } else { result }
}

/// The last line of a rehearsal: that nothing was written, and the command that writes it.
fn render_plan_only(out: &mut String, follow_up: &str) {
    let _ = writeln!(out, "No files were written. Run '{follow_up}' to write them.");
}

/// The next steps `cutver config init` prints, kept as data instead of loose prose so a test can hold them to
/// the flow the documentation recommends: read the plan before anything mutates, then cut the release
/// in two phases so the artifacts can be verified in between. A recommendation nobody checks is how
/// the first-run page and the first-run command drift apart.
pub(crate) const NEXT_STEPS: [&str; 7] = [
    "Next steps:",
    "  1. Validate your configuration:",
    "     cutver doctor",
    "  2. Read the release before it happens:",
    "     cutver release plan",
    "  3. Cut it in two phases, so the artifacts can be verified in between:",
    "     cutver release bump --defer-publish",
];

/// Prints actionable next steps for the user after initialization.
fn render_next_steps(out: &mut String) {
    for line in NEXT_STEPS {
        let _ = writeln!(out, "{line}");
    }
}

/// The machine-readable result of `cutver config init` (#404 S4).
///
/// Field order is part of the contract, so the shape is a struct rather than a map; `crates/cutver-core/src/contract.rs`
/// owns the `schemaVersion` this object opens with. Both lists are ordered lists rather than maps: the
/// configuration declares the manifests in the order reported, and the first is the source of truth a
/// wrapper would otherwise have to guess.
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
/// file it has to edit. `describe_kind` is the human flavour of the same fact and is not this:
/// `json: version` names a field, not a kind.
fn config_kind(kind: &DiscoveredKind) -> &'static str {
    match kind {
        DiscoveredKind::CargoPackage => "cargo-package",
        DiscoveredKind::GoModule => "go-module",
        DiscoveredKind::Json { .. } => "json",
        DiscoveredKind::Gradle { .. } => "gradle",
        DiscoveredKind::Pyproject => "pyproject",
    }
}

/// Renders the run as the compact object `--json` prints: one line, `schemaVersion` first.
pub(crate) fn render_json(outcome: &InitOutcome) -> Result<String, serde_json::Error> {
    let fields = InitJson {
        manifests: outcome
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

#[cfg(test)]
mod tests;
