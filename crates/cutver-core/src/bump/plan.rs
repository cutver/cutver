//! The release a workspace is about to cut, computed once and reported without writing (#326).
//!
//! `cutver bump` and `cutver plan` read the same struct: the pipeline takes the versions, the tag, the
//! commit message, the preflight steps, the manifest changes and the changelog entry it is about to
//! write from a [`ReleasePlan`], and `cutver plan` takes the document. One computation, two readers —
//! a plan cannot drift from the release it describes because there is nothing else to drift from.
//!
//! The computation runs in two stages, and the pipeline keeps its own steps between them:
//! [`ReleasePlan::prepare`] decides everything a run must settle before it touches the tree, then the
//! pipeline runs `[preflight]`, dispatches `on_pre_bump` and runs the `pre_bump` hook exactly where it
//! always did, and [`ReleasePlan::finish`] assembles the release scope, computes the manifest changes
//! and plans the changelog entry. That split is what preserves `bump`'s ordering: the changelog is
//! still read after those steps, never before them.
//!
//! `cutver plan` is the read-only caller ([`read_only`]): it dispatches no plugin at all, executes no
//! `[hooks]`, no `[preflight]` and no `[publish] commands`, and opens no transaction, so the guards a
//! real run aborts on become `blockers` instead (#326 S1, S4, S5).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use semver::Version;
use serde::Serialize;

use crate::bump::Error;
use crate::bump::exec::{
    ChangelogPlan, build_context, bump_level_name, current_source, find_tag_collision, needs, validate_tag_name,
};
use crate::bump::types::{BumpLevel, Change};
use crate::changelog::{self, InterpolationContext};
use crate::config::Config;
use crate::config::gates;
use crate::config::needs::Need;
use crate::conventional;
use crate::git;
use crate::plugin::PluginManager;
use crate::preflight;
use crate::semver_bump::Channel;

mod document;
mod finish;
mod guards;
mod package;
mod request;
mod resolve;

#[cfg(test)]
mod tests;

pub use self::document::{PackagePlan, PlanChangelog, PlanManifest, PlanPhase};
use self::document::{serialize_preflight, serialize_version};
pub use self::finish::{PlanArtifact, PlanGate};
use self::guards::{
    branch_blocker, check_workspace_graph, collision_blocker, dirty_tree_blocker, one_line, reject_plugin_dependencies,
    undeclared_compatibility,
};
pub(crate) use self::request::{ComputeRequest, PlanMode};
/// Everything one release decides, plus the document `cutver plan` prints.
///
/// The keys and their order are the contract of `cutver plan --json` (#326 S2); the fields below the
/// document marker are the run's own state and are never serialized.
///
/// `pub` so a consumer outside this crate reads a release plan without parsing stdout (#438 S6).
#[derive(Serialize)]
pub struct ReleasePlan {
    /// `true` for every plan: no writes, no plugin dispatch.
    pub read_only: bool,
    /// Resolved bump level (`initial` for `--first-release`).
    pub level: String,
    #[serde(serialize_with = "serialize_version")]
    pub current_version: Version,
    #[serde(serialize_with = "serialize_version")]
    pub next_version: Version,
    pub tag: String,
    pub floating_tag: Option<String>,
    /// Unused by `plan --json`; kept for the tree renderer (#326 T6).
    #[serde(skip)]
    pub floating_tag_skipped: Option<String>,
    /// The commit the release would be cut from, read from `HEAD`.
    pub commit: String,
    pub branch: Option<String>,
    pub commit_message: String,
    /// The rendered entry the release would prepend. Never `null`: a plan that cannot render it
    /// fails closed instead (#326 S3).
    pub notes: String,
    pub changelog: Option<PlanChangelog>,
    pub manifests: Vec<PlanManifest>,
    /// Per-package plans when multi-package; absent for single-manifest repos (#449 S1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packages: Option<Vec<PackagePlan>>,
    #[serde(serialize_with = "serialize_preflight")]
    pub preflight: Vec<preflight::Step>,
    pub phases: Vec<PlanPhase>,
    /// One entry per declared `[[artifact]]`: the declaration plus the count it observes now (#326
    /// S4). Never a blocker — at plan time the assets are not built yet (L7).
    pub artifacts: Vec<PlanArtifact>,
    /// One entry per gate the release requires, with the conclusion an attestation covers for the
    /// commit this plan reports (#326 S11).
    pub gates: Vec<PlanGate>,
    /// Declared `[needs.<phase>]` statuses; absent when undeclared (#326 gap 8).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<Vec<Need>>,
    /// One-line guard failures a real run aborts on; blocked plans still exit `0` (#326 S4, L6).
    pub blockers: Vec<String>,
    /// Whether this release has work to cut (#535).
    pub releasable: bool,
    /// Configured `[git] tag_prefix` used to build `tag` (#535).
    pub tag_prefix: String,
    /// Declared release-notes path for `tag`, or `None` when `[release_notes]` is undeclared (#535).
    pub notes_path: Option<String>,
    // ---- below here: the run's own state, never part of the document ----
    #[serde(skip)]
    pub(crate) source: String,
    #[serde(skip)]
    pub(crate) root_dir: PathBuf,
    #[serde(skip)]
    pub(crate) rationale: Option<conventional::BumpRationale>,
    #[serde(skip)]
    pub(crate) interp_ctx: InterpolationContext,
    #[serde(skip)]
    auto_commits: Option<Vec<conventional::ConventionalCommit>>,
    #[serde(skip)]
    changes: Vec<Change>,
    #[serde(skip)]
    target_versions: BTreeMap<String, Version>,
    #[serde(skip)]
    changelog_plan: Option<ChangelogPlan>,
    #[serde(skip)]
    pub(crate) publish_push: bool,
    #[serde(skip)]
    pub(crate) publish_commands: Vec<String>,
    #[serde(skip)]
    first_release: bool,
    /// The date this release stamps, `YYYY-MM-DD`, supplied by the caller (#288 S2).
    ///
    /// Carried on the plan so stage 2 renders the changelog with the value stage 1 settled on, instead
    /// of a second reading of the wall clock that could disagree with it across midnight.
    #[serde(skip)]
    pub(crate) release_date: String,
    #[serde(skip)]
    pub warnings: Vec<String>,
    #[serde(skip)]
    pub(crate) package_name: Option<String>,
    #[serde(skip)]
    pub(crate) package_changelog_path: Option<String>,
    #[serde(skip)]
    pub(crate) prev_tag: Option<String>,
    /// Plugin manager loaded after guards succeed; `None` in read-only `cutver plan` (#326 L5).
    #[serde(skip)]
    plugin_manager: Option<Arc<PluginManager>>,
}

