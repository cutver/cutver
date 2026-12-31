//! Extended lifecycle hook runners across two-phase releases, promotion, notes-sync, and failure paths (ADR-0019).

use std::path::Path;

use semver::Version;

use crate::bump::Error;
use crate::bump::exec::command::HookVars;
use crate::changelog;
use crate::config::{Config, HookSpec};
use crate::plugin::PluginManager;
use crate::plugin::dto::{
    PostCommitPayload, PostNotesSyncPayload, PostPromotePayload, PostPushPayload, PostTagPayload, PrePromotePayload,
    PrePublishPayload,
};

use super::{HookFailure, HookRunError, run_spec};

fn format_hook_err(hook: &str, detail: &str, err: HookRunError) -> Error {
    match err {
        HookRunError::Render(e) => *e,
        HookRunError::Exec { command, failure } => {
            let reason = match failure {
                HookFailure::Spawn(source) => format!("failed to spawn: {source}"),
                HookFailure::Status(status) => format!("exited with {status}"),
                HookFailure::TimedOut { timeout, elapsed_ms } => {
                    format!("timed out after {elapsed_ms}ms (limit {timeout}s)")
                }
            };
            Error::Hook(format!("{hook} hook '{command}' {reason}\n  {detail}"))
        }
    }
}

pub(super) fn run_named(
    config: &Config,
    hook_name: &str,
    spec: Option<&HookSpec>,
    interp_ctx: &changelog::InterpolationContext,
    vars: &HookVars<'_>,
    dry_run: bool,
    detail: &str,
) -> Result<(), Error> {
    run_spec(config, spec, interp_ctx, vars, dry_run)
        .map(|_| ())
        .map_err(|err| format_hook_err(hook_name, detail, err))
}

