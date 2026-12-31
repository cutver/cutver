//! Clap argument shapes for `cutver gate`: the three mutators of `[gates] require` (ADR-0006 rule 2).
//!
//! They live in their own file for the reason the plugin shapes do: `src/cli/args/commands.rs` sits at
//! the source ceiling, and a family of subcommands belongs to the family, not to the release commands.
//! Every action carries `--json`, because a primitive nobody can read is not composable (rule 4), and
//! the two that write carry `--dry-run` so the file can be inspected before it is changed.

use clap::Subcommand;

use super::commands::Conclusion;

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum GateCommands {
    /// Declare a gate in `[gates] require`, creating the table when the file declares none
    Add {
        /// Gate to declare. Letters, digits, `-`, `_` and an inner `.`; it becomes the file name in `[gates] dir`
        #[arg(value_name = "NAME")]
        name: String,
        /// Print the exact bytes this run would write — the `[gates]` table it would leave — and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Print the outcome as one JSON object on stdout instead of the report and its next steps.
        /// The next-steps block belongs to the human channel: an adapter reads the keys, never the prose
        #[arg(long)]
        json: bool,
    },
    /// Drop a gate from `[gates] require`, keeping every other byte of the file and the key itself
    Remove {
        /// Gate to drop, as `cutver gate list` spells it
        #[arg(value_name = "NAME")]
        name: String,
        /// Print the exact bytes this run would write and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Print the outcome as one JSON object on stdout instead of the report and its next steps
        #[arg(long)]
        json: bool,
    },
    /// Report the gates `[gates] require` declares, in declaration order
    List {
        /// Report whether each declared gate has an attestation for this commit, as the full sha
        /// `git rev-parse HEAD` prints. Without it the declaration is reported and no attestation is
        /// read; a gate with no attestation is a finding, never a refusal
        #[arg(long, value_name = "SHA")]
        commit: Option<String>,
        /// Print the gates as one JSON object on stdout: each name, and whether it has an attestation
        /// for `--commit` (`null` when no commit was named, or when `[gates] dir` is not declared)
        #[arg(long)]
        json: bool,
    },
    /// Record a gate's verdict for a commit, so `release publish --require-gate` can read it
    Attest {
        /// Gate this attestation covers; it becomes the file name in `[gates] dir`
        #[arg(value_name = "GATE")]
        gate: String,
        /// The commit the gate verified, as the full sha `git rev-parse HEAD` prints
        #[arg(long, value_name = "SHA")]
        commit: String,
        /// The verdict the gate reached
        #[arg(long, value_enum)]
        conclusion: Conclusion,
        /// The run that produced the verdict, recorded with it and reported by `release plan`
        #[arg(long, value_name = "URL")]
        run: Option<String>,
        /// Optional path to an Ed25519 signing seed file (requires `--features attest-verify`)
        #[arg(long, value_name = "PATH")]
        sign_key: Option<std::path::PathBuf>,
        /// Workspace-relative artifact file whose SHA-256 digest is bound into the attestation (repeatable)
        #[arg(long, value_name = "PATH")]
        artifact: Vec<std::path::PathBuf>,
        /// Print the record this run wrote as one JSON object on stdout instead of the one line: the gate, the commit, the conclusion, the day it was recorded, the run when the gate names one, and the path of the file it landed in. A gate that names no run reports `run` as `null`, so an adapter parses one shape
        #[arg(long)]
        json: bool,
    },
    /// Verify gate attestations against `[gates.trust]` with unmerged Integrity, Compliance, and Freshness verdicts
    Verify {
        /// Optional gate name to verify; defaults to every gate in `[gates] require`
        #[arg(value_name = "GATE")]
        gate: Option<String>,
        /// The expected commit SHA the attestation must cover
        #[arg(long, value_name = "SHA")]
        commit: String,
        /// Print the unmerged verification report as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Inspect one recorded gate attestation from `[gates] dir`
    Inspect {
        /// Gate name whose attestation should be inspected
        #[arg(value_name = "GATE")]
        gate: String,
        /// Print the attestation summary as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Show the resolved `[gates.trust]` verification policy
    Trust {
        /// Print the resolved trust policy as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
}

impl GateCommands {
    /// Whether this action asked for machine output on stdout, which is what selects the enveloped
    /// failure channel for it (`src/cli/machine.rs`). Every action carries `--json`, so the answer is
    /// the flag's value and never a per-action decision.
    pub fn wants_json(&self) -> bool {
        match self {
            Self::Add { json, .. }
            | Self::Remove { json, .. }
            | Self::List { json, .. }
            | Self::Attest { json, .. }
            | Self::Verify { json, .. }
            | Self::Inspect { json, .. }
            | Self::Trust { json } => *json,
        }
    }
}
