//! The failure half of the machine contract.
//!
//! When an invocation asked for machine output on stdout (`--json`, or `--report` for `bump`), its
//! failure is machine output too: one JSON object on **stderr**, so a caller never has to parse
//! `Error: …` prose. The exit code is untouched by the format — a failure still exits `1`.
//!
//! When the invocation did not ask for machine output, nothing here runs: [`try_emit_failure`]
//! returns `false` and the caller prints the rendered human line it always printed (S6).
//!
//! The activation rule is per-command, not a new global flag (L6): the caller that asked for machine
//! output on stdout gets machine output on stderr, and no second flag has to be remembered in CI.

use std::sync::atomic::{AtomicBool, Ordering};

use super::args::{ChangelogCommands, Commands, ConfigCommands, PluginCommands, ReleaseCommands};
pub use crate::contract::{FailureCode, render_failure};

/// Whether this invocation asked for machine output. Written once by [`select`] at the top of the
/// run, read by every failure site; a single relaxed flag is enough because one process runs one
/// command, and the reader only needs to see the value that was stored before it ran.
static MACHINE: AtomicBool = AtomicBool::new(false);

/// Whether this invocation asked for machine output.
pub fn is_machine() -> bool {
    MACHINE.load(Ordering::Relaxed)
}

/// Whether `command` asks for machine output on stdout, which is what selects the machine failure
/// channel for it. `bump --report <PATH>` counts: it is the flag for a machine that must read the
/// object alone, so its failure has to be readable alone too.
pub fn wants_machine(command: &Commands) -> bool {
    match command {
        // Each family answers for itself, one verb at a time: 2.0.0 moved the verbs and nothing about the
        // question "did this invocation ask for machine output".
        Commands::Release { command } => match command {
            ReleaseCommands::Bump { json, report, .. } | ReleaseCommands::Promote { json, report, .. } => {
                *json || report.is_some()
            }
            ReleaseCommands::Plan { json, .. }
            | ReleaseCommands::Publish { json, .. }
            | ReleaseCommands::NotesSync { json, .. }
            | ReleaseCommands::Status { json }
            | ReleaseCommands::Commits { json, .. }
            | ReleaseCommands::Rollback { json, .. }
            | ReleaseCommands::Apply { json, .. }
            | ReleaseCommands::Verify { json } => *json,
        },
        Commands::Config { command } => match command {
            ConfigCommands::Init { json, .. }
            | ConfigCommands::Show { json }
            | ConfigCommands::Validate { json }
            | ConfigCommands::Schema { json }
            | ConfigCommands::Migrate { json, .. } => *json,
            ConfigCommands::Completions { .. } => false,
        },
        // `gate` asks for the envelope per action: `add`, `remove`, `list` and `attest` each carry `--json`,
        // which the argument type answers for, the way `plugin`'s subcommands do.
        Commands::Gate { command } => command.wants_json(),
        Commands::Workspace { command } => command.wants_json(),
        Commands::Manifest { command } => command.wants_json(),
        Commands::Doctor { json, .. } => *json,
        Commands::Changelog { command } => matches!(
            command,
            ChangelogCommands::Latest { json: true, .. }
                | ChangelogCommands::Show { json: true, .. }
                | ChangelogCommands::Render { json: true, .. }
        ),
        // `PluginCommands` compiles in the lean build too (decision D12), so this needs no feature
        // gate: without the feature the command fails closed and the failure is still envelope-shaped.
        Commands::Plugin { command } => match command {
            PluginCommands::List { json } | PluginCommands::Verify { json } | PluginCommands::Check { json } => *json,
            PluginCommands::Info(args) => args.json,
            PluginCommands::Search(args) => args.json,
            PluginCommands::Schema => true,
            PluginCommands::Add(_)
            | PluginCommands::Restore(_)
            | PluginCommands::Update(_)
            | PluginCommands::Remove { .. } => false,
        },
        Commands::Repo { command } => matches!(command, crate::cli::args::RepoCommands::Info { json: true }),
        Commands::External(_) => false,
    }
}

