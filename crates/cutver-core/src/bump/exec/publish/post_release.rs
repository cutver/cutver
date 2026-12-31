//! The `on_post_release` half of the closing phase, out of the facade to stay under the source
//! ceiling.
//!
//! A resume dispatches a plugin only when nothing attests it and every `[publish] commands` entry is
//! attested (#326 S6, D2): an `on_post_release` plugin is arbitrary code that may already have run
//! against this release, and the dispatch is the step CI's asset upload depends on, so the decision is
//! the run's own record rather than the phase alone. A rehearsal decides the same way, because a run
//! that reports the entries it would run attests them before it reaches here.
//!
//! The decision and the list of names a resume left alone live here together: returning them is what
//! keeps the runner from loading a manager to ask again (T4).

use crate::bump::Error;
use crate::git;
use crate::plugin::PluginOperation;
use crate::plugin::dto::PostReleasePayload;

use super::{Phase, PublicationScope, resume};

/// What the phase did: the plugins it dispatched, and the ones it left alone.
///
/// A machine reads the dispatch outcome (#404 S1), and both halves are reported because an empty
/// `dispatched` list means something different from a skipped one — a resume leaves a plugin alone
/// when the channel attests it, a plain run that finds no plugin has nothing to repeat.
#[derive(Debug, Default)]
pub struct Dispatch {
    pub dispatched: Vec<String>,
    pub left_alone: Vec<String>,
}

pub(super) fn dispatch(scope: &PublicationScope<'_>) -> Result<Dispatch, Error> {
    let event = PluginOperation::OnPostRelease.as_str();
    // S6: the plugin waits until nothing attests it and every publish command is attested. A real run
    // reaches here only after it ran or read the attestation of every entry, so the second half of
    // the condition is what a rehearsal stands in for: the entries it reports it would run are the
    // ones the real run attests before it gets here.
    if let Phase::Resuming = scope.phase
        && (resume::post_release_attested(scope.config, scope.commit, scope.package)?
            || !(scope.dry_run || resume::all_commands_attested(scope.config, scope.commit, scope.package)?))
    {
        return Ok(left_alone(scope, event));
    }
    let commit_sha = if scope.dry_run {
        "0000000000000000000000000000000000000000".to_string()
    } else {
        git::rev_parse(scope.repo, "HEAD")?
    };
    let payload = PostReleasePayload {
        root_dir: scope.repo.to_string_lossy().replace('\\', "/"),
        version: scope.version.to_string(),
        tag_name: scope.tag.to_string(),
        commit_sha: commit_sha.clone(),
        dry_run: scope.dry_run,
        notes: scope.notes.map(str::to_string),
        package: None,
        channel: None,
    };
    let mut dispatched = Vec::new();
    for plugin_name in scope.plugin_manager.plugins_for_event(event) {
        scope
            .plugin_manager
            .dispatch_post_release(plugin_name, &payload)
            .map_err(|source| {
                if scope.dry_run {
                    // Nothing landed, so the failure must not claim a commit exists.
                    Error::Plugin(source)
                } else {
                    Error::PostReleasePlugin {
                        plugin: plugin_name.to_string(),
                        tag: scope.tag.to_string(),
                        commit: scope.commit.to_string(),
                        source: Box::new(source),
                    }
                }
            })?;
        dispatched.push(plugin_name.to_string());
    }
    let channel = crate::semver_bump::channel_of(scope.version);
    let shell_ran = crate::bump::exec::hooks::run_post_release_shell(
        scope.config,
        scope.interp_ctx,
        &commit_sha,
        channel,
        scope.package,
        scope.dry_run,
    )?;
    // S3: the record the next resume reads. A rehearsal records nothing — it ran no dispatch — and a
    // workspace that declares no plugin or shell hook has no dispatch to attest.
    if !scope.dry_run && (!dispatched.is_empty() || shell_ran) {
        resume::record_post_release(scope.config, scope.commit, scope.package)?;
    }
    Ok(Dispatch {
        dispatched,
        left_alone: Vec::new(),
    })
}

/// The plugins this phase deliberately left alone, sorted, so the runner prints the names it skipped.
fn left_alone(scope: &PublicationScope<'_>, event: &str) -> Dispatch {
    let mut left_alone: Vec<String> = scope
        .plugin_manager
        .plugins_for_event(event)
        .map(ToString::to_string)
        .collect();
    left_alone.sort();
    Dispatch {
        dispatched: Vec::new(),
        left_alone,
    }
}
