//! The 2.0.0 noun taxonomy (ADR-0008): the groups clap parses and the verbs they hold.
//!
//! Covers S1 and S2. The rule S1 states — first level is a noun, second level is the verb — is asserted
//! against `Cli::command()`, because a group that quietly regains a verb at the first level is exactly
//! the regression this feature exists to prevent and no flag-level test would see it. The shim that
//! keeps a 1.x spelling reachable is next door, in `deprecated_spellings.rs` (S3).

use clap::CommandFactory;

use super::*;
use crate::cli::args::{ConfigCommands, GateCommands, ReleaseCommands, RepoCommands};

/// The command line a test writes, parsed the way the shell hands it over.
fn parses(argv: &[&str]) -> Commands {
    let mut argv = argv.to_vec();
    argv.insert(0, "cutver");
    Cli::try_parse_from(argv).expect("the invocation parses").command
}

/// The command line a test writes, parsed and reduced to the verb under `cutver gate`.
fn gate(cli: Cli) -> GateCommands {
    match cli.command {
        Commands::Gate { command } => command,
        other => panic!("expected a gate command, got {other:?}"),
    }
}

#[test]
fn the_release_group_holds_the_three_verbs_that_cut_a_release() {
    let Commands::Release {
        command:
            ReleaseCommands::Bump {
                level,
                dry_run,
                json,
                report,
                defer_publish,
                ..
            },
    } = parses(&[
        "release",
        "bump",
        "patch",
        "--dry-run",
        "--json",
        "--report",
        "out.json",
        "--defer-publish",
    ])
    else {
        panic!("`release bump` is a release verb");
    };
    assert_eq!(level, BumpLevel::Patch);
    assert!(dry_run);
    assert!(json);
    assert_eq!(report, Some(PathBuf::from("out.json")));
    assert!(defer_publish);

    let Commands::Release {
        command: ReleaseCommands::Plan { level, json, .. },
    } = parses(&["release", "plan", "minor", "--json"])
    else {
        panic!("`release plan` is a release verb");
    };
    assert_eq!(level, BumpLevel::Minor);
    assert!(json);

    let Commands::Release {
        command:
            ReleaseCommands::Publish {
                tag,
                commit,
                require_gate,
                resume,
                ..
            },
    } = parses(&[
        "release",
        "publish",
        "--tag",
        "v1.3.0",
        "--commit",
        "abc1234",
        "--require-gate",
        "ci",
        "--resume",
    ])
    else {
        panic!("`release publish` is a release verb");
    };
    assert_eq!(tag, "v1.3.0");
    assert_eq!(commit.as_deref(), Some("abc1234"));
    assert_eq!(require_gate, vec!["ci".to_string()]);
    assert!(resume);
}

#[test]
fn config_init_and_repo_open_keep_the_flags_their_verb_had() {
    let Commands::Config {
        command:
            ConfigCommands::Init {
                update,
                force,
                path,
                no_template,
                dry_run,
                json,
            },
    } = parses(&[
        "config",
        "init",
        "--update",
        "--force",
        "--path",
        "sub/dir",
        "--no-template",
        "--dry-run",
        "--json",
    ])
    else {
        panic!("`config init` is the configuration verb");
    };
    assert!(update && force && no_template && dry_run && json);
    assert_eq!(path, Some(PathBuf::from("sub/dir")));

    let Commands::Repo {
        command: RepoCommands::Open {
            target,
            print_url,
            browser,
        },
    } = parses(&["repo", "open", "v1.0.0...v1.1.0", "--print-url", "--browser", "firefox"])
    else {
        panic!("`repo open` is the repository verb");
    };
    assert_eq!(target.as_deref(), Some("v1.0.0...v1.1.0"));
    assert!(print_url);
    assert_eq!(browser.as_deref(), Some("firefox"));

    let Commands::Repo {
        command: RepoCommands::Open { print_url, .. },
    } = parses(&["repo", "open", "--dry-run"])
    else {
        panic!("`--dry-run` stays the visible alias of `--print-url`");
    };
    assert!(print_url, "the alias moved with the flag");
}