/// Whether `command` writes a machine JSON document on stdout (`--json`), so child processes must
/// route their stdout to stderr instead of inheriting stdout (`#324` S7).
///
/// Distinct from [`wants_machine`]: `release bump --report <PATH>` without `--json` still prints
/// the human plan tree on stdout (only errors use the JSON envelope on stderr), so its children
/// keep inheriting stdout unless `--json` was also requested.
pub fn wants_json_stdout(command: &Commands) -> bool {
    match command {
        Commands::Release { command } => match command {
            ReleaseCommands::Bump { json, .. } | ReleaseCommands::Promote { json, .. } => *json,
            ReleaseCommands::Plan { json, .. }
            | ReleaseCommands::Publish { json, .. }
            | ReleaseCommands::NotesSync { json, .. }
            | ReleaseCommands::Status { json }
            | ReleaseCommands::Commits { json, .. }
            | ReleaseCommands::Rollback { json, .. }
            | ReleaseCommands::Apply { json, .. }
            | ReleaseCommands::Verify { json } => *json,
        },
        other => wants_machine(other),
    }
}

/// Records whether this invocation asked for machine output, and configures child stdout isolation
/// when stdout carries a JSON document (`#324` S7).
pub fn select(command: &Commands) {
    MACHINE.store(wants_machine(command), Ordering::Relaxed);
    let mode = if wants_json_stdout(command) {
        crate::proc::ChildStdout::Stderr
    } else {
        crate::proc::ChildStdout::Inherit
    };
    crate::proc::set_child_stdout(mode);
}

