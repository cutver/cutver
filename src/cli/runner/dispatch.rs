use crate::cli::args::{Cli, Commands};
use crate::cli::ci;
use crate::cli::machine::{self, FailureCode};
use crate::cli::style::Theme;
use crate::config;
use crate::config::gates;

use super::bump::{BumpMode, BumpOutput, run_bump};
use super::changelog::run_changelog;
use super::doctor::run_doctor;
use super::external::run_external;
use super::gate::run_gate;
use super::loading::{load_config, warning_sink};
use super::open::run_open;
use super::plan::run_plan;
use super::plugin::run_plugin;
use super::publish::run_publish;

/// Reports a failure.
///
/// When the invocation asked for machine output, the failure is one JSON envelope on stderr; when
/// it did not, the rendered line is byte-for-byte the one this command always printed. On a detected
/// CI either of them is preceded by one `::error::` annotation on the same stream (S4).
pub fn print_error(code: FailureCode, msg: impl std::fmt::Display) {
    let text = msg.to_string();
    ci::annotate_error(&text);
    if machine::try_emit_failure(code, &text) {
        return;
    }
    let theme = Theme::stderr();
    eprintln!("{} {}", theme.error("Error:"), text);
}

/// Reports a failure whose human line carries its own marker instead of `Error:`.
///
/// The machine path folds the marker into `error.message`, so the diagnosis reads the same in both
/// channels; the human path keeps the exact line it printed before.
pub fn print_error_prefixed(code: FailureCode, prefix: &str, msg: impl std::fmt::Display) {
    let text = msg.to_string();
    let message = format!("{prefix} {text}");
    ci::annotate_error(&message);
    if machine::try_emit_failure(code, &message) {
        return;
    }
    let theme = Theme::stderr();
    eprintln!("{} {}", theme.error(prefix), text);
}

pub fn run(args: Cli) -> i32 {
    machine::select(&args.command);
    ci::select(ci::CiMode::from_flags(args.global.ci, args.global.no_ci));
    // The same seam `--ci` uses (S1): one global flag resolved before dispatch picks a command, so
    // no command can be the reason a plugin's diagnostics are unreachable. It is written to the
    // plugin layer's own state rather than threaded through the manager or the driver constructor,
    // which are public and wide-fanout, and which must not learn about the command line.
    crate::plugin::diag::select(args.global.verbose);
    // One sink for the whole invocation (#438, S7): the "report each sentence once" rule belongs to
    // this run, not to the process, so a command that loads its configuration twice warns once and a
    // second invocation in the same process gets its own warning.
    let warnings = warning_sink();
    // `--root <PATH>` (#346 block 3): the repository this invocation answers about, when the process
    // does not stand in it. It is read here, once, and threaded as a plain path — the rule that turns
    // `None` into the working directory lives in `cli::root`, which each command calls so that an
    // unreadable working directory keeps failing through that command's own sentence and code.
    let root = args.global.root.clone();
    let root = root.as_deref();
    match args.command {
        Commands::Init {
            update,
            force,
            path,
            no_template,
            dry_run,
            json,
        } => {
            // `init` names a directory it writes into rather than one it discovers from, so `--root`
            // supplies the target only when `--path` (the flag that already means this) named none.
            let target = path.or_else(|| root.map(std::path::Path::to_path_buf));
            super::init::run_init(&warnings, target, update, force, no_template, dry_run, json)
        }
        Commands::Changelog { command } => run_changelog(&warnings, root, args.global.config.as_deref(), command),
        Commands::Doctor {
            check_changelog,
            check_notes,
            json,
        } => {
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            run_doctor(&config, check_changelog, check_notes, json)
        }
        Commands::Bump {
            level,
            channel,
            dry_run,
            skip_preflight,
            first_release,
            defer_publish,
            json,
            report,
            ..
        } => {
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            run_bump(
                &config,
                level,
                dry_run,
                &skip_preflight,
                first_release,
                BumpMode { defer_publish, channel },
                BumpOutput { json, report },
            )
        }
        Commands::Plan {
            level,
            channel,
            json,
            skip_preflight,
            first_release,
            ..
        } => {
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            run_plan(&config, level, &skip_preflight, first_release, channel, json)
        }
        Commands::Publish {
            tag,
            commit,
            notes_file,
            require_gate,
            dry_run,
            resume,
            json,
        } => {
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            let required = match parse_gates(&require_gate) {
                Ok(required) => required,
                Err(e) => {
                    print_error(FailureCode::Publish, e);
                    return 1;
                }
            };
            run_publish(
                &config,
                crate::bump::PublishRequest {
                    tag,
                    commit,
                    notes_file,
                    require_gate: required,
                    dry_run,
                    resume,
                    release_date: super::release_date(),
                },
                json,
            )
        }
        Commands::Attest {
            gate,
            commit,
            conclusion,
            run,
            json,
        } => {
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            run_attest(&config, &gate, &commit, conclusion.into(), run.as_deref(), json)
        }
        Commands::Gate { command } => run_gate(&warnings, root, args.global.config, command),
        Commands::Open {
            target,
            print_url,
            browser,
        } => run_open(
            &warnings,
            root,
            args.global.config.as_deref(),
            target.as_deref(),
            print_url,
            browser.as_deref(),
        ),
        Commands::Plugin { command } => run_plugin(&warnings, root, args.global.config, command),
        Commands::External(ref ext_args) => run_external(ext_args),
    }
}

