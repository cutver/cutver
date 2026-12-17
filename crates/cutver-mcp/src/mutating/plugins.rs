//! Plan builders for mutating plugin MCP tools (`plugin_add`, `plugin_update`, `plugin_remove`,
//! `plugin_restore`).

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::args::{optional_bool, optional_str, optional_str_array, require_str};
use crate::auth::{ExecMode, Planned};
use crate::runner::{ContractError, CutverRunner, RunOutcome};

pub(super) fn plan_plugin_add(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let plugin = require_str(args, "name")?;
    let mut base = vec!["plugin".to_string(), "add".to_string(), plugin.to_string()];
    if let Some(ver) = optional_str(args, "version")? {
        base.push("--version".to_string());
        base.push(ver.to_string());
    }
    if let Some(reg) = optional_str(args, "registry")? {
        base.push("--registry".to_string());
        base.push(reg.to_string());
    }
    for ev in optional_str_array(args, "events")? {
        base.push("--event".to_string());
        base.push(ev);
    }
    for glob in optional_str_array(args, "manifest_match")? {
        base.push("--manifest-match".to_string());
        base.push(glob);
    }
    if optional_bool(args, "force")? {
        base.push("--force".to_string());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".to_string());
    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".to_string());
    }
    dry_run_text_plan(runner, root, "plugin_add", &plan_argv, apply_argv)
}

pub(super) fn plan_plugin_update(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let mut base = vec!["plugin".to_string(), "update".to_string()];
    if let Some(name) = optional_str(args, "name")? {
        base.push(name.to_string());
    }
    if let Some(ver) = optional_str(args, "version")? {
        base.push("--version".to_string());
        base.push(ver.to_string());
    }
    if let Some(reg) = optional_str(args, "registry")? {
        base.push("--registry".to_string());
        base.push(reg.to_string());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".to_string());
    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".to_string());
    }
    dry_run_text_plan(runner, root, "plugin_update", &plan_argv, apply_argv)
}

pub(super) fn plan_plugin_remove(
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let plugin = require_str(args, "name")?;
    let keep = optional_bool(args, "keep_artifact")?;
    let mut argv = vec!["plugin".to_string(), "remove".to_string(), plugin.to_string()];
    if keep {
        argv.push("--keep-artifact".to_string());
    }
    let summary = json!({
        "action": "plugin_remove",
        "name": plugin,
        "keep_artifact": keep,
    })
    .to_string();
    Ok(Ok(Planned::new(
        "plugin_remove",
        root.to_path_buf(),
        summary,
        argv,
        ExecMode::Text,
    )))
}

pub(super) fn plan_plugin_restore(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let mut base = vec!["plugin".to_string(), "restore".to_string()];
    if let Some(reg) = optional_str(args, "registry")? {
        base.push("--registry".to_string());
        base.push(reg.to_string());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".to_string());
    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".to_string());
    }
    dry_run_text_plan(runner, root, "plugin_restore", &plan_argv, apply_argv)
}

fn dry_run_text_plan(
    runner: &CutverRunner,
    root: &Path,
    tool: &str,
    plan_argv: &[String],
    apply_argv: Vec<String>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    match runner.run_text(root, plan_argv) {
        RunOutcome::Text { text, .. } => Ok(Ok(Planned::new(
            tool,
            root.to_path_buf(),
            text,
            apply_argv,
            ExecMode::Text,
        ))),
        RunOutcome::Failure(err) => Ok(Err(err)),
        RunOutcome::Json { payload, .. } => Ok(Ok(Planned::new(
            tool,
            root.to_path_buf(),
            payload.to_string(),
            apply_argv,
            ExecMode::Text,
        ))),
    }
}
