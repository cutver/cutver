use crate::bump::exec::changelog::apply_changelog;
use crate::bump::exec::command::HookVars;
use crate::bump::exec::hooks::{
    run_on_rollback_best_effort, run_plugin_post_bump, run_plugin_pre_bump, run_post_bump_hook, run_post_commit,
    run_post_promote, run_pre_bump_hook, run_pre_promote,
};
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

#[allow(clippy::too_many_arguments)]
pub fn run_for_package(
    config: &Config,
    bump_kind: impl Into<BumpLevel>,
    dry_run: bool,
    skip_preflight: &[String],
    first_release: bool,
    defer_publish: bool,
    channel: Option<Channel>,
    package: Option<&str>,
    release_date: &str,
) -> Result<Summary, Error> {
    run_staged(
        config,
        bump_kind,
        dry_run,
        skip_preflight,
        first_release,
        false,
        defer_publish,
        channel,
        package,
        release_date,
    )
}

pub fn run_promote_for_package(
    config: &Config,
    channel: Channel,
    dry_run: bool,
    skip_preflight: &[String],
    defer_publish: bool,
    package: Option<&str>,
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
        package,
        release_date,
    )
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
        None,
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
        None,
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
        None,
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
    package: Option<&str>,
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
        package,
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

    let target_channel = crate::semver_bump::channel_of(&prepared.next_version).to_string();
    let pre_vars = HookVars {
        commit: "",
        channel: &target_channel,
        package: request.package,
    };
    if promote_only {
        run_pre_promote(
            config,
            plugin_manager.as_ref(),
            &prepared.interp_ctx,
            &prepared.current_version,
            &prepared.next_version,
            &prepared.tag,
            &target_channel,
            request.package,
            dry_run,
        )?;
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
    let summary_pre_bump = run_pre_bump_hook(config, &prepared.interp_ctx, &pre_vars, dry_run)?;

    // Stage 2: the release scope, the manifest changes and the changelog entry. It stays here so the
    // changelog is still read after the steps above, which is what the pre-write order always was.
    let mut plan = prepared.finish(config, request)?;
    let changelog_plan = plan.take_changelog_plan();
    let plugin_manager = plan
        .plugin_manager()
        .expect("a release run loads its plugin manager before the guards run");
    // Prefer the declared `[release_notes]` file so `bump`, `publish`, and plugins read one source
    // of truth (ADR-0014); otherwise carry the entry the host just rendered from `CHANGELOG.md`.
    let tag_prefix = git::TagPrefix::new(&plan.tag_prefix);
    let release_notes = match notes::read_declared_notes(config, &plan.tag)? {
        Some(declared) => Some(declared),
        None => changelog_plan
            .update
            .as_ref()
            .and_then(|update| update.updated.as_deref())
            .and_then(|rendered| changelog::extract_latest_with_prefix(rendered, true, &tag_prefix)),
    };
    let mut transaction = MutationTransaction::new(repo);
    // Every fallible step from here to `transaction.commit()` routes its error through
    // `transaction.abort`, which rolls back now and folds any rollback failure into the returned
    // error. Relying on the drop guard alone would discard those failures, because `Drop` cannot
    // report anything (#261).
    let abort_with = |tx: &mut MutationTransaction, err: Error| -> Error {
        let rolled = tx.abort(err);
        run_on_rollback_best_effort(
            config,
            plugin_manager.as_ref(),
            &plan.interp_ctx,
            &plan.current_version,
            &plan.next_version,
            &plan.tag,
            &target_channel,
            plan.package_name.as_deref(),
            &rolled,
            dry_run,
        );
        rolled
    };
    let (touched, mut paths_to_stage) = apply(
        plan.changes(),
        plan.target_versions(),
        &plan.next_version,
        dry_run,
        &mut transaction,
    )
    .map_err(|e| abort_with(&mut transaction, e))?;
    apply_changelog(changelog_plan.update, dry_run, &mut transaction, &mut paths_to_stage)
        .map_err(|e| abort_with(&mut transaction, e))?;

    run_plugin_post_bump(
        plugin_manager.as_ref(),
        repo,
        &plan.current_version,
        &plan.next_version,
        &plan.tag,
        &paths_to_stage,
        dry_run,
    )
    .map_err(|e| abort_with(&mut transaction, e))?;
    let summary_post_bump = run_post_bump_hook(config, repo, &plan.interp_ctx, &pre_vars, dry_run, &mut paths_to_stage)
        .map_err(|e| abort_with(&mut transaction, e))?;

    git::stage(repo, &paths_to_stage, dry_run).map_err(|e| abort_with(&mut transaction, Error::Stage(e)))?;
    if !dry_run {
        transaction.mark_staged();
    }
    // Point of no return: commit lands before tag/push so rollback never rewrites committed files (#263).
    needs::check(config, &[needs::Phase::Bump], needs::Stage::Unwritten, dry_run)
        .map_err(|e| abort_with(&mut transaction, e))?;
    git::commit_ext(repo, &plan.commit_message, dry_run, paths_to_stage.is_empty())
        .map_err(|e| abort_with(&mut transaction, Error::Commit(e)))?;
    transaction.commit();
    let release_commit = if dry_run {
        String::new()
    } else {
        git::rev_parse(repo, "HEAD")?
    };
    run_post_commit(
        config,
        plugin_manager.as_ref(),
        &plan.interp_ctx,
        &plan.next_version,
        &plan.tag,
        &release_commit,
        &target_channel,
        plan.package_name.as_deref(),
        dry_run,
    )?;
    // Publish in dependency order via `publish::finalize` (shared with `cutver release publish`, #259).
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
            package: plan.package_name.as_deref(),
            dry_run,
            defer_publish,
            phase: Phase::Inline,
        },
        &mut push_commands,
    )?;
    if promote_only {
        run_post_promote(
            config,
            plugin_manager.as_ref(),
            &plan.interp_ctx,
            &plan.current_version,
            &plan.next_version,
            &plan.tag,
            &release_commit,
            &target_channel,
            plan.package_name.as_deref(),
            dry_run,
        )?;
    }

    Ok(Summary {
        source: plan.source,
        current: plan.current_version,
        next: plan.next_version,
        dry_run,
        preflight: preflight_plan,
        touched,
        changelog: plan
            .package_changelog_path
            .or_else(|| config.changelog.path.as_ref().map(|p| p.as_str().to_string())),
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
        notes: release_notes,
    })
}
