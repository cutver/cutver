//! `cutver release bump`: runs the release and reports it — as a tree, as JSON on stdout, or into a file.
//!
//! `--json` prints the release result as one compact JSON object on stdout. Child processes
//! (`[preflight]` steps, `[hooks]`, `[publish]` commands and `git`) route their stdout to stderr and
//! detach stdin (`#324` S7), so stdout carries only that object. `--report <PATH>` writes the same
//! JSON to that file atomically, independent of `--json`.

use std::path::{Path, PathBuf};

use crate::atomic;
use crate::bump::{self, Summary};
use crate::cli::args::BumpLevel;
use crate::cli::args::Channel;
use crate::cli::path::relativize_path;
use crate::config;

use super::dispatch::print_error;
use crate::cli::machine::FailureCode;

/// Where the release result goes. `json` and `report` are independent: either, both, or neither.
#[derive(Debug, Default)]
pub struct BumpOutput {
    pub json: bool,
    pub report: Option<PathBuf>,
}

/// The two knobs that travel together and do not describe the result: which channel the run publishes
/// on (#326 gap 6), and whether it stops before publishing at all (#259).
#[derive(Debug, Default)]
pub struct BumpMode {
    pub defer_publish: bool,
    pub channel: Option<Channel>,
    pub package: Option<String>,
}

pub fn run_bump(
    config: &config::Config,
    level: BumpLevel,
    dry_run: bool,
    skip_preflight: &[String],
    first_release: bool,
    mode: BumpMode,
    output: BumpOutput,
) -> i32 {
    let channel = mode.channel;
    let release_date = super::release_date();
    let outcome = bump::run_for_package(
        config,
        level,
        dry_run,
        skip_preflight,
        first_release,
        mode.defer_publish,
        channel,
        mode.package.as_deref(),
        &release_date,
    );
    match outcome {
        Ok(summary) => match emit(&summary, &output, crate::cli::ci::on_bump_success) {
            Ok(()) => 0,
            Err(e) => {
                print_error(FailureCode::Report, e);
                1
            }
        },
        Err(e) => {
            print_error(FailureCode::Bump, e);
            1
        }
    }
}

pub fn run_promote_cmd(
    config: &config::Config,
    channel: Channel,
    dry_run: bool,
    skip_preflight: &[String],
    defer_publish: bool,
    package: Option<&str>,
    output: BumpOutput,
) -> i32 {
    let release_date = super::release_date();
    match bump::run_promote_for_package(
        config,
        channel,
        dry_run,
        skip_preflight,
        defer_publish,
        package,
        &release_date,
    ) {
        Ok(summary) => match emit(&summary, &output, crate::cli::ci::on_promote_success) {
            Ok(()) => 0,
            Err(e) => {
                print_error(FailureCode::Report, e);
                1
            }
        },
        Err(e) => {
            print_error(FailureCode::Promote, e);
            1
        }
    }
}

/// The machine-readable result of a release run.
///
/// The keys and their order are the contract of `--json` and of `--report`, which writes this same
/// object: the outcome first (`released`, `deferred`, the version, the tag, the commit, what it would
/// push and which `[publish] commands` it planned), then the record of what the run applied — the
/// manifests with the versions it read and wrote, the changelog it prepends to and the commit message
/// it uses. `#324` T1 added that record on the end, and every key before it keeps its position
/// (`CONTRACT.md` IV.2: additive within a schema version).
///
/// The last three keys are not the authorization source: a human authorizes `cutver release plan
/// --json`, which is `read_only` and carries the rendered entry as `notes` (`#324` S4a). These are the
/// record a consumer compares that plan against, so they name the same things the same way the plan
/// does — `manifests[]` as `{path, from, to}`, equal to the plan's `manifests[]`, and
/// `changelog_path`, the plan's `changelog.path` (S4b).
#[derive(serde::Serialize)]
struct SummaryJson<'a> {
    released: bool,
    deferred: bool,
    version: &'a str,
    tag: &'a str,
    commit: &'a str,
    floating_tag: Option<&'a str>,
    publish_push_command: Option<&'a str>,
    publish_commands: &'a [String],
    /// Always present, `[]` when nothing was rewritten: a consumer must not branch on absence.
    manifests: Vec<ManifestJson<'a>>,
    /// Always present, `null` when the project declares no changelog. Named for what it holds — a path
    /// — because in `plan --json` `changelog` is an object and `notes` is the entry (S4b).
    changelog_path: Option<String>,
    commit_message: &'a str,
    /// Rendered release notes or declared `[release_notes]` body for this release (#499).
    notes: Option<&'a str>,
}

