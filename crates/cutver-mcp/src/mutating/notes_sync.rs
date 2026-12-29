//! Plan builder for the `release_notes_sync` mutating MCP tool (ADR-0014).

use std::path::Path;

use serde_json::{Map, Value};

use crate::args::{optional_bool, optional_str, require_str};
use crate::auth::Planned;
use crate::runner::{ContractError, CutverRunner};

use super::dry_run_json_plan;

pub(super) fn plan_release_notes_sync(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let tag = require_str(args, "tag")?;
    let mut base = vec![
        "release".to_string(),
        "notes-sync".to_string(),
        "--tag".to_string(),
        tag.to_string(),
    ];
    if let Some(notes_file) = optional_str(args, "notes_file")? {
        base.push("--notes-file".to_string());
        base.push(notes_file.to_string());
    }
    if let Some(plugin) = optional_str(args, "plugin")? {
        base.push("--plugin".to_string());
        base.push(plugin.to_string());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".to_string());
    plan_argv.push("--json".to_string());

    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".to_string());
    }
    apply_argv.push("--json".to_string());

    dry_run_json_plan(runner, root, "release_notes_sync", &plan_argv, apply_argv)
}
