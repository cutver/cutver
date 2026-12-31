//! Mutating MCP tools: argument validation and read-only plan builders feeding `auth::Planned`
//! (`#324` T5, S2, S4, S4a).

pub mod defs;
mod notes_sync;
mod platform;
mod plugins;
mod promote;

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::args::{optional_bool, optional_enum, optional_str, optional_str_array, reject_unknown_keys, require_str};
use crate::auth::{ExecMode, Planned};
use crate::protocol::error_code;
use crate::runner::{ContractError, CutverRunner, RunOutcome};

pub use defs::mutating_tool_defs;

pub fn is_mutating_tool(name: &str) -> bool {
    matches!(
        name,
        "release_bump"
            | "release_promote"
            | "release_publish"
            | "release_notes_sync"
            | "config_init"
            | "gate_attest"
            | "gate_add"
            | "gate_remove"
            | "plugin_add"
            | "plugin_update"
            | "plugin_remove"
            | "plugin_restore"
            | "doctor_fix"
            | "manifest_set"
            | "release_rollback"
    )
}

/// Validates every parameter name against the tool's strict schema (`additionalProperties: false`).
pub fn validate_keys(tool: &str, args: &Map<String, Value>) -> Result<(), (i64, String)> {
    let allowed: &[&str] = match tool {
        "release_bump" => &[
            "root",
            "level",
            "channel",
            "defer_publish",
            "no_push",
            "first_release",
            "skip_preflight",
            "dry_run",
            "package",
        ],
        "release_promote" => &[
            "root",
            "channel",
            "defer_publish",
            "no_push",
            "skip_preflight",
            "dry_run",
            "package",
        ],
        "release_publish" => &[
            "root",
            "tag",
            "commit",
            "notes_file",
            "require_gate",
            "resume",
            "dry_run",
            "package",
        ],
        "release_notes_sync" => &["root", "tag", "notes_file", "plugin", "dry_run"],
        "config_init" => &["root", "update", "force", "no_template", "dry_run"],
        "gate_attest" => &["root", "gate", "commit", "conclusion", "run", "sign_key", "artifacts"],
        "gate_add" | "gate_remove" => &["root", "name", "dry_run"],
        "doctor_fix" => &["root", "dry_run"],
        "manifest_set" => &["root", "version", "path", "dry_run"],
        "release_rollback" => &["root", "tag", "dry_run"],
        "plugin_add" => &[
            "root",
            "name",
            "version",
            "registry",
            "events",
            "manifest_match",
            "force",
            "dry_run",
        ],
        "plugin_update" => &["root", "name", "version", "registry", "dry_run"],
        "plugin_remove" => &["root", "name", "keep_artifact"],
        "plugin_restore" => &["root", "registry", "dry_run"],
        _ => &[],
    };
    reject_unknown_keys(tool, args, allowed)
}

/// Validates arguments and constructs a [`Planned`] stage ready for human elicitation.
///
/// Rejects unknown parameters (so a model cannot smuggle `approved` or `token`) with JSON-RPC
/// `-32602` (`INVALID_PARAMS`). Returns `Ok(Err(ContractError))` when the read-only plan/dry-run
/// probe itself failed, surfacing the CLI's typed error without prompting the human.
pub fn build_plan(
    runner: &CutverRunner,
    name: &str,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    validate_keys(name, args)?;
    let raw_root = require_str(args, "root")?;
    let root = match CutverRunner::canonicalize_root(raw_root) {
        Ok(path) => path,
        Err(err) => return Ok(Err(err)),
    };

    match name {
        "release_bump" => plan_release_bump(runner, &root, args),
        "release_promote" => promote::plan_release_promote(runner, &root, args),
        "release_publish" => plan_release_publish(runner, &root, args),
        "release_notes_sync" => notes_sync::plan_release_notes_sync(runner, &root, args),
        "config_init" => plan_config_init(runner, &root, args),
        "gate_attest" => plan_gate_attest(&root, args),
        "gate_add" => plan_gate_toggle(runner, &root, args, "add"),
        "gate_remove" => plan_gate_toggle(runner, &root, args, "remove"),
        "plugin_add" => plugins::plan_plugin_add(runner, &root, args),
        "plugin_update" => plugins::plan_plugin_update(runner, &root, args),
        "plugin_remove" => plugins::plan_plugin_remove(&root, args),
        "plugin_restore" => plugins::plan_plugin_restore(runner, &root, args),
        "doctor_fix" => platform::plan_doctor_fix(runner, &root, args),
        "manifest_set" => platform::plan_manifest_set(runner, &root, args),
        "release_rollback" => platform::plan_release_rollback(runner, &root, args),
        _ => Err((error_code::INVALID_PARAMS, format!("unknown mutating tool '{name}'"))),
    }
}

