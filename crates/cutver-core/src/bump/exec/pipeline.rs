use std::path::Path;

use semver::Version;

use crate::bump::exec::changelog::apply_changelog;
use crate::bump::exec::guard::bump_level_name;
use crate::bump::exec::hooks::{run_post_bump_hook, run_pre_bump_hook};
use crate::bump::exec::manifest::apply;
use crate::bump::exec::needs;
use crate::bump::exec::notes;
use crate::bump::exec::publish::{self, Phase, PublicationScope};
use crate::bump::exec::transaction::MutationTransaction;
use crate::bump::plan::{self, ComputeRequest, PlanMode};
use crate::bump::types::BumpLevel;
use crate::bump::{Error, Summary};
use crate::changelog;
use crate::config::Config;
use crate::git;
use crate::plugin::PluginManager;
use crate::plugin::dto::{PostBumpPayload, PreBumpPayload};
use crate::preflight;
use crate::semver_bump::Channel;

/// `release_date` is the date the release stamps — `YYYY-MM-DD`, resolved by the caller (#288 S2).
///
/// It is a parameter, not a clock read: the whole path below renders from the value it was given, so
/// a project's bytes are a function of its inputs and a test asserts the date it supplied by
/// equality. The boundary that owns the wall clock is the process entry point, not this engine.
pub fn run(
    config: &Config,
    bump_kind: impl Into<BumpLevel>,
    dry_run: bool,
    skip_preflight: &[String],
    channel: Option<Channel>,
    release_date: &str,
) -> Result<Summary, Error> {
    run_with_first_release(config, bump_kind, dry_run, skip_preflight, false, channel, release_date)
}

pub fn run_with_first_release(
    config: &Config,
    bump_kind: impl Into<BumpLevel>,
    dry_run: bool,
    skip_preflight: &[String],
    first_release: bool,
    channel: Option<Channel>,
    release_date: &str,
) -> Result<Summary, Error> {
    run_staged(
        config,
        bump_kind,
        dry_run,
        skip_preflight,
        first_release,
        false,
        false,
        channel,
        release_date,
    )
}

/// Same as [`run_with_first_release`], but stops after the bump commit and the branch push: the tag,
/// its pushes, `[publish] commands` and the post-release plugins are left to `cutver publish`, so a
/// CI job can smoke the artifacts built from that commit first (#259).
pub fn run_deferred_publish(
    config: &Config,
    bump_kind: impl Into<BumpLevel>,
    dry_run: bool,
    skip_preflight: &[String],
    first_release: bool,
    channel: Option<Channel>,
    release_date: &str,
) -> Result<Summary, Error> {
    run_staged(
        config,
        bump_kind,
        dry_run,
        skip_preflight,
        first_release,
        false,
        true,
        channel,
        release_date,
    )
}

/// Promotes the current prerelease forward to `channel` (defaults to `stable` in the CLI).
///
/// Fails closed if the workspace is already on a stable version or if `channel` would not advance
/// precedence in SemVer 2.0 order.
pub fn run_promote(
    config: &Config,
    channel: Channel,
    dry_run: bool,
    skip_preflight: &[String],
    defer_publish: bool,
    release_date: &str,
) -> Result<Summary, Error> {
    run_staged(
        config,
        BumpLevel::Auto,
        dry_run,
        skip_preflight,
        false,
        true,
        defer_publish,
        Some(channel),
        release_date,
    )
}

