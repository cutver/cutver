//! `cutver gate add|remove|list`: `[gates] require` edited surgically (ADR-0006 rule 2, S2-S4).
//!
//! The mutators edit that one key and nothing else, through `crate::config::gates::edit`, so a project
//! keeps its comments, key order and formatting (`CONTRACT.md:72`). The refusals are refusals with an
//! exit code and a message that names the gate and the file — never a silent no-op — and every action
//! answers `--json`, because a primitive nobody can read is not composable (rule 4).
//!
//! `add` and `remove` also print the next-steps block below: which command goes where, in what order,
//! what this tool will not do, and the two traps this repository measured. It is channel-neutral by
//! design (CONTRACT.md:222): steps and a path to a template, never a vendor's file format, because the
//! core writes no workflow file. That block belongs to the human channel only — `--json` and `list`
//! print none of it.

use std::path::{Path, PathBuf};

use crate::cli::args::GateCommands;
use crate::cli::machine::FailureCode;
use crate::config::Config;
use crate::config::gates::{self, GateName};
use crate::warnings::WarningSink;

use super::dispatch::print_error;
use super::loading::load_config_with_path;

mod attest;
mod inspect;
mod verify;

/// The next-steps block `add` and `remove` print, verbatim.
///
/// Channel-neutral on purpose: the two steps, the order that makes them work, what `cutver` refuses to
/// do for the caller, and the two traps this repository hit wiring its own two-gate release by hand
/// (ADR-0006, `Context`). The template it names is a file a user reads and copies; the core prints no
/// YAML.
const NEXT_STEPS: &str = "\
Next steps:
  1. Run each gate on the release commit, in the job that can prove it, and record the verdict there:
       cutver gate attest <gate> --commit \"$(git rev-parse HEAD)\" --conclusion success --run <run-url>
  2. Publish only after the attestations exist, so the release reads the ones that do:
       cutver release publish --tag <tag> --commit \"$(git rev-parse HEAD)\" --require-gate <gate>

  Where the steps go: the attest step belongs to the job that already runs the gate, and the publish
  step belongs to the job that closes the release, after it. Neither is a file cutver writes — this
  command edits cutver.toml and nothing else — so the workflow that carries them is yours to change.
  A readable GitHub Actions template to copy from is examples/github-actions-gates.yml.

  Two traps, both measured in this repository:
    - actions/upload-artifact skips hidden paths, so a [gates] dir under .cutver/ needs
      include-hidden-files: true, or the attestation never leaves the job that wrote it.
    - a workflow that pins its job list fails its own contract test until the pin names the new job.

  What this will not do: run a gate, record a verdict, decide that a gate passed, or edit a workflow.
  An attestation is an unsigned record anyone can forge, so it is only as trustworthy as the machine
  that wrote it: protect [gates] dir the way you protect the token that pushes the tag.";

pub fn run_gate(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    command: GateCommands,
) -> i32 {
    match command {
        GateCommands::Add { name, dry_run, json } => {
            mutate(warnings, root, config_override, name, gates::Action::Add, dry_run, json)
        }
        GateCommands::Remove { name, dry_run, json } => mutate(
            warnings,
            root,
            config_override,
            name,
            gates::Action::Remove,
            dry_run,
            json,
        ),
        GateCommands::List { commit, json } => list(warnings, root, config_override, commit, json),
        // `attest` writes no `[gates]` key; it records the verdict the other three answer about, which is
        // why it reports through its own module instead of the edit path above.
        GateCommands::Attest {
            gate,
            commit,
            conclusion,
            run,
            sign_key,
            artifact,
            json,
        } => attest::run(
            warnings,
            root,
            config_override,
            attest::Request {
                gate,
                commit,
                conclusion: conclusion.into(),
                run,
                sign_key,
                artifacts: artifact,
                json,
            },
        ),
        GateCommands::Verify { gate, commit, json } => {
            verify::run(warnings, root, config_override, verify::Request { gate, commit, json })
        }
        GateCommands::Inspect { gate, json } => inspect::run_inspect(warnings, root, config_override, gate, json),
        GateCommands::Trust { json } => inspect::run_trust(warnings, root, config_override, json),
    }
}