fn plan_release_bump(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let mut plan_argv = vec!["release".to_string(), "plan".to_string()];
    let mut apply_argv = vec!["release".to_string(), "bump".to_string()];
    if let Some(level) = optional_enum(args, "level", &["auto", "patch", "minor", "major"])? {
        plan_argv.push(level.to_string());
        apply_argv.push(level.to_string());
    }
    if let Some(ch) = optional_str(args, "channel")? {
        for target in [&mut plan_argv, &mut apply_argv] {
            target.push("--channel".to_string());
            target.push(ch.to_string());
        }
    }
    if let Some(pkg) = optional_str(args, "package")? {
        for target in [&mut plan_argv, &mut apply_argv] {
            target.push("--package".to_string());
            target.push(pkg.to_string());
        }
    }
    if optional_bool(args, "first_release")? {
        plan_argv.push("--first-release".to_string());
        apply_argv.push("--first-release".to_string());
    }
    for step in optional_str_array(args, "skip_preflight")? {
        for target in [&mut plan_argv, &mut apply_argv] {
            target.push("--skip-preflight".to_string());
            target.push(step.clone());
        }
    }
    let defer_publish = optional_bool(args, "defer_publish")?;
    let no_push = optional_bool(args, "no_push")?;
    let dry_run = optional_bool(args, "dry_run")?;
    if no_push && !defer_publish {
        let probe = [
            "release".to_string(),
            "bump".to_string(),
            "--no-push".to_string(),
            "--dry-run".to_string(),
            "--json".to_string(),
        ];
        return match runner.run_json(root, &probe, false) {
            RunOutcome::Failure(err) => Ok(Err(err)),
            _ => Err((
                error_code::INVALID_PARAMS,
                "no_push requires defer_publish: true".to_string(),
            )),
        };
    }
    if defer_publish {
        apply_argv.push("--defer-publish".to_string());
    }
    if no_push {
        apply_argv.push("--no-push".to_string());
    }
    if dry_run {
        apply_argv.push("--dry-run".to_string());
    }
    plan_argv.push("--json".to_string());
    apply_argv.push("--json".to_string());

    // S4a: human authorizes `release plan --json`, which carries the rendered changelog entry (`notes`).
    match runner.run_json(root, &plan_argv, false) {
        RunOutcome::Json { payload, .. } => {
            let body = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
            let summary =
                format!("Options: defer_publish={defer_publish}, no_push={no_push}, dry_run={dry_run}\n{body}");
            Ok(Ok(Planned::new(
                "release_bump",
                root.to_path_buf(),
                summary,
                apply_argv,
                ExecMode::Json,
            )))
        }
        RunOutcome::Failure(err) => Ok(Err(err)),
        RunOutcome::Text { text, .. } => Ok(Ok(Planned::new(
            "release_bump",
            root.to_path_buf(),
            text,
            apply_argv,
            ExecMode::Json,
        ))),
    }
}