/// Prints the envelope on stderr when this invocation asked for machine output, and reports whether
/// it did.
///
/// A `false` return means "print the human line instead", which is also the answer when rendering
/// fails: a failure must never be swallowed, so a broken render degrades to the human path.
pub fn try_emit_failure(code: FailureCode, message: &str) -> bool {
    if !is_machine() {
        return false;
    }
    match render_failure(code, message) {
        Ok(text) => {
            eprintln!("{text}");
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    // The global is deliberately not flipped here: the test binary runs these tests in parallel in
    // one process, so `select`/`is_machine` are proven by `tests/machine_error_contract.rs`.

    /// The command one invocation selects, parsed the way the process parses it.
    ///
    /// Since 2.0.0 the surface is a tree (ADR-0008), and naming the argv a user writes is both shorter
    /// than building the nested enum by hand and truer: a test that says `release plan --json` cannot
    /// drift from the spelling the parser accepts.
    fn commands(argv: &[&str]) -> Commands {
        let mut argv = argv.to_vec();
        argv.insert(0, "cutver");
        crate::cli::args::Cli::try_parse_from(argv)
            .expect("the invocation parses")
            .command
    }

    #[test]
    fn the_envelope_is_one_compact_object_with_the_version_first_and_a_pinned_key_order() {
        let json = render_failure(FailureCode::Config, "no cutver.toml found").expect("the envelope renders");

        assert_eq!(
            json,
            r#"{"schemaVersion":1,"error":{"code":"config","exitCode":1,"message":"no cutver.toml found"}}"#
        );
    }

    #[test]
    fn the_plan_surface_has_its_own_failure_class() {
        let json =
            render_failure(FailureCode::Plan, "could not render the release entry").expect("the envelope renders");

        assert_eq!(
            json,
            r#"{"schemaVersion":1,"error":{"code":"plan","exitCode":1,"message":"could not render the release entry"}}"#
        );
    }

    #[test]
    fn a_multiline_message_stays_inside_one_json_line() {
        let json = render_failure(
            FailureCode::Bump,
            "first line
  Where: somewhere
  Fix: do this",
        )
        .expect("it renders");

        assert_eq!(json.lines().count(), 1, "the envelope is one line: {json}");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("it is valid JSON");
        assert_eq!(
            parsed["error"]["message"],
            "first line
  Where: somewhere
  Fix: do this"
        );
    }

    #[test]
    fn every_failure_class_has_its_documented_string() {
        let table = [
            (FailureCode::Attest, "attest"),
            (FailureCode::Bump, "bump"),
            (FailureCode::Changelog, "changelog"),
            (FailureCode::ChangelogCheck, "changelog_check"),
            (FailureCode::Config, "config"),
            (FailureCode::Doctor, "doctor"),
            (FailureCode::External, "external"),
            (FailureCode::Init, "init"),
            (FailureCode::NotesSync, "notes_sync"),
            (FailureCode::Open, "open"),
            (FailureCode::Plan, "plan"),
            (FailureCode::Plugin, "plugin"),
            (FailureCode::Promote, "promote"),
            (FailureCode::Publish, "publish"),
            (FailureCode::Report, "report"),
        ];

        for (code, expected) in table {
            assert_eq!(code.as_str(), expected);
        }
    }

    #[test]
    fn every_failure_class_exits_one_because_drift_is_an_outcome_and_usage_is_claps() {
        for code in [
            FailureCode::Attest,
            FailureCode::Bump,
            FailureCode::Changelog,
            FailureCode::ChangelogCheck,
            FailureCode::Config,
            FailureCode::Doctor,
            FailureCode::External,
            FailureCode::Init,
            FailureCode::NotesSync,
            FailureCode::Open,
            FailureCode::Plan,
            FailureCode::Plugin,
            FailureCode::Promote,
            FailureCode::Publish,
            FailureCode::Report,
        ] {
            assert_eq!(code.exit_code(), 1, "{} must exit 1", code.as_str());
        }
    }

    #[test]
    fn a_command_that_asks_for_machine_output_selects_the_envelope() {
        for argv in [
            &["release", "bump", "--json"][..],
            &["release", "bump", "--report", "release.json"],
            &["release", "promote", "--json"],
            &["release", "promote", "--report", "release.json"],
            &["release", "plan", "--json"],
            &["release", "publish", "--tag", "v1.3.0", "--json"],
            &[
                "gate",
                "attest",
                "ci",
                "--commit",
                "abc1234",
                "--conclusion",
                "success",
                "--json",
            ],
            &["gate", "list", "--json"],
            &["config", "init", "--json"],
            &["doctor", "--json"],
            &["changelog", "latest", "--json"],
            &["changelog", "show", "1.0.0", "--json"],
            &["plugin", "list", "--json"],
            &["plugin", "info", "github-publish", "--json"],
            &["plugin", "search", "--json"],
        ] {
            assert!(wants_machine(&commands(argv)), "{argv:?} asks for machine output");
        }
    }

    #[test]
    fn a_command_that_asks_for_human_output_keeps_the_human_line() {
        for argv in [
            &["release", "bump"][..],
            &["release", "plan"],
            &["release", "publish", "--tag", "v1.3.0"],
            &["gate", "attest", "ci", "--commit", "abc1234", "--conclusion", "success"],
            &["gate", "add", "ci"],
            &["config", "init"],
            &["doctor"],
            &["changelog", "latest"],
            &["plugin", "list"],
            &["plugin", "add", "github-publish"],
            &["repo", "open"],
        ] {
            assert!(!wants_machine(&commands(argv)), "{argv:?} keeps the human channel");
        }
    }

    #[test]
    fn json_stdout_isolation_follows_json_flag_and_leaves_report_only_human_stdout_alone() {
        assert!(wants_json_stdout(&commands(&["release", "bump", "--json"])));
        assert!(wants_json_stdout(&commands(&[
            "release",
            "bump",
            "--json",
            "--report",
            "release.json"
        ])));
        assert!(wants_json_stdout(&commands(&[
            "release", "publish", "--tag", "v1.3.0", "--json"
        ])));
        assert!(wants_json_stdout(&commands(&["release", "promote", "--json"])));
        assert!(!wants_json_stdout(&commands(&[
            "release",
            "promote",
            "--report",
            "release.json"
        ])));
        assert!(!wants_json_stdout(&commands(&[
            "release",
            "bump",
            "--report",
            "release.json"
        ])));
    }
}
