//! Helpers the `args` unit tests share: a parsed [`Cli`] reduced to the group its command landed in.
//!
//! 2.0.0 nests the verb one level under its noun (ADR-0008), so a test that used to destructure
//! `Commands::Bump { .. }` destructures `ReleaseCommands::Bump { .. }` from here instead. They live in
//! their own file, and not in the test files, because `src/cli/args/tests.rs` is allowlisted at its
//! recorded cap (`tests/source_line_budget.rs`) and each of these is one line a test does not repeat.
//!
//! The names say what they return rather than where they sit (`into_release`, not `release`): a test
//! destructures `gate` or `path` out of a pattern, and a helper a field can shadow is a helper the
//! next test calls by accident.

use super::commands::{Cli, Commands};
use super::{ConfigCommands, GateCommands, ReleaseCommands};

/// The verb under `cutver release`.
pub(crate) fn into_release(cli: Cli) -> ReleaseCommands {
    match cli.command {
        Commands::Release { command } => command,
        other => panic!("expected a release command, got {other:?}"),
    }
}

/// The verb under `cutver config`.
pub(crate) fn into_config(cli: Cli) -> ConfigCommands {
    match cli.command {
        Commands::Config { command } => command,
        other => panic!("expected a config command, got {other:?}"),
    }
}

/// The verb under `cutver gate`.
pub(crate) fn into_gate(cli: Cli) -> GateCommands {
    match cli.command {
        Commands::Gate { command } => command,
        other => panic!("expected a gate command, got {other:?}"),
    }
}
