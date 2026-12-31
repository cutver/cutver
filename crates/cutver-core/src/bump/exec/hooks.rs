//! The `[hooks]` shell steps and `lifecycle.v1` dispatches of a release (ADR-0019).
//!
//! Every shell hook runs sequentially through the shared bounded spawn with explicit `root_dir`,
//! optional per-hook `timeout_seconds` (falling back to `[hooks] default_timeout`), optional `env`,
//! and optional `when`/`channels` filtering.

use std::io;
use std::path::Path;
use std::process::ExitStatus;
use std::time::Duration;

use semver::Version;

use crate::bump::Error;
use crate::bump::exec::command::{HookVars, format_hook_command, is_known_lockfile};
use crate::bump::exec::guard::bump_level_name;
use crate::bump::types::BumpLevel;
use crate::changelog;
use crate::config::{Config, HookSpec};
use crate::git;
use crate::plugin::PluginManager;
use crate::plugin::dto::{PostBumpPayload, PreBumpPayload};
use crate::preflight::{Ended, run_supervised_with_env};

mod failure;
mod lifecycle;

pub(crate) use failure::{run_on_publish_failed_best_effort, run_on_rollback_best_effort};
pub(crate) use lifecycle::{
    run_post_commit, run_post_notes_sync, run_post_promote, run_post_push, run_post_release_shell, run_post_tag,
    run_pre_promote, run_pre_publish,
};

/// A hook that did not end in success.
pub(super) enum HookFailure {
    Spawn(io::Error),
    Status(ExitStatus),
    TimedOut { timeout: u64, elapsed_ms: u128 },
}

/// Renders and runs every command in `spec` when it matches `channel`.
pub(super) fn run_spec(
    config: &Config,
    spec: Option<&HookSpec>,
    interp_ctx: &changelog::InterpolationContext,
    vars: &HookVars<'_>,
    dry_run: bool,
) -> Result<Option<String>, HookRunError> {
    let Some(spec) = spec else {
        return Ok(None);
    };
    if !spec.matches_channel(vars.channel) {
        return Ok(None);
    }
    let timeout = spec
        .timeout_seconds
        .or(config.hooks.default_timeout)
        .map(Duration::from_secs);
    let mut rendered_cmds = Vec::with_capacity(spec.commands.len());
    for raw in &spec.commands {
        let cmd = format_hook_command(raw, interp_ctx, vars).map_err(|e| HookRunError::Render(Box::new(e)))?;
        if !dry_run {
            run_command(&config.root_dir, &cmd, timeout, &spec.env).map_err(|failure| HookRunError::Exec {
                command: cmd.clone(),
                failure,
            })?;
        }
        rendered_cmds.push(cmd);
    }
    Ok(Some(rendered_cmds.join(" && ")))
}

pub(super) enum HookRunError {
    Render(Box<Error>),
    Exec { command: String, failure: HookFailure },
}

fn run_command(
    dir: &Path,
    command: &str,
    timeout: Option<Duration>,
    env: &std::collections::BTreeMap<String, String>,
) -> Result<(), HookFailure> {
    match run_supervised_with_env(command, dir, timeout, env) {
        Ok(Ended::Exited(status)) if status.success() => Ok(()),
        Ok(Ended::Exited(status)) => Err(HookFailure::Status(status)),
        Ok(Ended::TimedOut { timeout, elapsed }) => Err(HookFailure::TimedOut {
            timeout: timeout.as_secs(),
            elapsed_ms: elapsed.as_millis(),
        }),
        Err(e) => Err(HookFailure::Spawn(e.into_io())),
    }
}

/// Runs `[hooks] pre_bump`, aborting before any manifest write on failure.
pub(crate) fn run_pre_bump_hook(
    config: &Config,
    interp_ctx: &changelog::InterpolationContext,
    vars: &HookVars<'_>,
    dry_run: bool,
) -> Result<Option<String>, Error> {
    match run_spec(config, config.hooks.pre_bump.as_ref(), interp_ctx, vars, dry_run) {
        Ok(cmd) => Ok(cmd),
        Err(HookRunError::Render(e)) => Err(*e),
        Err(HookRunError::Exec { command, failure }) => Err(match failure {
            HookFailure::Spawn(source) => Error::PreBumpHookSpawn { command, source },
            HookFailure::Status(status) => Error::PreBumpHookFailed { command, status },
            HookFailure::TimedOut { timeout, elapsed_ms } => Error::PreBumpHookTimeout {
                command,
                timeout,
                elapsed_ms,
            },
        }),
    }
}

/// Runs `[hooks] post_bump`, then stages modified `KNOWN_LOCKFILES` plus explicit `stage_paths`.
pub(crate) fn run_post_bump_hook(
    config: &Config,
    repo: &Path,
    interp_ctx: &changelog::InterpolationContext,
    vars: &HookVars<'_>,
    dry_run: bool,
    paths_to_stage: &mut Vec<String>,
) -> Result<Option<String>, Error> {
    let rendered = match run_spec(config, config.hooks.post_bump.as_ref(), interp_ctx, vars, dry_run) {
        Ok(cmd) => cmd,
        Err(HookRunError::Render(e)) => return Err(*e),
        Err(HookRunError::Exec { command, failure }) => {
            return Err(match failure {
                HookFailure::Spawn(source) => Error::PostBumpHookSpawn { command, source },
                HookFailure::Status(status) => Error::PostBumpHookFailed { command, status },
                HookFailure::TimedOut { timeout, elapsed_ms } => Error::PostBumpHookTimeout {
                    command,
                    timeout,
                    elapsed_ms,
                },
            });
        }
    };
    if rendered.is_some() && !dry_run {
        let explicit = config.hooks.post_bump_stage_paths();
        stage_modified_lockfiles_and_paths(repo, &explicit, paths_to_stage)?;
    }
    Ok(rendered)
}