fn plan_release_publish(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let tag = require_str(args, "tag")?;
    let mut base = vec![
        "release".to_string(),
        "publish".to_string(),
        "--tag".to_string(),
        tag.to_string(),
    ];
    if let Some(commit) = optional_str(args, "commit")? {
        base.push("--commit".to_string());
        base.push(commit.to_string());
    }
    if let Some(pkg) = optional_str(args, "package")? {
        base.push("--package".to_string());
        base.push(pkg.to_string());
    }
    if let Some(notes) = optional_str(args, "notes_file")? {
        base.push("--notes-file".to_string());
        base.push(notes.to_string());
    }
    for gate in optional_str_array(args, "require_gate")? {
        base.push("--require-gate".to_string());
        base.push(gate);
    }
    if optional_bool(args, "resume")? {
        base.push("--resume".to_string());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".to_string());
    plan_argv.push("--json".to_string());

    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".to_string());
    }
    apply_argv.push("--json".to_string());

    dry_run_json_plan(runner, root, "release_publish", &plan_argv, apply_argv)
}

fn plan_config_init(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let mut base = vec!["config".to_string(), "init".to_string()];
    if optional_bool(args, "update")? {
        base.push("--update".to_string());
    }
    if optional_bool(args, "force")? {
        base.push("--force".to_string());
    }
    if optional_bool(args, "no_template")? {
        base.push("--no-template".to_string());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".to_string());
    plan_argv.push("--json".to_string());

    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".to_string());
    }
    apply_argv.push("--json".to_string());

    dry_run_json_plan(runner, root, "config_init", &plan_argv, apply_argv)
}

fn plan_gate_attest(root: &Path, args: &Map<String, Value>) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let gate = require_str(args, "gate")?;
    let commit = require_str(args, "commit")?;
    let conclusion = optional_enum(args, "conclusion", &["success", "failure"])?.ok_or_else(|| {
        (
            error_code::INVALID_PARAMS,
            "missing required parameter 'conclusion'".to_string(),
        )
    })?;
    let run = optional_str(args, "run")?;
    let sign_key = optional_str(args, "sign_key")?;
    let artifacts = optional_str_array(args, "artifacts")?;
    let mut argv = vec![
        "gate".to_string(),
        "attest".to_string(),
        gate.to_string(),
        "--commit".to_string(),
        commit.to_string(),
        "--conclusion".to_string(),
        conclusion.to_string(),
    ];
    if let Some(url) = run {
        argv.push("--run".to_string());
        argv.push(url.to_string());
    }
    if let Some(key) = sign_key {
        argv.push("--sign-key".to_string());
        argv.push(key.to_string());
    }
    for artifact in &artifacts {
        argv.push("--artifact".to_string());
        argv.push(artifact.clone());
    }
    argv.push("--json".to_string());
    let summary = json!({
        "action": "gate_attest",
        "gate": gate,
        "commit": commit,
        "conclusion": conclusion,
        "run": run,
        "sign_key": sign_key,
        "artifacts": artifacts,
    })
    .to_string();
    Ok(Ok(Planned::new(
        "gate_attest",
        root.to_path_buf(),
        summary,
        argv,
        ExecMode::Json,
    )))
}

fn plan_gate_toggle(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
    verb: &str,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let gate_name = require_str(args, "name")?;
    let tool = if verb == "add" { "gate_add" } else { "gate_remove" };
    let base = vec!["gate".to_string(), verb.to_string(), gate_name.to_string()];
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".to_string());
    plan_argv.push("--json".to_string());

    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".to_string());
    }
    apply_argv.push("--json".to_string());
    dry_run_json_plan(runner, root, tool, &plan_argv, apply_argv)
}

fn dry_run_json_plan(
    runner: &CutverRunner,
    root: &Path,
    tool: &str,
    plan_argv: &[String],
    apply_argv: Vec<String>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    match runner.run_json(root, plan_argv, false) {
        RunOutcome::Json { payload, .. } => {
            let summary = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
            Ok(Ok(Planned::new(
                tool,
                root.to_path_buf(),
                summary,
                apply_argv,
                ExecMode::Json,
            )))
        }
        RunOutcome::Failure(err) => Ok(Err(err)),
        RunOutcome::Text { text, .. } => Ok(Ok(Planned::new(
            tool,
            root.to_path_buf(),
            text,
            apply_argv,
            ExecMode::Json,
        ))),
    }
}
