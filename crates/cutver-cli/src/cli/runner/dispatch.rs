use crate::cli::args::{Cli, Commands, ConfigCommands, ReleaseCommands, RepoCommands};
use crate::cli::ci;
use crate::cli::machine::{self, FailureCode};
use crate::cli::style::Theme;
use crate::config::gates;

use super::bump::{BumpMode, BumpOutput, run_bump, run_promote_cmd};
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
    crate::cli::events::select(args.global.events);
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
        // The 2.0.0 tree (ADR-0008, S2): the first level is the noun, the second is the verb, and every
        // arm below is the arm its verb had at the first level — same flags, same actor, same output.
        Commands::Release { command } => match command {
            ReleaseCommands::Bump {
                level,
                channel,
                dry_run,
                skip_preflight,
                first_release,
                defer_publish,
                no_push,
                json,
                report,
                package,
            } => {
                if no_push && !defer_publish {
                    print_error(
                        FailureCode::Bump,
                        "`--no-push` requires `--defer-publish`\n  Where: `cutver release bump`, before loading configuration or modifying the workspace\n  Fix: pass `--defer-publish --no-push` to cut the release commit locally without pushing the branch. Creating a local release tag without pushing is a different semantic and is not supported via `--no-push`. Nothing was written, staged, committed or tagged.",
                    );
                    return 1;
                }
                let mut config = match load_config(&warnings, root, args.global.config) {
                    Ok(c) => c,
                    Err(code) => return code,
                };
                if no_push {
                    // S2 (#505): suppress only this invocation's branch push while keeping
                    // `cutver.toml` untouched so `cutver release publish` still pushes the tag.
                    config.publish.push = false;
                }
                run_bump(
                    &config,
                    level,
                    dry_run,
                    &skip_preflight,
                    first_release,
                    BumpMode {
                        defer_publish,
                        channel,
                        package,
                    },
                    BumpOutput { json, report },
                )
            }
            ReleaseCommands::Promote {
                channel,
                dry_run,
                skip_preflight,
                defer_publish,
                no_push,
                json,
                report,
                package,
            } => {
                if no_push && !defer_publish {
                    print_error(
                        FailureCode::Promote,
                        "`--no-push` requires `--defer-publish`\n  Where: `cutver release promote`, before loading configuration or modifying the workspace\n  Fix: pass `--defer-publish --no-push` to cut the promotion commit locally without pushing the branch. Nothing was written, staged, committed or tagged.",
                    );
                    return 1;
                }
                let mut config = match load_config(&warnings, root, args.global.config) {
                    Ok(c) => c,
                    Err(code) => return code,
                };
                if no_push {
                    config.publish.push = false;
                }
                run_promote_cmd(
                    &config,
                    channel,
                    dry_run,
                    &skip_preflight,
                    defer_publish,
                    package.as_deref(),
                    BumpOutput { json, report },
                )
            }
            ReleaseCommands::Plan {
                level,
                channel,
                json,
                skip_preflight,
                first_release,
                package,
            } => {
                let config = match load_config(&warnings, root, args.global.config) {
                    Ok(c) => c,
                    Err(code) => return code,
                };
                run_plan(
                    &config,
                    level,
                    &skip_preflight,
                    first_release,
                    channel,
                    package.as_deref(),
                    json,
                )
            }
            ReleaseCommands::Publish {
                tag,
                commit,
                notes_file,
                require_gate,
                dry_run,
                resume,
                json,
                package,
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
                        package,
                    },
                    json,
                )
            }
            ReleaseCommands::NotesSync {
                tag,
                notes_file,
                plugin,
                dry_run,
                json,
            } => {
                let config = match load_config(&warnings, root, args.global.config) {
                    Ok(c) => c,
                    Err(code) => return code,
                };
                super::notes_sync::run_notes_sync(
                    &config,
                    &crate::bump::NotesSyncRequest {
                        tag,
                        notes_file,
                        plugin,
                        dry_run,
                    },
                    json,
                )
            }
            ReleaseCommands::Status { json } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::release_ops::run_release_status(&c, json),
                Err(code) => code,
            },
            ReleaseCommands::Commits { from, to, json } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::release_ops::run_release_commits(&c, from, to, json),
                Err(code) => code,
            },
            ReleaseCommands::Rollback { tag, dry_run, json } => {
                match load_config(&warnings, root, args.global.config) {
                    Ok(c) => super::release_ops::run_release_rollback(&c, tag, dry_run, json),
                    Err(code) => code,
                }
            }
            ReleaseCommands::Apply {
                level,
                digest,
                channel,
                dry_run,
                json,
            } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::release_verify::run_release_apply(&c, level, &digest, channel, dry_run, json),
                Err(code) => code,
            },
            ReleaseCommands::Verify { json } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::release_verify::run_release_verify(&c, json),
                Err(code) => code,
            },
        },
        Commands::Config { command } => match command {
            ConfigCommands::Init {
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
            ConfigCommands::Show { json } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::config_ops::run_config_show(&c, json),
                Err(code) => code,
            },
            ConfigCommands::Validate { json } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::config_ops::run_config_validate(&c, json),
                Err(code) => code,
            },
            ConfigCommands::Schema { .. } => super::config_ops::run_config_schema(),
            ConfigCommands::Migrate { dry_run, json } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::config_ops::run_config_migrate(&c, dry_run, json),
                Err(code) => code,
            },
            ConfigCommands::Completions { shell } => super::completions::run_config_completions(shell),
        },
        Commands::Repo { command } => match command {
            RepoCommands::Open {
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
            RepoCommands::Info { json } => match load_config(&warnings, root, args.global.config) {
                Ok(c) => super::repo_info::run_repo_info(&c, json),
                Err(code) => code,
            },
        },
        Commands::Changelog { command } => run_changelog(&warnings, root, args.global.config.as_deref(), command),
        Commands::Doctor {
            check_changelog,
            check_notes,
            fix,
            dry_run,
            json,
        } => {
            if dry_run && !fix {
                print_error(FailureCode::Doctor, "`--dry-run` on `doctor` requires `--fix`");
                return 1;
            }
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            if fix {
                return super::doctor_fix::run_doctor_fix(&config, dry_run, json);
            }
            run_doctor(&config, check_changelog, check_notes, json)
        }
        Commands::Gate { command } => run_gate(&warnings, root, args.global.config, command),
        Commands::Workspace { command } => {
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            super::workspace::run_workspace(&config, command)
        }
        Commands::Manifest { command } => {
            let config = match load_config(&warnings, root, args.global.config) {
                Ok(c) => c,
                Err(code) => return code,
            };
            super::manifest::run_manifest(&config, command)
        }
        Commands::Plugin { command } => run_plugin(&warnings, root, args.global.config, command),
        Commands::External(ref ext_args) => run_external(ext_args),
    }
}

/// Parses every `--require-gate` value into a gate name before anything is read or tagged.
fn parse_gates(declared: &[String]) -> Result<Vec<gates::GateName>, gates::GateNameError> {
    declared.iter().map(gates::GateName::parse).collect()
}