pub(super) fn root_str(repo: &Path) -> String {
    repo.to_string_lossy().replace('\\', "/")
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_post_commit(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    version: &Version,
    tag: &str,
    commit: &str,
    channel: &str,
    package: Option<&str>,
    dry_run: bool,
) -> Result<(), Error> {
    let vars = HookVars {
        commit,
        channel,
        package,
    };
    let detail = format!("Where: post_commit after commit {commit} (no rollback performed)");
    run_named(
        config,
        "post_commit",
        config.hooks.post_commit.as_ref(),
        interp_ctx,
        &vars,
        dry_run,
        &detail,
    )?;
    let payload = PostCommitPayload {
        root_dir: root_str(&config.root_dir),
        version: version.to_string(),
        tag_name: tag.to_string(),
        commit_sha: commit.to_string(),
        dry_run,
        package: package.map(str::to_string),
        channel: Some(channel.to_string()),
    };
    for name in manager.plugins_for_event("on_post_commit") {
        manager.dispatch_post_commit(name, &payload)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_pre_publish(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    version: &Version,
    tag: &str,
    commit: &str,
    channel: &str,
    package: Option<&str>,
    dry_run: bool,
) -> Result<(), Error> {
    let payload = PrePublishPayload {
        root_dir: root_str(&config.root_dir),
        version: version.to_string(),
        tag_name: tag.to_string(),
        commit_sha: commit.to_string(),
        dry_run,
        package: package.map(str::to_string),
        channel: Some(channel.to_string()),
    };
    for name in manager.plugins_for_event("on_pre_publish") {
        let res = manager.dispatch_pre_publish(name, &payload)?;
        if !res.allow {
            return Err(Error::Hook(format!(
                "on_pre_publish plugin '{name}' rejected publish: {}",
                res.reason.unwrap_or_else(|| "pre-publish checks failed".to_string())
            )));
        }
    }
    let vars = HookVars {
        commit,
        channel,
        package,
    };
    run_named(
        config,
        "pre_publish",
        config.hooks.pre_publish.as_ref(),
        interp_ctx,
        &vars,
        dry_run,
        "Where: pre_publish before creating or pushing tags",
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_post_tag(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    version: &Version,
    tag: &str,
    commit: &str,
    channel: &str,
    package: Option<&str>,
    dry_run: bool,
) -> Result<(), Error> {
    let vars = HookVars {
        commit,
        channel,
        package,
    };
    let detail = format!(
        "Where: post_tag after creating tag '{tag}' at {commit}\n  Fix: resolve and run `cutver release publish --tag {tag} --commit {commit} --resume`"
    );
    run_named(
        config,
        "post_tag",
        config.hooks.post_tag.as_ref(),
        interp_ctx,
        &vars,
        dry_run,
        &detail,
    )?;
    let payload = PostTagPayload {
        root_dir: root_str(&config.root_dir),
        version: version.to_string(),
        tag_name: tag.to_string(),
        commit_sha: commit.to_string(),
        dry_run,
        package: package.map(str::to_string),
        channel: Some(channel.to_string()),
    };
    for name in manager.plugins_for_event("on_post_tag") {
        manager.dispatch_post_tag(name, &payload)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_post_push(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    version: &Version,
    tag: &str,
    commit: &str,
    pushed_refs: &[String],
    channel: &str,
    package: Option<&str>,
    dry_run: bool,
) -> Result<(), Error> {
    let vars = HookVars {
        commit,
        channel,
        package,
    };
    let detail = format!(
        "Where: post_push after pushing refs for '{tag}' at {commit}\n  Fix: resolve and run `cutver release publish --tag {tag} --commit {commit} --resume`"
    );
    run_named(
        config,
        "post_push",
        config.hooks.post_push.as_ref(),
        interp_ctx,
        &vars,
        dry_run,
        &detail,
    )?;
    let payload = PostPushPayload {
        root_dir: root_str(&config.root_dir),
        version: version.to_string(),
        tag_name: tag.to_string(),
        commit_sha: commit.to_string(),
        pushed_refs: pushed_refs.to_vec(),
        dry_run,
        package: package.map(str::to_string),
        channel: Some(channel.to_string()),
    };
    for name in manager.plugins_for_event("on_post_push") {
        manager.dispatch_post_push(name, &payload)?;
    }
    Ok(())
}

pub(crate) fn run_post_release_shell(
    config: &Config,
    interp_ctx: &changelog::InterpolationContext,
    commit: &str,
    channel: &str,
    package: Option<&str>,
    dry_run: bool,
) -> Result<bool, Error> {
    let vars = HookVars {
        commit,
        channel,
        package,
    };
    run_spec(config, config.hooks.post_release.as_ref(), interp_ctx, &vars, dry_run)
        .map(|ran| ran.is_some())
        .map_err(|err| format_hook_err("post_release", "Where: post_release after publish completed", err))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_pre_promote(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    current: &Version,
    next: &Version,
    tag: &str,
    channel: &str,
    package: Option<&str>,
    dry_run: bool,
) -> Result<(), Error> {
    let payload = PrePromotePayload {
        root_dir: root_str(&config.root_dir),
        current_version: current.to_string(),
        next_version: next.to_string(),
        tag_name: tag.to_string(),
        channel: channel.to_string(),
        dry_run,
        package: package.map(str::to_string),
    };
    for name in manager.plugins_for_event("on_pre_promote") {
        let res = manager.dispatch_pre_promote(name, &payload)?;
        if !res.allow {
            return Err(Error::Hook(format!(
                "on_pre_promote plugin '{name}' rejected promotion: {}",
                res.reason.unwrap_or_else(|| "pre-promote checks failed".to_string())
            )));
        }
    }
    let vars = HookVars {
        commit: "",
        channel,
        package,
    };
    run_named(
        config,
        "pre_promote",
        config.hooks.pre_promote.as_ref(),
        interp_ctx,
        &vars,
        dry_run,
        "Where: pre_promote before writing promotion changes",
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_post_promote(
    config: &Config,
    manager: &PluginManager,
    interp_ctx: &changelog::InterpolationContext,
    current: &Version,
    next: &Version,
    tag: &str,
    commit: &str,
    channel: &str,
    package: Option<&str>,
    dry_run: bool,
) -> Result<(), Error> {
    let vars = HookVars {
        commit,
        channel,
        package,
    };
    run_named(
        config,
        "post_promote",
        config.hooks.post_promote.as_ref(),
        interp_ctx,
        &vars,
        dry_run,
        "Where: post_promote after promotion finished",
    )?;
    let payload = PostPromotePayload {
        root_dir: root_str(&config.root_dir),
        current_version: current.to_string(),
        next_version: next.to_string(),
        tag_name: tag.to_string(),
        commit_sha: commit.to_string(),
        channel: channel.to_string(),
        dry_run,
        package: package.map(str::to_string),
    };
    for name in manager.plugins_for_event("on_post_promote") {
        manager.dispatch_post_promote(name, &payload)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_post_notes_sync(
    config: &Config,
    manager: &PluginManager,
    version: &str,
    tag: &str,
    commit: &str,
    source: &str,
    plugin: &str,
    changed: bool,
    dry_run: bool,
) -> Result<(), Error> {
    let parsed_ver = semver::Version::parse(version).unwrap_or_else(|_| semver::Version::new(0, 0, 0));
    let interp_ctx = crate::bump::exec::guard::build_context(
        &config.root_dir,
        &parsed_ver,
        &parsed_ver,
        tag,
        None,
        crate::bump::types::BumpLevel::Auto,
        false,
        "",
    );
    let channel = crate::semver_bump::channel_of(&parsed_ver);
    let vars = HookVars {
        commit,
        channel,
        package: None,
    };
    run_named(
        config,
        "post_notes_sync",
        config.hooks.post_notes_sync.as_ref(),
        &interp_ctx,
        &vars,
        dry_run,
        "Where: post_notes_sync after forge.v1 sync_notes (tags and attestations unchanged)",
    )?;
    let payload = PostNotesSyncPayload {
        root_dir: root_str(&config.root_dir),
        version: version.to_string(),
        tag_name: tag.to_string(),
        commit_sha: commit.to_string(),
        source: source.to_string(),
        plugin: plugin.to_string(),
        changed,
        dry_run,
        package: None,
        channel: None,
    };
    for name in manager.plugins_for_event("on_post_notes_sync") {
        manager.dispatch_post_notes_sync(name, &payload)?;
    }
    Ok(())
}