/// `cutver attest`: records one gate's verdict for one commit (#326 S8).
///
/// The command records what somebody else verified; it verifies nothing itself, which is why the
/// docs say an attestation is only as trustworthy as the machine that wrote it (S12).
fn run_attest(
    config: &config::Config,
    gate: &str,
    commit: &str,
    conclusion: gates::Conclusion,
    run: Option<&str>,
    json: bool,
) -> i32 {
    let gate = match gates::GateName::parse(gate) {
        Ok(gate) => gate,
        Err(e) => {
            print_error(FailureCode::Attest, e);
            return 1;
        }
    };
    match gates::record(config, &gate, commit, conclusion, run) {
        Ok(recorded) => report_attestation(&recorded, json),
        Err(e) => {
            print_error(FailureCode::Attest, e);
            1
        }
    }
}

/// Reports the record that was just written, on the channel the invocation asked for (#404 S3).
///
/// The human channel is the one line `attest` always printed; the machine channel is one compact
/// object, and a render that fails is reported through the same envelope rather than panicking.
fn report_attestation(recorded: &gates::Recorded, json: bool) -> i32 {
    if !json {
        println!(
            "attested '{}' as {} for commit {} ({})",
            recorded.attestation.gate, recorded.attestation.conclusion, recorded.attestation.commit, recorded.path
        );
        return 0;
    }
    match render_attest_json(recorded) {
        Ok(object) => {
            println!("{object}");
            0
        }
        Err(source) => {
            print_error(
                FailureCode::Attest,
                format!("failed to render the attestation object: {source}"),
            );
            1
        }
    }
}

/// The machine-readable result of `cutver attest` (#404 S3).
///
/// Field order is part of the contract, so the shape is a struct rather than a map; `src/cli/json.rs`
/// owns the `schemaVersion` this object opens with and the payload keys are snake_case, like every
/// other surface. `run` is present and `null` when the gate named none, so an adapter parses one
/// shape instead of two.
///
/// `path` is the file the record landed in, spelled relative to the workspace root with forward
/// slashes — the spelling the human line prints and the one `publish --require-gate` reads through
/// `gates::path_of`. A wrapper resolves it against the workspace root it already knows instead of
/// re-deriving the attestation directory from `[gates] dir`.
#[derive(serde::Serialize)]
struct AttestJson<'a> {
    gate: &'a gates::GateName,
    commit: &'a str,
    conclusion: &'a gates::Conclusion,
    verified_at: &'a str,
    run: Option<&'a str>,
    path: &'a str,
}

/// Renders one recorded verdict as the compact object `--json` prints: one line, `schemaVersion`
/// first.
fn render_attest_json(recorded: &gates::Recorded) -> Result<String, serde_json::Error> {
    let fields = AttestJson {
        gate: &recorded.attestation.gate,
        commit: &recorded.attestation.commit,
        conclusion: &recorded.attestation.conclusion,
        verified_at: &recorded.attestation.verified_at,
        run: recorded.attestation.run.as_deref(),
        path: &recorded.path,
    };
    serde_json::to_string(&crate::contract::Versioned::new(&fields))
}

/// Parses every `--require-gate` value into a gate name before anything is read or tagged.
fn parse_gates(declared: &[String]) -> Result<Vec<gates::GateName>, gates::GateNameError> {
    declared.iter().map(gates::GateName::parse).collect()
}
