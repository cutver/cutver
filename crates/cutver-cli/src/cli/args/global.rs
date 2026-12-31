//! The global block: the flags every command accepts, on either side of the subcommand name.
//!
//! They live in their own `Args` struct rather than on `Cli` for the line ceiling's reason and for a
//! structural one: `global = true` is the property shared by all of them, so the block is one thing a
//! reader can see whole. `#[command(flatten)]` puts them on the root command exactly as if they were
//! declared there — same command line, same help text, same `--ci`/`--no-ci` conflict — so the split is
//! invisible to a caller and is a move, not a change.

use std::path::PathBuf;

use clap::{Args, ValueEnum};

/// Structured real-time event stream format written to stderr (ADR-0023).
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventsFormat {
    /// Emit one compact `EventEnvelope` JSON line per engine event on stderr.
    Jsonl,
}

/// Every flag accepted before or after the subcommand name.
#[derive(Args, Debug)]
pub struct GlobalArgs {
    /// Path to configuration file (defaults to discovering cutver.toml walking up from current directory)
    #[arg(short, long, global = true, value_name = "PATH")]
    pub config: Option<PathBuf>,
    /// Resolve the repository from PATH instead of the process working directory: discovery, `--config`, the manifests, `.git` and every path they resolve start there. A relative PATH resolves against the working directory; without it nothing changes
    #[arg(long, global = true, value_name = "PATH")]
    pub root: Option<PathBuf>,
    /// Turn the CI output channel on: write this run's outputs to `$GITHUB_OUTPUT` and its summary to `$GITHUB_STEP_SUMMARY`, and annotate a failure on stderr even when neither file is named and `GITHUB_ACTIONS` is unset. The CI output channel never writes stdout, so `--json` is unaffected
    #[arg(long, global = true)]
    pub ci: bool,
    /// Turn the CI output channel off: no outputs, no step summary and no failure annotation, even on a detected CI
    #[arg(long = "no-ci", global = true, conflicts_with = "ci")]
    pub no_ci: bool,
    /// Forward a `runtime = "process"` plugin child's stderr to cutver's own stderr, unchanged, on a call that exits 0. Without it a successful call's stderr is drained and dropped; a failed call's stderr is its error message either way. A WASM plugin has no child and no stderr, so the flag changes nothing for it
    #[arg(long, global = true)]
    pub verbose: bool,
    /// Stream structured engine events to stderr without altering stdout (supports `jsonl`)
    #[arg(long, global = true, value_enum, value_name = "FORMAT")]
    pub events: Option<EventsFormat>,
}
