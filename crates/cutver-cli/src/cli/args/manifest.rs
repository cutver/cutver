//! Clap shapes for `cutver manifest`: inspect, check, and surgically update manifests (ADR-0023).

use std::path::PathBuf;

use clap::Subcommand;

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum ManifestCommands {
    /// List declared manifests with kind, package, primary flag, versioning mode, and current version
    List {
        /// Print manifests as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Validate manifest parsing and report version drift against the primary source of truth
    Check {
        /// Print check results as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Surgically set manifest versions to an explicit SemVer version under atomic rollback
    Set {
        /// Target SemVer version (for example `1.2.3`)
        #[arg(value_name = "VERSION")]
        version: String,
        /// Optional manifest path filter; defaults to all non-template lockstep manifests
        #[arg(long, value_name = "PATH")]
        path: Option<PathBuf>,
        /// Preview planned manifest edits without writing to disk
        #[arg(long)]
        dry_run: bool,
        /// Print planned or applied edits as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
}

impl ManifestCommands {
    /// Whether this action asked for machine output on stdout.
    pub fn wants_json(&self) -> bool {
        match self {
            Self::List { json } | Self::Check { json } | Self::Set { json, .. } => *json,
        }
    }
}
