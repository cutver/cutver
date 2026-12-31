//! Best-effort failure lifecycle hooks (`on_rollback`, `on_publish_failed`) that never mask causal errors.

use semver::Version;

use crate::bump::Error;
use crate::bump::exec::command::HookVars;
use crate::changelog;
use crate::config::Config;
use crate::plugin::PluginManager;
use crate::plugin::dto::{PublishFailedPayload, RollbackPayload};

use super::lifecycle::{root_str, run_named};

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_on_rollback_best_effort(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    current: &Version,
    next: &Version,
    tag: &str,
    channel: &str,
    package: Option<&str>,
    causal_error: &Error,
    dry_run: bool,
) {
    if dry_run {
        return;
    }
    let vars = HookVars {
        commit: "",
        channel,
        package,
    };
    if let Err(err) = run_named(
        config,
        "on_rollback",
        config.hooks.on_rollback.as_ref(),
        interp_ctx,
        &vars,
        false,
        "best-effort",
    ) {
        eprintln!("warning: on_rollback hook failed (original error preserved): {err}");
    }
    let payload = RollbackPayload {
        root_dir: root_str(&config.root_dir),
        current_version: current.to_string(),
        next_version: next.to_string(),
        tag_name: tag.to_string(),
        error: causal_error.to_string(),
        dry_run: false,
        package: package.map(str::to_string),
        channel: None,
    };
    for name in manager.plugins_for_event("on_rollback") {
        if let Err(err) = manager.dispatch_rollback(name, &payload) {
            eprintln!("warning: on_rollback plugin '{name}' failed (original error preserved): {err}");
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_on_publish_failed_best_effort(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    version: &Version,
    tag: &str,
    commit: &str,
    channel: &str,
    package: Option<&str>,
    step: &str,
    causal_error: &Error,
    dry_run: bool,
) {
    if dry_run {
        return;
    }
    let resume_command = match package {
        Some(pkg) => format!("cutver release publish --tag {tag} --commit {commit} --package {pkg} --resume"),
        None => format!("cutver release publish --tag {tag} --commit {commit} --resume"),
    };
    let vars = HookVars {
        commit,
        channel,
        package,
    };
    if let Err(err) = run_named(
        config,
        "on_publish_failed",
        config.hooks.on_publish_failed.as_ref(),
        interp_ctx,
        &vars,
        false,
        "best-effort",
    ) {
        eprintln!("warning: on_publish_failed hook failed (original error preserved): {err}");
    }
    let payload = PublishFailedPayload {
        root_dir: root_str(&config.root_dir),
        version: version.to_string(),
        tag_name: tag.to_string(),
        commit_sha: commit.to_string(),
        step: step.to_string(),
        error: causal_error.to_string(),
        resume_command,
        dry_run: false,
        package: package.map(str::to_string),
        channel: Some(channel.to_string()),
    };
    for name in manager.plugins_for_event("on_publish_failed") {
        if let Err(err) = manager.dispatch_publish_failed(name, &payload) {
            eprintln!("warning: on_publish_failed plugin '{name}' failed (original error preserved): {err}");
        }
    }
}
