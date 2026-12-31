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

/// Renders the release result as compact JSON via `cutver_core::contract::release`.
pub fn render_summary_json(summary: &Summary) -> Result<String, ReportError> {
    crate::contract::render_summary_json(summary).map_err(|source| ReportError::Serialize { source })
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