/// The plan `cutver plan` reports: computed read-only, plugin-free, with the guards as data.
pub fn read_only(
    config: &Config,
    level: BumpLevel,
    skip_preflight: &[String],
    first_release: bool,
    channel: Option<Channel>,
    release_date: &str,
) -> Result<ReleasePlan, Error> {
    read_only_for_package(
        config,
        level,
        skip_preflight,
        first_release,
        channel,
        None,
        release_date,
    )
}

/// Computes a read-only release plan, optionally scoped to one independent package (`--package`).
pub fn read_only_for_package(
    config: &Config,
    level: BumpLevel,
    skip_preflight: &[String],
    first_release: bool,
    channel: Option<Channel>,
    package: Option<&str>,
    release_date: &str,
) -> Result<ReleasePlan, Error> {
    reject_plugin_dependencies(config)?;
    let request = ComputeRequest {
        level,
        skip_preflight,
        first_release,
        channel: channel.as_ref(),
        promote_only: false,
        defer_publish: false,
        package,
        mode: PlanMode::Preview,
    };
    let plan = ReleasePlan::prepare(config, request, release_date)?;
    if plan.no_op() && plan.packages.is_none() {
        return Ok(plan);
    }
    plan.finish(config, request)
}

impl ReleasePlan {
    /// Stage 1: everything a run must settle before it touches the tree, or anything else.
    ///
    /// The guards (clean tree, required branch, tag-name validity, existing release tag) abort a real
    /// run exactly as they always did; in [`PlanMode::Preview`] they are collected into `blockers`
    /// instead, because a dirty tree on the wrong branch is the state a CI job plans in (#326 S4, S5).
    pub(crate) fn prepare(config: &Config, request: ComputeRequest<'_>, release_date: &str) -> Result<Self, Error> {
        let repo = &config.root_dir;
        let read_only = request.mode.read_only();
        let mut blockers = Vec::new();

        // The attestation directory is an input, not a change in the tree (#326 S10, S2).
        // `gates::declared_input` is the one authority for which directory that is, and the closing
        // phase declares it through the same function: a release writes
        // `.cutver/attestations/publish-1.json`, and the next release in the same checkout must not
        // read it as an uncommitted change.
        let declared = gates::declared_input(config);
        match git::status::require_clean_tree_except(repo, config.git.require_clean_tree, declared.as_slice()) {
            Ok(()) => {}
            Err(err) if read_only => blockers.push(dirty_tree_blocker(&err)),
            Err(err) => return Err(err.into()),
        }
        match git::require_branch(repo, config.git.require_branch.as_deref()) {
            Ok(()) => {}
            Err(err) if read_only => blockers.push(branch_blocker(&err, config.git.require_branch.as_deref())),
            Err(err) => return Err(err.into()),
        }

        // A real run loads its plugins only here — after the guards, and never for a plan, whose only
        // promise is that nothing changes.
        let plugin_manager = if read_only {
            None
        } else {
            Some(Arc::new(PluginManager::from_config(&config.plugins, &config.root_dir)?))
        };
        let (source_entry, _editor, current) = current_source(config, plugin_manager.as_ref())?;
        let mut warnings = Vec::new();
        check_workspace_graph(config, plugin_manager.as_ref(), read_only, &mut blockers, &mut warnings)?;
        let target = package::resolve_prepared_target(
            config,
            repo,
            &source_entry.path,
            current,
            request,
            read_only,
            plugin_manager.as_ref(),
        )?;
        let no_op = target.next == target.current && !request.first_release;
        let level = match (&target.rationale, request.level) {
            (_, BumpLevel::Auto) if request.first_release => "initial".to_string(),
            (Some(deduced), BumpLevel::Auto) => bump_level_name(deduced.level.into()).to_string(),
            (_, level) => bump_level_name(level).to_string(),
        };
        if !no_op && request.mode != PlanMode::DryRun {
            let phases = needs::phases(config, request.defer_publish);
            match needs::unmet(config, &phases, needs::Stage::Unwritten) {
                None => {}
                Some(refusal) if read_only => blockers.push(refusal.blocker()),
                Some(refusal) => return Err(refusal.into_error()),
            }
        }
        match undeclared_compatibility(repo, &level, target.prev_tag.as_deref(), target.auto_commits.as_deref()) {
            Ok(()) => {}
            Err(_) if no_op => {}
            Err(err) if read_only => blockers.push(one_line(&err.to_string())),
            Err(err) => return Err(err),
        }
        match validate_tag_name(&target.tag_prefix, &target.tag) {
            Ok(()) => {}
            Err(err) if read_only => blockers.push(one_line(&err.to_string())),
            Err(err) => return Err(err),
        }
        let interp_ctx = build_context(
            repo,
            &target.current,
            &target.next,
            &target.tag,
            target.prev_tag.as_deref(),
            request.level,
            request.first_release,
            release_date,
        );
        let commit_message = target
            .package_name
            .as_deref()
            .and_then(|_| crate::bump::exec::package::package_commit_message(&config.git.commit_message, &target.tag))
            .map(Ok)
            .unwrap_or_else(|| {
                changelog::interpolate_string(&config.git.commit_message, &interp_ctx).map_err(Error::Changelog)
            })?;
        let collision = if no_op {
            None
        } else {
            find_tag_collision(repo, &target.tag, config.publish.push)?
        };
        match collision {
            None => {}
            Some(collision) if read_only => blockers.push(collision_blocker(&collision)),
            Some(collision) => return Err(collision.into_error(&target.tag)),
        }
        let preflight = preflight::plan(&config.preflight, request.skip_preflight);
        let (commit, branch) = if read_only {
            (git::rev_parse(repo, "HEAD")?, interp_ctx.branch.clone())
        } else {
            (String::new(), None)
        };
        let needs = (!config.needs.is_empty()).then(|| config.needs.resolve(repo));
        let notes_path = config
            .release_notes
            .declared
            .then(|| config.release_notes.path_for(&target.tag));

        Ok(Self {
            read_only: true,
            level,
            current_version: target.current,
            next_version: target.next,
            tag: target.tag,
            floating_tag: target.floating.tag,
            floating_tag_skipped: target.floating.skipped,
            commit,
            branch,
            commit_message,
            notes: String::new(),
            changelog: None,
            manifests: Vec::new(),
            packages: target.packages,
            preflight,
            phases: Vec::new(),
            artifacts: Vec::new(),
            gates: Vec::new(),
            needs,
            blockers,
            releasable: target.releasable,
            tag_prefix: target.tag_prefix,
            notes_path,
            source: target.source_path,
            root_dir: repo.clone(),
            rationale: target.rationale,
            interp_ctx,
            auto_commits: target.auto_commits,
            changes: Vec::new(),
            target_versions: BTreeMap::new(),
            changelog_plan: None,
            publish_push: config.publish.push,
            publish_commands: Vec::new(),
            first_release: request.first_release,
            release_date: release_date.to_string(),
            warnings,
            package_name: target.package_name,
            package_changelog_path: target.package_changelog_path,
            prev_tag: target.prev_tag,
            plugin_manager,
        })
    }

    /// The available manifest changes, in declaration order.
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    pub(crate) fn target_versions(&self) -> &BTreeMap<String, Version> {
        &self.target_versions
    }

    /// The planned changelog update, for the run that writes it.
    pub(crate) fn take_changelog_plan(&mut self) -> ChangelogPlan {
        self.changelog_plan.take().unwrap_or_else(ChangelogPlan::none)
    }

    /// The preflight steps this plan settled, in declaration order.
    pub(crate) fn preflight(&self) -> &[preflight::Step] {
        &self.preflight
    }

    /// The plugin manager a real run dispatches through. `None` is a plan, which dispatches none.
    pub(crate) fn plugin_manager(&self) -> Option<Arc<PluginManager>> {
        self.plugin_manager.clone()
    }

    /// True when this plan previews all packages of an independent workspace without `--package`.
    pub fn is_workspace_preview(&self) -> bool {
        self.package_name.is_none() && self.packages.is_some()
    }
}