/// Plans one edit, applies it unless this is a rehearsal, and reports it.
fn mutate(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    name: String,
    action: gates::Action,
    dry_run: bool,
    json: bool,
) -> i32 {
    let (config, path) = match load_config_with_path(warnings, root, config_override) {
        Ok(pair) => pair,
        Err(code) => return code,
    };
    let label = gates::relative(&config, &path);
    let gate = match GateName::parse(&name) {
        Ok(gate) => gate,
        Err(error) => {
            return refuse(gates::EditError::Name {
                action,
                gate: name,
                reason: error.reason,
                path: label,
            });
        }
    };
    let planned = match action {
        gates::Action::Add => gates::plan_add(&config, &path, &gate),
        gates::Action::Remove => gates::plan_remove(&config, &path, &gate),
    };
    let edit = match planned {
        Ok(edit) => edit,
        Err(error) => return refuse(error),
    };
    if !dry_run && let Err(error) = gates::apply(&edit, &path) {
        return refuse(error);
    }
    if json {
        return match render_edit_json(&edit, dry_run) {
            Ok(object) => {
                println!("{object}");
                0
            }
            Err(source) => {
                print_error(
                    FailureCode::Config,
                    format!("failed to render the gate object: {source}"),
                );
                1
            }
        };
    }
    print_report(&edit, dry_run);
    println!("\n{NEXT_STEPS}");
    0
}

/// Reports a refusal on the channel the invocation asked for, and exits `1`.
///
/// Every gate refusal is `FailureCode::Config`, and that is deliberate rather than a missing class: a
/// gate declared twice, or not declared at all, is a `cutver.toml` problem. The machine contract's
/// codes are stable values every consumer already handles, so a fifth spelling of "the configuration
/// says something this command cannot do" would buy no information and cost a documented surface in
/// every place the codes are enumerated (ADR-0006 rule 4). The reasoning is repeated at its source,
/// `gates::EditError`.
fn refuse(error: gates::EditError) -> i32 {
    print_error(FailureCode::Config, error);
    1
}

/// The report `add` and `remove` print before the next steps.
fn print_report(edit: &gates::Edit, dry_run: bool) {
    let gate = edit.gate.as_str();
    let path = edit.path.as_str();
    if dry_run {
        println!(
            "would {} gate '{gate}' in [gates] require ({path}, --dry-run: nothing was written)",
            edit.action.verb()
        );
        println!("{}", table_excerpt(&edit.new_text));
    } else {
        println!("{} gate '{gate}' in [gates] require ({path})", edit.action.done());
    }
    if edit.action == gates::Action::Remove && edit.require.is_empty() {
        let state = if dry_run { "would be empty" } else { "is now empty" };
        println!(
            "[gates] require {state}: the key stays, and a release requires no gate until one is declared ({path})"
        );
    }
}

/// The exact bytes a rehearsal would write for the table it edits, as `toml_edit` renders them.
fn table_excerpt(new_text: &str) -> String {
    let lines: Vec<&str> = new_text.lines().collect();
    match lines.iter().position(|line| line.trim_end() == "[gates]") {
        Some(start) => lines[start..]
            .iter()
            .enumerate()
            .take_while(|(index, line)| *index == 0 || !line.starts_with('['))
            .map(|(_, line)| *line)
            .collect::<Vec<&str>>()
            .join("\n"),
        // A dotted spelling (`gates.require = [...]`) has no header of its own: print the key lines.
        None => lines
            .iter()
            .filter(|line| {
                let trimmed = line.trim_start();
                trimmed.starts_with("require") || trimmed.starts_with("gates.")
            })
            .copied()
            .collect::<Vec<&str>>()
            .join("\n"),
    }
}

/// The machine-readable result of `add` and `remove`: what was asked for and what the file declares
/// afterwards, whether or not this run wrote it.
#[derive(serde::Serialize)]
struct MutateJson<'a> {
    action: &'a str,
    gate: &'a GateName,
    path: &'a str,
    require: &'a [GateName],
    dry_run: bool,
    written: bool,
}

