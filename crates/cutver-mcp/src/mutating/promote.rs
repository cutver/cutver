//! Plan builder for the `release_promote` mutating MCP tool.

use std::path::Path;

use serde_json::{Map, Value};

use crate::args::{optional_bool, optional_str, optional_str_array};
use crate::auth::{ExecMode, Planned};
use crate::protocol::error_code;
use crate::runner::{ContractError, CutverRunner, RunOutcome};

pub(super) fn plan_release_promote(
    runner: &CutverRunner,
    root: &Path,
    args: &Map<String, Value>,
) -> Result<Result<Planned, ContractError>, (i64, String)> {
    let channel = optional_str(args, "channel")?.unwrap_or("stable");
    let defer_publish = optional_bool(args, "defer_publish")?;
    let no_push = optional_bool(args, "no_push")?;
    let dry_run = optional_bool(args, "dry_run")?;
    let skip_preflight = optional_str_array(args, "skip_preflight")?;

    if no_push && !defer_publish {
        let probe = [
            "release".to_string(),
            "promote".to_string(),
            channel.to_string(),
            "--no-push".to_string(),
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

    let mut plan_argv = vec![
        "release".to_string(),
        "plan".to_string(),
        "--channel".to_string(),
        channel.to_string(),
    ];
    let mut apply_argv = vec!["release".to_string(), "promote".to_string(), channel.to_string()];
    for step in &skip_preflight {
        for target in [&mut plan_argv, &mut apply_argv] {
            target.push("--skip-preflight".to_string());
            target.push(step.clone());
        }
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

    match runner.run_json(root, &plan_argv, false) {
        RunOutcome::Json { payload, .. } => {
            let current = payload
                .get("current_version")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !current.is_empty() && !current.contains('-') {
                let probe = [
                    "release".to_string(),
                    "promote".to_string(),
                    channel.to_string(),
                    "--dry-run".to_string(),
                    "--json".to_string(),
                ];
                if let RunOutcome::Failure(err) = runner.run_json(root, &probe, false) {
                    return Ok(Err(err));
                }
            }
            let body = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
            let summary = format!(
                "Options: channel={channel}, defer_publish={defer_publish}, no_push={no_push}, dry_run={dry_run}\n{body}"
            );
            Ok(Ok(Planned::new(
                "release_promote",
                root.to_path_buf(),
                summary,
                apply_argv,
                ExecMode::Json,
            )))
        }
        RunOutcome::Failure(err) => Ok(Err(err)),
        RunOutcome::Text { text, .. } => Ok(Ok(Planned::new(
            "release_promote",
            root.to_path_buf(),
            text,
            apply_argv,
            ExecMode::Json,
        ))),
    }
}