#[test]
fn gate_attest_joins_the_gate_family_with_the_flags_it_had() {
    let Commands::Gate {
        command:
            GateCommands::Attest {
                gate,
                commit,
                conclusion,
                run,
                json,
                ..
            },
    } = parses(&[
        "gate",
        "attest",
        "ci",
        "--commit",
        "abc1234",
        "--conclusion",
        "failure",
        "--run",
        "https://ci.example/run/7",
        "--json",
    ])
    else {
        panic!("`gate attest` is a gate verb");
    };
    assert_eq!(gate, "ci");
    assert_eq!(commit, "abc1234");
    assert_eq!(conclusion, Conclusion::Failure);
    assert_eq!(run.as_deref(), Some("https://ci.example/run/7"));
    assert!(json);
    assert!(
        GateCommands::Attest {
            gate: "ci".into(),
            commit: "abc1234".into(),
            conclusion: Conclusion::Success,
            run: None,
            sign_key: None,
            artifact: Vec::new(),
            json,
        }
        .wants_json(),
        "`--json` selects the enveloped failure channel, like every other gate action"
    );

    // The three actions that were already there are untouched (PRESERVE).
    for argv in [
        vec!["gate", "add", "ci"],
        vec!["gate", "remove", "ci"],
        vec!["gate", "list", "--commit", "abc1234"],
    ] {
        assert!(matches!(
            parses(&argv),
            Commands::Gate {
                command: GateCommands::Add { .. } | GateCommands::Remove { .. } | GateCommands::List { .. }
            }
        ));
    }
}

#[test]
fn the_help_of_each_new_verb_is_an_answer_rather_than_a_parse_error() {
    let questions: [&[&str]; 7] = [
        &["release"],
        &["release", "bump"],
        &["release", "plan"],
        &["release", "publish"],
        &["config", "init"],
        &["repo", "open"],
        &["gate", "attest"],
    ];
    for argv in questions {
        let mut argv: Vec<&str> = std::iter::once("cutver")
            .chain(argv.iter().copied())
            .collect::<Vec<&str>>();
        argv.push("--help");
        match Cli::try_parse_from(argv.clone()) {
            Err(err) => assert!(
                matches!(
                    err.kind(),
                    clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
                ),
                "{argv:?} must be accepted: {err}"
            ),
            Ok(_) => panic!("{argv:?} must be accepted"),
        }
    }
}

#[test]
fn the_first_level_is_a_noun_and_the_moved_verbs_are_gone() {
    let root = Cli::command();
    let names: Vec<&str> = root.get_subcommands().map(clap::Command::get_name).collect();

    for noun in [
        "release",
        "config",
        "repo",
        "gate",
        "changelog",
        "plugin",
        "doctor",
        "workspace",
        "manifest",
    ] {
        assert!(names.contains(&noun), "`{noun}` is a first-level noun: {names:?}");
    }
    for verb in ["bump", "plan", "publish", "init", "open", "attest"] {
        assert!(
            !names.contains(&verb),
            "`{verb}` is a verb and lives under its noun: {names:?}"
        );
    }
    assert!(
        root.find_subcommand("gate")
            .is_some_and(|gate| gate.get_subcommands().any(|sub| sub.get_name() == "verify")),
        "ADR-0021 fills the reserved `gate verify` slot"
    );
}

#[test]
fn attest_parses_its_arguments_and_requires_a_conclusion() {
    let cli = Cli::try_parse_from([
        "cutver",
        "gate",
        "attest",
        "ci",
        "--commit",
        "abc1234",
        "--conclusion",
        "success",
    ])
    .unwrap();
    let GateCommands::Attest {
        gate,
        commit,
        conclusion,
        run,
        ..
    } = gate(cli)
    else {
        panic!("expected attest")
    };
    assert_eq!(gate, "ci");
    assert_eq!(commit, "abc1234");
    assert_eq!(conclusion, Conclusion::Success);
    assert!(run.is_none(), "the run is optional");

    let cli = Cli::try_parse_from([
        "cutver",
        "gate",
        "attest",
        "e2e-linux",
        "--commit",
        "abc1234",
        "--conclusion",
        "failure",
        "--run",
        "https://ci.example/run/7",
    ])
    .unwrap();
    let GateCommands::Attest { conclusion, run, .. } = into_gate(cli) else {
        panic!("expected attest")
    };
    assert_eq!(conclusion, Conclusion::Failure);
    assert_eq!(run.as_deref(), Some("https://ci.example/run/7"));

    // The conclusion is a closed set, and both `--commit` and `--conclusion` are required.
    assert!(
        Cli::try_parse_from([
            "cutver",
            "gate",
            "attest",
            "ci",
            "--commit",
            "abc1234",
            "--conclusion",
            "maybe"
        ])
        .is_err()
    );
    assert!(Cli::try_parse_from(["cutver", "gate", "attest", "ci", "--commit", "abc1234"]).is_err());
    assert!(Cli::try_parse_from(["cutver", "gate", "attest", "ci", "--conclusion", "success"]).is_err());
    assert!(
        Cli::try_parse_from([
            "cutver",
            "gate",
            "attest",
            "--commit",
            "abc1234",
            "--conclusion",
            "success"
        ])
        .is_err()
    );
}