/// The machine-readable result of `list`: the commit it answered for, the directory those answers came
/// from, and one entry per declared gate.
///
/// `dir` is `null` when `[gates] dir` is not declared, and `attested` is `null` when no commit was named
/// or no directory was: a consumer must not read "no attestation" out of a question nobody asked.
#[derive(serde::Serialize)]
struct ListJson<'a> {
    commit: Option<&'a str>,
    dir: Option<&'a str>,
    gates: Vec<GateJson<'a>>,
}

#[derive(serde::Serialize)]
struct GateJson<'a> {
    name: &'a GateName,
    attested: Option<bool>,
}

/// Renders one edit as the compact object `--json` prints: one line, `schemaVersion` first.
fn render_edit_json(edit: &gates::Edit, dry_run: bool) -> Result<String, serde_json::Error> {
    let fields = MutateJson {
        action: edit.action.as_str(),
        gate: &edit.gate,
        path: &edit.path,
        require: &edit.require,
        dry_run,
        written: !dry_run,
    };
    serde_json::to_string(&crate::contract::Versioned::new(&fields))
}

/// Reports the declaration, and — when a commit and a declared directory make it answerable — whether
/// each gate holds an attestation for that commit.
fn list(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    commit: Option<String>,
    json: bool,
) -> i32 {
    let (config, path) = match load_config_with_path(warnings, root, config_override) {
        Ok(pair) => pair,
        Err(code) => return code,
    };
    let label = gates::relative(&config, &path);
    let declared_dir = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| gates::declared_dir(&text));
    // An attestation is read only when the caller named a commit and the project named its directory:
    // answering out of the default one would report a lookup nobody asked for (S2).
    let looked_up = commit.as_deref().filter(|_| declared_dir.is_some()).map(|sha| {
        config
            .gates
            .require
            .iter()
            .map(|gate| gates::read(&config, gate).filter(|recorded| recorded.covers(sha)))
            .collect::<Vec<_>>()
    });
    if json {
        let fields = ListJson {
            commit: commit.as_deref(),
            dir: declared_dir.as_deref(),
            gates: config
                .gates
                .require
                .iter()
                .enumerate()
                .map(|(index, name)| GateJson {
                    name,
                    attested: looked_up.as_ref().map(|records| records[index].is_some()),
                })
                .collect(),
        };
        return match serde_json::to_string(&crate::contract::Versioned::new(&fields)) {
            Ok(object) => {
                println!("{object}");
                0
            }
            Err(source) => {
                print_error(
                    FailureCode::Config,
                    format!("failed to render the gate object: {source}"),
                );
                1
            }
        };
    }
    print_list(&config, &label, commit.as_deref(), looked_up.as_deref());
    0
}

/// The human report of `list`: the declaration in its own order, then what could and could not be
/// answered. A gate without an attestation is a finding, so `list` never refuses.
fn print_list(config: &Config, path: &str, commit: Option<&str>, records: Option<&[Option<gates::Attestation>]>) {
    let declared = &config.gates.require;
    if declared.is_empty() {
        println!("[gates] require ({path}) declares no gate: `cutver gate add <NAME>` declares the first one");
        return;
    }
    match (commit, records) {
        (Some(sha), Some(records)) => {
            println!("[gates] require ({path}), for commit {sha}, in declaration order:");
            let width = declared.iter().map(|gate| gate.as_str().len()).max().unwrap_or(0);
            for (gate, recorded) in declared.iter().zip(records) {
                let name = gate.as_str();
                match recorded {
                    Some(attestation) => println!(
                        "  {name:<width$}  attested {} ({})",
                        attestation.conclusion, attestation.verified_at
                    ),
                    None => println!("  {name:<width$}  no attestation"),
                }
            }
        }
        (Some(_), None) => {
            println!("[gates] require ({path}), in declaration order:");
            for gate in declared {
                println!("  {gate}");
            }
            println!(
                "\n[gates] dir is not declared in {path}, so no attestation was looked up: declare the directory `cutver gate attest` writes to (its default is {}) and re-run.",
                gates::DEFAULT_DIR
            );
        }
        _ => {
            println!("[gates] require ({path}), in declaration order:");
            for gate in declared {
                println!("  {gate}");
            }
            println!(
                "\nNo commit named: `cutver gate list --commit <SHA>` reports whether each gate has an attestation for it."
            );
        }
    }
}