/// One manifest the run rewrote, named as `plan --json`'s `manifests[]` names it: `from` is the
/// version it read, `to` the one it wrote, and the path relative to the workspace root with forward
/// slashes, because a consumer runs inside the checkout and a CI path like `/home/runner/work/…` is not
/// part of the plan (`crates/cutver-core/src/bump/plan/document.rs` relativizes it the same way).
#[derive(serde::Serialize)]
struct ManifestJson<'a> {
    path: String,
    from: &'a str,
    to: &'a str,
}

/// Why the machine-readable release result could not be produced or written.
#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    #[error(
        "could not serialize the release result to JSON: {source}\n  Where: `--json`/`--report`, after the release finished; the release itself is unaffected\n  Fix: report this as a cutver bug, since the release result holds only strings, booleans and lists of strings, and re-run without `--json`/`--report` to print the plan tree instead."
    )]
    Serialize {
        #[source]
        source: serde_json::Error,
    },
    #[error(
        "could not write the release report to '{path}': {source}\n  Where: `--report <PATH>`, after release '{tag}' finished; a failure here never changes what the release did or did not publish\n  Fix: create the missing directory or choose a writable path and re-run with the same `--report`. The report is written atomically, so an existing file at that path is intact and never half-written."
    )]
    Write {
        path: String,
        tag: String,
        #[source]
        source: atomic::Error,
    },
}

/// Renders the release result as compact JSON. Field order is part of the contract, so the shape is
/// a struct rather than a map; `src/cli/json.rs` owns the `schemaVersion` this object opens with.
pub fn render_summary_json(summary: &Summary) -> Result<String, ReportError> {
    let version = summary.next.to_string();
    let root_dir = summary.root_dir.as_deref();
    let manifests: Vec<ManifestJson> = summary
        .touched
        .iter()
        .map(|touched| ManifestJson {
            path: relativize_path(&touched.path, root_dir),
            from: &touched.old,
            to: &touched.new,
        })
        .collect();
    let changelog_path = summary.changelog.as_deref().map(|path| relativize_path(path, root_dir));
    let fields = SummaryJson {
        released: summary.released(),
        deferred: summary.deferred,
        version: &version,
        tag: &summary.tag,
        commit: &summary.commit,
        floating_tag: summary.floating_tag.as_deref(),
        publish_push_command: summary.publish_push_command.as_deref(),
        publish_commands: &summary.publish_commands,
        manifests,
        changelog_path,
        commit_message: &summary.commit_message,
        notes: summary.notes.as_deref(),
    };
    serde_json::to_string(&crate::contract::Versioned::new(&fields)).map_err(|source| ReportError::Serialize { source })
}

/// Writes the same object `--json` prints to `path`: one line, one trailing newline, nothing else.
/// Written through the atomic boundary so a failure never leaves a partial report behind.
pub fn write_report(summary: &Summary, path: &Path) -> Result<(), ReportError> {
    let object = render_summary_json(summary)?;
    atomic::write_atomic(path, format!("{object}\n")).map_err(|source| ReportError::Write {
        path: path.display().to_string(),
        tag: summary.tag.clone(),
        source,
    })
}

/// Prints the release result on stdout (tree or JSON), writes the report file when asked, and feeds
/// the CI channel when the run detected one.
fn emit(summary: &Summary, output: &BumpOutput, on_ci_success: fn(&Summary)) -> Result<(), ReportError> {
    if output.json {
        println!("{}", render_summary_json(summary)?);
    } else {
        print_bump_summary(summary);
    }
    if let Some(path) = &output.report {
        write_report(summary, path)?;
    }
    on_ci_success(summary);
    Ok(())
}

pub fn print_bump_summary(summary: &Summary) {
    crate::cli::tree::print_tree_summary(summary);
}

#[allow(dead_code)]
pub fn print_summary(summary: &Summary) {
    print_bump_summary(summary);
}
