//! The 2.0.0 shim: the six verbs that moved under a noun stay reachable under their 1.x spelling, and
//! say so once on stderr (ADR-0008, S3).
//!
//! These tests exist because the shim is argv surgery: it runs before `clap` parses, so a mistake here
//! renames a file name or a gate name instead of a command, and no parser test would notice.

use super::super::normalize::{MOVED, normalize_args, rewrite};
use super::*;
use crate::cli::args::{ConfigCommands, ReleaseCommands};

#[test]
fn the_shim_rewrites_every_deprecated_spelling_to_its_group() {
    let spellings = [
        ("bump", "release bump"),
        ("plan", "release plan"),
        ("publish", "release publish"),
        ("init", "config init"),
        ("open", "repo open"),
        ("attest", "gate attest"),
    ];
    assert_eq!(MOVED.len(), spellings.len(), "one row per moved verb, and no other");

    for (verb, replacement) in spellings {
        let (argv, moved) = rewrite(["cutver", verb]);
        let expected: Vec<String> = std::iter::once("cutver")
            .chain(replacement.split(' '))
            .map(str::to_string)
            .collect();
        assert_eq!(argv, expected, "`cutver {verb}` rewrites to `cutver {replacement}`");

        let moved = moved.unwrap_or_else(|| panic!("`cutver {verb}` reports its deprecation"));
        assert_eq!(moved.verb, verb);
        assert_eq!(
            moved.warning(),
            format!("cutver {verb} is deprecated, use cutver {replacement}; it will be removed in 3.0.0")
        );
    }
}

#[test]
fn the_warning_is_one_line_and_stays_off_the_argument_vector() {
    let normalized = normalize_args(["cutver", "bump", "patch", "--json"]);
    assert_eq!(
        normalized,
        vec!["cutver", "release", "bump", "patch", "--json"],
        "the shim edits argv and appends nothing to it: the warning is not a token"
    );

    let warning = MOVED
        .iter()
        .find(|moved| moved.verb == "bump")
        .expect("`bump` is a row")
        .warning();
    assert_eq!(warning.lines().count(), 1, "one warning line, never a block: {warning}");
    assert!(
        !warning.contains('\n') && !warning.trim_end().ends_with('.'),
        "the line is stable and greppable: no wrap and no terminal punctuation to churn in a diff: \
         {warning}"
    );
}

#[test]
fn the_rest_of_the_line_survives_and_still_parses_to_the_moved_verb() {
    let (argv, moved) = rewrite(["cutver", "bump", "patch", "--dry-run", "-fr"]);
    assert_eq!(
        argv,
        vec!["cutver", "release", "bump", "patch", "--dry-run", "--first-release"]
    );
    assert!(moved.is_some(), "the deprecated spelling says so");

    let Commands::Release {
        command:
            ReleaseCommands::Bump {
                level,
                dry_run,
                first_release,
                ..
            },
    } = Cli::try_parse_from(argv).expect("the rewrite parses").command
    else {
        panic!("the rewrite reaches `release bump`");
    };
    assert_eq!(level, BumpLevel::Patch);
    assert!(dry_run && first_release);

    // `-nt` is still read as `--no-template`, now under its group (PRESERVE).
    let (argv, _) = rewrite(["cutver", "init", "-nt"]);
    assert_eq!(argv, vec!["cutver", "config", "init", "--no-template"]);
    assert!(matches!(
        Cli::try_parse_from(argv).expect("the rewrite parses").command,
        Commands::Config {
            command: ConfigCommands::Init { no_template: true, .. }
        }
    ));
}

#[test]
fn the_shim_leaves_a_flag_value_that_spells_a_verb_alone() {
    // `--config` names the file `bump`: renaming it would answer a question nobody asked.
    let (argv, moved) = rewrite(["cutver", "--config", "bump", "doctor"]);
    assert_eq!(argv, vec!["cutver", "--config", "bump", "doctor"]);
    assert!(moved.is_none(), "a flag value is not a command");

    // Same for the short form, and for `--root`.
    let (argv, moved) = rewrite(["cutver", "-c", "init", "doctor"]);
    assert_eq!(argv, vec!["cutver", "-c", "init", "doctor"]);
    assert!(moved.is_none());

    let (argv, moved) = rewrite(["cutver", "--root", "plan", "doctor"]);
    assert_eq!(argv, vec!["cutver", "--root", "plan", "doctor"]);
    assert!(moved.is_none());

    // A gate named `open` is a positional value under a verb that did not move.
    let attest = [
        "cutver",
        "gate",
        "attest",
        "open",
        "--commit",
        "abc1234",
        "--conclusion",
        "success",
    ];
    let (argv, moved) = rewrite(attest);
    assert_eq!(argv, attest.to_vec());
    assert!(moved.is_none(), "the gate `open` is a value, not the verb `open`");
}

#[test]
fn the_shim_rewrites_nothing_after_the_separator() {
    let command_line = ["cutver", "--", "bump", "patch"];
    let (argv, moved) = rewrite(command_line);
    assert_eq!(argv, command_line.to_vec());
    assert!(moved.is_none(), "nothing after `--` is a command this shim may rename");

    let command_line = ["cutver", "release", "bump", "--", "plan"];
    let (argv, moved) = rewrite(command_line);
    assert_eq!(argv, command_line.to_vec());
    assert!(moved.is_none());
}

#[test]
fn the_shim_reports_one_deprecation_even_when_the_word_repeats() {
    // The second `bump` is the value of `--skip-preflight`; one invocation gets one warning line.
    let (argv, moved) = rewrite(["cutver", "bump", "--skip-preflight", "bump"]);
    assert_eq!(argv, vec!["cutver", "release", "bump", "--skip-preflight", "bump"]);
    assert_eq!(moved.map(|moved| moved.verb), Some("bump"));
}

#[test]
fn a_canonical_spelling_is_rewritten_to_itself_and_warns_nothing() {
    for command_line in [
        vec!["cutver", "release", "bump", "patch"],
        vec!["cutver", "config", "init"],
        vec!["cutver", "repo", "open"],
        vec!["cutver", "gate", "attest", "ci"],
        vec!["cutver", "doctor"],
        vec!["cutver", "changelog", "open"],
    ] {
        let (argv, moved) = rewrite(command_line.clone());
        assert_eq!(argv, command_line, "a canonical spelling is left alone");
        assert!(moved.is_none(), "{command_line:?} is not deprecated");
    }
}
