use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

pub use crate::semver_bump::Channel;

use super::config::ConfigCommands;
use super::gate::GateCommands;
use super::global::GlobalArgs;
use super::manifest::ManifestCommands;
use super::plugin::PluginCommands;
use super::release::ReleaseCommands;
use super::repo::RepoCommands;
use super::workspace::WorkspaceCommands;

/// Cut a release. Bump SemVer. Every project, every language.
#[derive(Parser, Debug)]
#[command(name = "cutver", version, about)]
pub struct Cli {
    /// The flags every command accepts, on either side of the subcommand name (`args/global.rs`).
    #[command(flatten)]
    pub global: GlobalArgs,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Cut, plan or publish a release: the verb is the second word
    Release {
        #[command(subcommand)]
        command: ReleaseCommands,
    },
    /// Initialize a project's configuration: the verb is the second word
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
    /// Reach outside the workspace, into the remote or the browser: the verb is the second word
    Repo {
        #[command(subcommand)]
        command: RepoCommands,
    },
    /// Edit `[gates] require` and record a verdict: `add`, `remove`, `list` and `attest`
    Gate {
        #[command(subcommand)]
        command: GateCommands,
    },
    /// Validate configuration and report version drift across declared manifests
    Doctor {
        /// Also validate that CHANGELOG.md is consistent with Git release tags
        #[arg(long)]
        check_changelog: bool,
        /// Also validate that every tag in scope has a release-notes file, and that each names its breaking commits
        #[arg(long)]
        check_notes: bool,
        /// Atomically repair unambiguous lockstep manifest version drift under RAII rollback (ADR-0018)
        #[arg(long)]
        fix: bool,
        /// Preview planned `--fix` edits without writing to disk
        #[arg(long)]
        dry_run: bool,
        /// Print the diagnosis as one JSON object on stdout instead of the dashboard, so a machine reads drift, and the checks that were skipped, as data. The exit code still reports the outcome: 0 clean, 2 drift, 1 a check could not run
        #[arg(long)]
        json: bool,
    },
    /// Query or extract entries from the changelog
    Changelog {
        #[command(subcommand)]
        command: ChangelogCommands,
    },
    /// Inspect workspace members, dependency graph, and affected packages
    Workspace {
        #[command(subcommand)]
        command: WorkspaceCommands,
    },
    /// Inspect, validate, and surgically update declared manifests
    Manifest {
        #[command(subcommand)]
        command: ManifestCommands,
    },
    /// Manage installed plugins
    #[command(hide = !cfg!(feature = "plugins"))]
    Plugin {
        #[command(subcommand)]
        command: PluginCommands,
    },
    /// External plugin subcommand resolved as `cutver-<subcommand>` from $PATH
    #[command(external_subcommand)]
    External(Vec<String>),
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum ChangelogCommands {
    /// Extract the latest release notes from the changelog
    Latest {
        /// Include the release heading (e.g. '## [0.3.1] - 2026-09-20')
        #[arg(short = 'H', long)]
        include_header: bool,
        /// Explicit path to changelog file (defaults to changelog configured in cutver.toml or CHANGELOG.md)
        #[arg(short, long, value_name = "PATH")]
        path: Option<PathBuf>,
        /// Optional path to an arbitrary MiniJinja template file to format the output
        #[arg(long, value_name = "PATH")]
        template: Option<PathBuf>,
        /// Output release context as structured JSON directly to stdout
        #[arg(long)]
        json: bool,
    },
    /// Extract release notes for a specific version from the changelog
    Show {
        /// The version to extract (e.g. '0.2.0' or 'v0.2.0')
        #[arg(value_name = "VERSION")]
        version: String,
        /// Include the release heading (e.g. '## [0.2.0] - 2026-09-19')
        #[arg(short = 'H', long)]
        include_header: bool,
        /// Explicit path to changelog file (defaults to changelog configured in cutver.toml or CHANGELOG.md)
        #[arg(short, long, value_name = "PATH")]
        path: Option<PathBuf>,
        /// Optional path to an arbitrary MiniJinja template file to format the output
        #[arg(long, value_name = "PATH")]
        template: Option<PathBuf>,
        /// Output release context as structured JSON directly to stdout
        #[arg(long)]
        json: bool,
    },
    /// Preview rendered release notes for a commit range without modifying `CHANGELOG.md`
    Render {
        /// Target release version label (e.g. '1.2.0')
        #[arg(value_name = "VERSION")]
        version: String,
        /// Start Git ref (defaults to latest release tag)
        #[arg(long, value_name = "REF")]
        from: Option<String>,
        /// End Git ref (defaults to HEAD)
        #[arg(long, value_name = "REF")]
        to: Option<String>,
        /// Optional path to a MiniJinja template file
        #[arg(long, value_name = "PATH")]
        template: Option<PathBuf>,
        /// Output rendered notes and structured commits as JSON on stdout
        #[arg(long)]
        json: bool,
    },
    /// Open the changelog, release, or comparison in the browser
    Open {
        /// Optional target release version, compare range (e.g. '0.9.1', 'v1.0.0...v1.1.0', or 'compare')
        #[arg(value_name = "TARGET")]
        target: Option<String>,
        /// Print the resolved URL to stdout instead of launching a browser
        #[arg(long, visible_alias = "dry-run")]
        print_url: bool,
        /// Explicit browser or command to launch
        #[arg(long, value_name = "BROWSER")]
        browser: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Conclusion {
    /// The gate passed for that commit
    Success,
    /// The gate ran and failed for that commit
    Failure,
}

impl From<Conclusion> for crate::config::gates::Conclusion {
    fn from(conclusion: Conclusion) -> Self {
        match conclusion {
            Conclusion::Success => Self::Success,
            Conclusion::Failure => Self::Failure,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BumpLevel {
    /// Increment patch version (e.g. 1.2.3 -> 1.2.4)
    Patch,
    /// Increment minor version (e.g. 1.2.3 -> 1.3.0)
    Minor,
    /// Increment major version (e.g. 1.2.3 -> 2.0.0)
    Major,
    /// Automatically deduce bump level from Conventional Commits since the latest tag
    Auto,
}

impl From<crate::semver_bump::Bump> for BumpLevel {
    fn from(b: crate::semver_bump::Bump) -> Self {
        match b {
            crate::semver_bump::Bump::Patch => BumpLevel::Patch,
            crate::semver_bump::Bump::Minor => BumpLevel::Minor,
            crate::semver_bump::Bump::Major => BumpLevel::Major,
        }
    }
}

impl From<BumpLevel> for crate::bump::BumpLevel {
    fn from(level: BumpLevel) -> Self {
        match level {
            BumpLevel::Patch => crate::bump::BumpLevel::Patch,
            BumpLevel::Minor => crate::bump::BumpLevel::Minor,
            BumpLevel::Major => crate::bump::BumpLevel::Major,
            BumpLevel::Auto => crate::bump::BumpLevel::Auto,
        }
    }
}

impl From<crate::bump::BumpLevel> for BumpLevel {
    fn from(level: crate::bump::BumpLevel) -> Self {
        match level {
            crate::bump::BumpLevel::Patch => BumpLevel::Patch,
            crate::bump::BumpLevel::Minor => BumpLevel::Minor,
            crate::bump::BumpLevel::Major => BumpLevel::Major,
            crate::bump::BumpLevel::Auto => BumpLevel::Auto,
        }
    }
}

/// S1's parse half (#377): one global switch — accepted on either side of the subcommand name, so no command
/// decides whether the diagnostics are reachable — defaulting to off and with no short form. The behaviour is
/// `tests/plugin_process_stderr_verbose.rs`; it lives here because `args/tests.rs` sits at its recorded cap (S7).
#[cfg(test)]
mod verbose_flag {
    use super::Cli;
    use clap::Parser;

    /// The subcommands the flag is exercised on, chosen across families: a release command, a
    /// configuration check, a plugin command and a command whose required arguments make `--verbose`
    /// compete with a parser that has already rejected the invocation.
    fn accepted() -> Vec<Vec<&'static str>> {
        vec![
            vec!["cutver", "doctor", "--verbose"],
            vec!["cutver", "--verbose", "release", "plan"],
            vec!["cutver", "release", "bump", "patch", "--verbose"],
            vec!["cutver", "changelog", "latest", "--verbose"],
            vec!["cutver", "plugin", "list", "--verbose"],
            vec![
                "cutver",
                "gate",
                "attest",
                "ci",
                "--commit",
                "abc",
                "--conclusion",
                "success",
                "--verbose",
            ],
        ]
    }

    #[test]
    fn the_flag_is_global_and_defaults_to_off() {
        for args in accepted() {
            let cli =
                Cli::try_parse_from(args.clone()).unwrap_or_else(|err| panic!("{args:?} must accept --verbose: {err}"));
            assert!(cli.global.verbose, "{args:?} must set the one switch");
        }

        assert!(!Cli::try_parse_from(["cutver", "doctor"]).unwrap().global.verbose);
        assert!(
            !Cli::try_parse_from(["cutver", "doctor", "--no-ci"])
                .unwrap()
                .global
                .verbose
        );
    }

    #[test]
    fn the_flag_has_no_short_form() {
        assert!(
            Cli::try_parse_from(["cutver", "doctor", "-v"]).is_err(),
            "S1 gives the flag no short form, so `-v` is not a second spelling of it"
        );
        assert!(Cli::try_parse_from(["cutver", "doctor", "--verbose"]).is_ok());
    }
}

/// ADR-0005: `--channel` names the prerelease ladder, so the bare word "channel" belongs to it and
/// this surface keeps its qualifier wherever a user reads it. The test is why the qualifier cannot
/// erode silently in a later edit.
#[cfg(test)]
mod ci_output_channel_wording {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn the_ci_flags_name_an_output_channel() {
        let command = Cli::command();

        for id in ["ci", "no_ci"] {
            let arg = command
                .get_arguments()
                .find(|arg| arg.get_id().as_str() == id)
                .unwrap_or_else(|| panic!("the `{id}` flag exists"));
            let help = arg.get_help().map(ToString::to_string).unwrap_or_default();

            assert!(
                help.contains("CI output channel"),
                "`--{}` must name the CI output channel, its help reads: {help}",
                id.replace('_', "-")
            );
        }
    }
}