/// The public entry points differ only in what they settle before the run starts, so this private
/// seam takes those decisions as arguments instead of duplicating the body.
#[allow(clippy::too_many_arguments)]
fn run_staged(
    config: &Config,
    bump_kind: impl Into<BumpLevel>,
    dry_run: bool,
    skip_preflight: &[String],
    first_release: bool,
    promote_only: bool,
    defer_publish: bool,
    channel: Option<Channel>,
    release_date: &str,
) -> Result<Summary, Error> {
    let repo = &config.root_dir;
    let request = ComputeRequest {
        level: bump_kind.into(),
        skip_preflight,
        first_release,
        channel: channel.as_ref(),
        promote_only,
        defer_publish,
        mode: if dry_run { PlanMode::DryRun } else { PlanMode::Write },
    };
    // Stage 1 of the one computation (`crates/cutver-core/src/bump/plan.rs`): the guards, the versions, the tag, the
    // commit message, the tag collision and the preflight plan — the same values `cutver plan`
    // reports, so a plan and a bump cannot disagree about the release.
    let prepared = plan::ReleasePlan::prepare(config, request, release_date)?;
    // #326 D1, D1a: a request that settles on the version the workspace already carries releases
    // nothing — exit 0, no preflight, no hook, no file, no commit and no tag. Erroring instead would
    // force every caller to branch on the current version, which is the inference the channel exists
    // to remove. The report says so: `tag_skipped` is the summary's own way of claiming no tag.
    if prepared.no_op() {
        let mut summary = prepared.summary();
        summary.dry_run = dry_run;
        summary.tag_skipped = true;
        return Ok(summary);
    }
    let plugin_manager = prepared
        .plugin_manager()
        .expect("a release run loads its plugin manager before the guards run");
    let preflight_plan = prepared.preflight().to_vec();
    // The tag this run is about to cut must already have notes, and they must name the breaking commits
    // of its range (`odd/tasks/release-notes-gates.md` S9). `[release_notes]` is the opt-in (S10); the
    // check spawns nothing and writes nothing, so a rehearsal reports the same refusal (S11). It sits
    // ahead of the preflight suite and the hooks on purpose: the refusal is cheap, and a run that cannot
    // ship its own notes must not wait behind a twenty-minute test suite to say so.
    notes::check_pending(config, &prepared.tag)?;
    if !dry_run {
        preflight::run(repo, &preflight_plan)?;
    }

    run_plugin_pre_bump(
        plugin_manager.as_ref(),
        repo,
        &prepared.current_version,
        &prepared.next_version,
        request.level,
        &prepared.tag,
        dry_run,
    )?;
    let summary_pre_bump = run_pre_bump_hook(config, &prepared.interp_ctx, dry_run)?;

    // Stage 2: the release scope, the manifest changes and the changelog entry. It stays here so the
    // changelog is still read after the steps above, which is what the pre-write order always was.
    let mut plan = prepared.finish(config, request)?;
    let changelog_plan = plan.take_changelog_plan();
    let plugin_manager = plan
        .plugin_manager()
        .expect("a release run loads its plugin manager before the guards run");
    // The entry the host just rendered, not a second derivation: a plugin publishes exactly what
    // the changelog says, heading included. `None` when the project declares no changelog.
    let release_notes = changelog_plan
        .update
        .as_ref()
        .and_then(|update| update.updated.as_deref())
        .and_then(changelog::release_notes);
    let mut transaction = MutationTransaction::new(repo);
    // Every fallible step from here to `transaction.commit()` routes its error through
    // `transaction.abort`, which rolls back now and folds any rollback failure into the returned
    // error. Relying on the drop guard alone would discard those failures, because `Drop` cannot
    // report anything (#261).
    let (touched, mut paths_to_stage) = apply(
        plan.changes(),
        plan.target_versions(),
        &plan.next_version,
        dry_run,
        &mut transaction,
    )
    .map_err(|e| transaction.abort(e))?;
    apply_changelog(changelog_plan.update, dry_run, &mut transaction, &mut paths_to_stage)
        .map_err(|e| transaction.abort(e))?;

    run_plugin_post_bump(
        plugin_manager.as_ref(),
        repo,
        &plan.current_version,
        &plan.next_version,
        &plan.tag,
        &paths_to_stage,
        dry_run,
    )
    .map_err(|e| transaction.abort(e))?;
    let summary_post_bump = run_post_bump_hook(config, repo, &plan.interp_ctx, dry_run, &mut paths_to_stage)
        .map_err(|e| transaction.abort(e))?;

    git::stage(repo, &paths_to_stage, dry_run).map_err(|e| transaction.abort(Error::Stage(e)))?;
    if !dry_run {
        transaction.mark_staged();
    }
    // The point of no return. Once this line succeeds a commit exists, so the files can no longer be
    // rolled back: `transaction.commit()` must stay immediately below, never later. Everything that
    // can be validated without a commit is already done above — the tag name (Phase 1), the tag
    // collisions, the preflight, the changelog render and every hook that mutates files. Everything
    // that follows genuinely needs the commit, so it cannot be moved earlier:
    //
    //   * the annotated tag names the release commit, so it cannot be created before it exists;
    //   * both pushes send that commit and that tag, so they cannot precede either of them;
    //   * the floating major tag is moved onto the release commit, and only after the release push
    //     succeeded (#263);
    //   * the publish commands publish what the pushes sent.
    //
    // Deliberately not reordered: `transaction.commit()` stays here. Moving it after the tag or the
    // pushes would leave the drop guard armed while a commit exists, and a later failure would then
    // rewrite files underneath an existing commit — worse than a clean failure. Every failure below
    // therefore names the commit that already landed and how to unwind it.
    // #326 gap 8: the last look at `[needs.bump]` before the point of no return. `prepare` already
    // asked, and this asks again because everything between them can still make a need unmet — a
    // preflight step, a hook or a plugin mutating the file a `path` need names — and because the
    // commit is the step that cannot be rolled back while the rewrites above can.
    needs::check(config, &[needs::Phase::Bump], needs::Stage::Unwritten, dry_run).map_err(|e| transaction.abort(e))?;
    git::commit_ext(repo, &plan.commit_message, dry_run, paths_to_stage.is_empty())
        .map_err(|e| transaction.abort(Error::Commit(e)))?;
    transaction.commit();
    // The sha every post-commit failure names. Empty on a dry run, where nothing is written and the
    // only post-commit step that can still fail is a plugin dispatch.
    let release_commit = if dry_run {
        String::new()
    } else {
        git::rev_parse(repo, "HEAD")?
    };
    // Publication is ordered by dependency: the branch, then the release tag, then the floating
    // major tag. Each push names exactly one ref, so a rejected ref can never roll back a ref that
    // already landed, and the floating tag moves only after the release push succeeded (#263).
    //
    // Publishing lives in `publish::finalize` so `cutver publish` can run the very same code from a
    // separate process once the built artifacts pass their smoke (#259). The branch push is part of
    // it: the tag must exist before the branch reaches the remote (finding R4-001).
    let mut push_commands = publish::PushLog::default();
    let published = publish::finalize(
        &PublicationScope {
            config,
            plugin_manager: plugin_manager.as_ref(),
            repo,
            interp_ctx: &plan.interp_ctx,
            version: &plan.next_version,
            tag: &plan.tag,
            commit: &release_commit,
            notes: release_notes.as_deref(),
            dry_run,
            defer_publish,
            phase: Phase::Inline,
        },
        &mut push_commands,
    )?;

    Ok(Summary {
        source: plan.source,
        current: plan.current_version,
        next: plan.next_version,
        dry_run,
        preflight: preflight_plan,
        touched,
        changelog: config.changelog.path.clone(),
        commit_message: plan.commit_message,
        commit: release_commit.clone(),
        tag: plan.tag,
        tag_skipped: published.tag_skipped,
        floating_tag: published.floating_tag,
        pre_bump: summary_pre_bump,
        post_bump: summary_post_bump,
        warnings: plan.warnings,
        publish_push: config.publish.push,
        publish_push_command: published.publish_push_command,
        publish_commands: published.publish_commands,
        deferred: published.deferred,
        rationale: plan.rationale,
        root_dir: Some(config.root_dir.clone()),
    })
}

fn run_plugin_pre_bump(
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
    Ok(())
}

fn run_plugin_post_bump(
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
    };
    for plugin_name in manager.plugins_for_event("on_post_bump") {
        manager.dispatch_post_bump(plugin_name, &payload)?;
    }
    Ok(())
}
