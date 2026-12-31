//! Clap shapes for `cutver config`: the verb that writes `cutver.toml` (ADR-0008, S2).
//!
//! One verb today, and the group exists anyway: S1's rule is about what the first level names, not
//! about how many verbs a noun happens to hold, and `config init` is the tree the next configuration
//! verb is added to. Every flag moved here unchanged, including the `-nt` alias argv normalization
//! expands (`args/normalize.rs`).

use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};

/// Supported shell completion targets for `cutver config completions`.
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Bash,
    Zsh,
    Fish,
    Powershell,
}

#[derive(Subcommand, Debug)]
pub enum ConfigCommands {
    /// Initialize a new cutver.toml configuration by discovering project manifests
    Init {
        /// Update an existing cutver.toml with newly discovered manifests without overwriting settings
        #[arg(short, long)]
        update: bool,
        /// Overwrite existing configuration file if present
        #[arg(short, long)]
        force: bool,
        /// Target directory to inspect and initialize (defaults to current directory)
        #[arg(short, long, value_name = "DIR")]
        path: Option<PathBuf>,
        /// Skip scaffolding the default MiniJinja release template
        #[arg(long, visible_alias = "nt")]
        no_template: bool,
        /// Print the plan this run would carry out — the manifests it found and the files it would
        /// create or append to — and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Print what this run found and wrote as one JSON object on stdout instead of the summary: every manifest discovered with its path, whether it is the root one and its kind, the primary source of truth, and each file written. An `--update` that adds nothing reports the same keys with nothing written
        #[arg(long)]
        json: bool,
    },
    /// Show the resolved configuration summary
    Show {
        /// Print the resolved configuration as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Validate `cutver.toml` syntax, unknown keys, and manifest declarations
    Validate {
        /// Print validation results as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Emit the canonical Draft 2020-12 JSON Schema for Cutver's machine contract
    Schema {
        /// Format output as JSON (schema output is always JSON)
        #[arg(long)]
        json: bool,
    },
    /// Report deprecated configuration keys and migration guidance
    Migrate {
        /// Preview migration findings without modifying `cutver.toml`
        #[arg(long)]
        dry_run: bool,
        /// Print migration findings as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Emit shell completion script generated directly from Cutver's CLI definition
    Completions {
        /// Target shell (`bash`, `zsh`, `fish`, or `powershell`)
        #[arg(value_enum, value_name = "SHELL")]
        shell: ShellKind,
    },
}
