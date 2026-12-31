//! Clap shapes for `cutver workspace`: monorepo discovery, graph, and affected analysis (ADR-0023).

use clap::Subcommand;

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceCommands {
    /// List declared workspace members with their version and versioning mode
    List {
        /// Print members as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Inspect the internal workspace dependency graph, cycles, and constraint drift
    Graph {
        /// Print the dependency graph and diagnostics as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Report packages directly and transitively affected by commits in a Git range
    Affected {
        /// Start Git ref (defaults to latest release tag)
        #[arg(long, value_name = "REF")]
        from: Option<String>,
        /// End Git ref (defaults to HEAD)
        #[arg(long, value_name = "REF")]
        to: Option<String>,
        /// Print affected packages as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
}

impl WorkspaceCommands {
    /// Whether this action asked for machine output on stdout.
    pub fn wants_json(&self) -> bool {
        match self {
            Self::List { json } | Self::Graph { json } | Self::Affected { json, .. } => *json,
        }
    }
}
