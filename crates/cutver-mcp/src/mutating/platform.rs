//! Plan builders for Wave 4 mutating MCP tools (`doctor_fix`, `manifest_set`, `release_rollback`).

use std::path::Path;

use serde_json::{Map, Value};

use super::dry_run_json_plan;
use crate::args::{optional_bool, optional_str, require_str};
use crate::auth::Planned;
use crate::runner::{ContractError, CutverRunner};

pub(super) fn plan_doctor_fix(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let base = vec!["doctor".into(), "--fix".into()];
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".into());
    plan_argv.push("--json".into());

    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".into());
    }
    apply_argv.push("--json".into());
    dry_run_json_plan(runner, root, "doctor_fix", &plan_argv, apply_argv)
}

pub(super) fn plan_manifest_set(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let version = require_str(args, "version")?;
    let mut base = vec!["manifest".into(), "set".into(), version.into()];
    if let Some(path) = optional_str(args, "path")? {
        base.push("--path".into());
        base.push(path.into());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".into());
    plan_argv.push("--json".into());

    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".into());
    }
    apply_argv.push("--json".into());
    dry_run_json_plan(runner, root, "manifest_set", &plan_argv, apply_argv)
}

pub(super) fn plan_release_rollback(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let mut base = vec!["release".into(), "rollback".into()];
    if let Some(tag) = optional_str(args, "tag")? {
        base.push("--tag".into());
        base.push(tag.into());
    }
    let mut plan_argv = base.clone();
    plan_argv.push("--dry-run".into());
    plan_argv.push("--json".into());

    let mut apply_argv = base;
    if optional_bool(args, "dry_run")? {
        apply_argv.push("--dry-run".into());
    }
    apply_argv.push("--json".into());
    dry_run_json_plan(runner, root, "release_rollback", &plan_argv, apply_argv)
}