/// Stages modified `KNOWN_LOCKFILES` plus any explicitly configured `stage_paths` (never `git add .`).
fn stage_modified_lockfiles_and_paths(
    repo: &Path,
    explicit_paths: &[String],
    paths_to_stage: &mut Vec<String>,
) -> Result<(), Error> {
    for file in git::status_files(repo).map_err(Error::Git)? {
        let rel = Path::new(&file);
        let normalized = file.replace('\\', "/");
        let is_explicit = explicit_paths.iter().any(|allowed| allowed == &normalized);
        if !is_known_lockfile(rel) && !is_explicit {
            continue;
        }
        push_if_missing(repo, file, paths_to_stage);
    }
    for path in explicit_paths {
        // `git::status_files` runs with `-uno`, so untracked files produced by `post_bump`
        // (e.g. codegen output) must be checked on disk directly.
        if repo.join(path).exists() {
            push_if_missing(repo, path.clone(), paths_to_stage);
        }
    }
    Ok(())
}

fn push_if_missing(repo: &Path, path: String, paths_to_stage: &mut Vec<String>) {
    let rel = Path::new(&path);
    let already_staged = paths_to_stage
        .iter()
        .any(|staged| Path::new(staged) == rel || Path::new(staged) == repo.join(rel));
    if !already_staged {
        paths_to_stage.push(path);
    }
}

pub(crate) fn run_plugin_pre_bump(
    manager: &PluginManager,
    repo: &Path,
    current: &Version,
    next: &Version,
    bump_level: BumpLevel,
    tag: &str,
    dry_run: bool,
) -> Result<(), Error> {
    let payload = PreBumpPayload {
        root_dir: repo.to_string_lossy().replace('\\', "/"),
        current_version: current.to_string(),
        next_version: next.to_string(),
        bump_level: bump_level_name(bump_level).to_string(),
        tag_name: tag.to_string(),
        dry_run,
        package: None,
        channel: None,
    };
    for plugin_name in manager.plugins_for_event("on_pre_bump") {
        let res = manager.dispatch_pre_bump(plugin_name, &payload)?;
        if !res.allow {
            return Err(Error::PreBumpRejected {
                plugin: plugin_name.clone(),
                reason: res.reason.unwrap_or_else(|| "pre-bump checks failed".to_string()),
            });
        }
    }
    run_check_pre_bump(manager, repo, next, tag, dry_run)?;
    Ok(())
}

fn run_check_pre_bump(
    manager: &PluginManager,
    repo: &Path,
    next: &Version,
    tag: &str,
    dry_run: bool,
) -> Result<(), Error> {
    let check_plugins = manager.check_plugins(crate::plugin::dto::CheckPhase::PreBump);
    if check_plugins.is_empty() {
        return Ok(());
    }
    let req = crate::plugin::dto::CheckInspectRequest {
        root_dir: repo.to_string_lossy().replace('\\', "/"),
        version: next.to_string(),
        tag_name: tag.to_string(),
        channel: crate::semver_bump::channel_of(next).to_string(),
        phase: crate::plugin::dto::CheckPhase::PreBump,
        dry_run,
        files: Vec::new(),
    };
    for plugin_name in check_plugins {
        let res = manager.dispatch_check_inspect(plugin_name, &req)?;
        let advisory = manager.is_check_advisory(plugin_name);
        let blocks = match res.status {
            crate::plugin::dto::CheckStatus::Error => true,
            crate::plugin::dto::CheckStatus::Drift => !advisory,
            crate::plugin::dto::CheckStatus::Ok | crate::plugin::dto::CheckStatus::Skipped => false,
        };
        if blocks {
            let reason = if res.findings.is_empty() {
                format!("check '{}' reported status '{}'", res.check_id, res.status.as_str())
            } else {
                res.findings
                    .iter()
                    .map(|f| format!("[{}] {}", f.code, f.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            return Err(Error::PreBumpRejected {
                plugin: plugin_name.clone(),
                reason,
            });
        }
    }
    Ok(())
}

pub(crate) fn run_plugin_post_bump(
    manager: &PluginManager,
    repo: &Path,
    current: &Version,
    next: &Version,
    tag: &str,
    modified_files: &[String],
    dry_run: bool,
) -> Result<(), Error> {
    let payload = PostBumpPayload {
        root_dir: repo.to_string_lossy().replace('\\', "/"),
        current_version: current.to_string(),
        next_version: next.to_string(),
        tag_name: tag.to_string(),
        modified_files: modified_files.to_vec(),
        dry_run,
        package: None,
        channel: None,
    };
    for plugin_name in manager.plugins_for_event("on_post_bump") {
        manager.dispatch_post_bump(plugin_name, &payload)?;
    }
    Ok(())
}
