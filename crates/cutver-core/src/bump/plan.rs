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
mod request;
mod resolve;

#[cfg(test)]
mod tests;

pub use self::document::{PackagePlan, PlanChangelog, PlanManifest, PlanPhase};
use self::document::{serialize_preflight, serialize_version};
pub use self::finish::{PlanArtifact, PlanGate};
use self::guards::{branch_blocker, collision_blocker, dirty_tree_blocker, one_line, undeclared_compatibility};
pub(crate) use self::request::{ComputeRequest, PlanMode};
use self::resolve::{floating_tag, is_releasable, resolve_next_version};
/// Everything one release decides, plus the document `cutver plan` prints.
///
/// The keys and their order are the contract of `cutver plan --json` (#326 S2); the fields below the
/// document marker are the run's own state and are never serialized.
///
/// `pub` so a consumer outside this crate reads a release plan without parsing stdout (#438 S6).
#[derive(Serialize)]
pub struct ReleasePlan {
    /// `true` for every plan: computing one dispatches nothing and writes nothing.
    pub read_only: bool,
    /// The level the release cuts, resolved: `auto` reports the level the commits deduced, and a
    /// `--first-release` plan reports `initial`.
    pub level: String,
    #[serde(serialize_with = "serialize_version")]
    pub current_version: Version,
    #[serde(serialize_with = "serialize_version")]
    pub next_version: Version,
    pub tag: String,
    pub floating_tag: Option<String>,
    /// Why this release deliberately moves no floating major tag, for the tree to print instead of a
    /// line that disappears (#326 T6). Never serialized: `plan --json` keeps the key list it had.
    #[serde(skip)]
    /// The floating major tag this release deliberately leaves where the last stable release put
    /// it, when the release is a prerelease (#326 T6). `None` means nothing was skipped.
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
    /// One entry per package a multi-package release covers. `None` — the key absent from the
    /// document — for a repository with a single manifest, which is every plan the tool writes today,
    /// so the bytes of an existing plan and `schemaVersion` both stay as they are (#449 S1).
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
    /// One entry per declared `[needs.<phase>]` need, with the status this host gives it (#326 gap 8),
    /// so a CI job preflights a phase without running it. `None` — the key absent from the document —
    /// when nothing is declared, so an undeclared project's object keeps its bytes and its key list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<Vec<Need>>,
    /// One self-contained reason per guard a real run would abort on. A blocked plan still exits `0`
    /// (#326 S4, L6).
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
    /// Warnings the plan collected while planning. The caller decides how to surface them; the
    /// engine no longer prints.
    pub warnings: Vec<String>,
    /// The manager a real run dispatches through, loaded by [`ReleasePlan::prepare`] *after* the
    /// guards succeed, so a broken plugin configuration still reports the guard that failed first
    /// exactly like it always did. `None` is `cutver plan`: no plugin is loaded and none is
    /// dispatched (#326 L5).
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
    reject_plugin_dependencies(config)?;
    let request = ComputeRequest {
        level,
        skip_preflight,
        first_release,
        channel: channel.as_ref(),
        promote_only: false,
        // A plan describes the whole release, so it reports the needs of every phase it covers.
        defer_publish: false,
        mode: PlanMode::Preview,
    };
    let plan = ReleasePlan::prepare(config, request, release_date)?;
    // A no-op settles before stage 2: it has no release scope, no manifest change and no entry, and
    // computing them would render a changelog entry the run never writes (#326 D1, D1a).
    if plan.no_op() {
        return Ok(plan);
    }
    plan.finish(config, request)
}

/// Refuses the configurations a plugin-free plan cannot compute (#326 S1).
///
/// The alternative is dispatching third-party code inside the one command that promises to change
/// nothing, so the plan fails closed and names the surfaces it cannot read instead.
fn reject_plugin_dependencies(config: &Config) -> Result<(), Error> {
    let manifest_plugin = config
        .manifest
        .iter()
        .any(|manifest| matches!(manifest.kind, crate::config::ManifestKind::Plugin { .. }));
    let what = if config.version.strategy == "plugin" {
        "the next version comes from a plugin (`[version] strategy = \"plugin\"`)"
    } else if config.changelog.format == "plugin" {
        "the changelog entry comes from a plugin (`[changelog] format = \"plugin\"`)"
    } else if manifest_plugin {
        "a manifest is read and written by a plugin (`kind = \"plugin\"`)"
    } else {
        return Ok(());
    };
    Err(Error::PlanNeedsPlugin {
        what: what.to_string(),
        fix: "run `cutver release bump --dry-run` to rehearse a plugin-driven release, or move the surface \
              this configuration names onto a built-in kind so `cutver release plan` can compute it without \
              dispatching a plugin."
            .to_string(),
    })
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
        let (next, prev_tag, auto_commits, rationale) =
            resolve_next_version(config, repo, &current, request, plugin_manager.as_ref())?;
        // #326 D1a: the request can settle on the version the workspace already carries. Stage 2
        // computes a release scope, manifest changes and a changelog entry, and a no-op has none of
        // them — so it settles here, with every one of those empty, instead of being computed and
        // discarded. This is also the only way the plan reports `notes` without a real release.
        let no_op = next == current && !request.first_release;
        // The level the release cuts, resolved before the guard that reads it. `initial` is reported
        // for `auto` on a first release and for nothing else: an explicitly named level is reported
        // as named, and the guard exempts a first release on its missing previous tag instead.
        let level = match (&rationale, request.level) {
            (_, BumpLevel::Auto) if request.first_release => "initial".to_string(),
            (Some(deduced), BumpLevel::Auto) => bump_level_name(deduced.level.into()).to_string(),
            (_, level) => bump_level_name(level).to_string(),
        };
        let tag = git::tag_name(&config.git.tag_prefix, &next.to_string());
        // #326 gap 8: the needs of the phases this invocation will run, answered before the first
        // irreversible step of any of them — which for a `cutver bump` is the commit below — and at the
        // site every one of those phases is answered from. A no-op releases nothing and a dry run
        // performs none of those steps, so neither owes a declaration anything (S7, S8).
        if !no_op && request.mode != PlanMode::DryRun {
            let phases = needs::phases(config, request.defer_publish);
            match needs::unmet(config, &phases, needs::Stage::Unwritten) {
                None => {}
                Some(refusal) if read_only => blockers.push(refusal.blocker()),
                Some(refusal) => return Err(refusal.into_error()),
            }
        }
        // #307: a non-patch release declares what it does about compatibility before anything is
        // written — a breaking change, or the reviewed-none footer.
        match undeclared_compatibility(repo, &level, prev_tag.as_deref(), auto_commits.as_deref()) {
            Ok(()) => {}
            // A no-op releases nothing, so there is no compatibility decision it could owe.
            Err(_) if no_op => {}
            Err(err) if read_only => blockers.push(one_line(&err.to_string())),
            Err(err) => return Err(err),
        }
        // Phase 1: the tag name is validated before anything is written. `git::tag_name` only
        // concatenates, so an invalid `tag_prefix` used to surface when `git tag` ran — after the
        // release commit existed (#265, finding F-09). The check reuses the `TagName` invariants rather
        // than a second rule (finding F-15: `TagPrefix::format_tag` still returns an unvalidated name),
        // and it runs on a dry run too, so a rehearsal cannot approve a prefix a real run would refuse.
        match validate_tag_name(&config.git.tag_prefix, &tag) {
            Ok(()) => {}
            Err(err) if read_only => blockers.push(one_line(&err.to_string())),
            Err(err) => return Err(err),
        }
        let interp_ctx = build_context(
            repo,
            &current,
            &next,
            &tag,
            prev_tag.as_deref(),
            request.level,
            request.first_release,
            release_date,
        );
        let commit_message =
            changelog::interpolate_string(&config.git.commit_message, &interp_ctx).map_err(Error::Changelog)?;
        // A no-op creates no tag, so there is nothing to collide with and no remote to ask: the
        // release tag of the version the workspace is on is exactly the state it reports.
        let collision = if no_op {
            None
        } else {
            find_tag_collision(repo, &tag, config.publish.push)?
        };
        match collision {
            None => {}
            Some(collision) if read_only => blockers.push(collision_blocker(&collision)),
            Some(collision) => return Err(collision.into_error(&tag)),
        }

        let preflight = preflight::plan(&config.preflight, request.skip_preflight);
        // Read only when the document will report them: a `bump` never prints either, and a failing
        // `git rev-parse HEAD` must not start a release run that used to succeed.
        let (commit, branch) = if read_only {
            (git::rev_parse(repo, "HEAD")?, interp_ctx.branch.clone())
        } else {
            (String::new(), None)
        };
        let floating = floating_tag(config, &next, no_op);
        // The declared needs travel with the plan whatever else it settles: a no-op plan reports them
        // too, and a document that declares none reports no key at all (#326 gap 8, S5).
        let needs = (!config.needs.is_empty()).then(|| config.needs.resolve(repo));
        let releasable = is_releasable(config, repo, &current, &next, request)?;
        let tag_prefix = config.git.tag_prefix.clone();
        let notes = &config.release_notes;
        let notes_path = notes.declared.then(|| notes.path_for(&tag));

        Ok(Self {
            read_only: true,
            level,
            current_version: current,
            next_version: next,
            tag,
            floating_tag: floating.tag,
            floating_tag_skipped: floating.skipped,
            commit,
            branch,
            commit_message,
            notes: String::new(),
            changelog: None,
            manifests: Vec::new(),
            // Reserved and inert: nothing computes per-package plans yet (#449 S1).
            packages: None,
            preflight,
            phases: Vec::new(),
            artifacts: Vec::new(),
            gates: Vec::new(),
            needs,
            blockers,
            releasable,
            tag_prefix,
            notes_path,
            source: source_entry.path.clone(),
            root_dir: repo.clone(),
            rationale,
            interp_ctx,
            auto_commits,
            changes: Vec::new(),
            changelog_plan: None,
            publish_push: config.publish.push,
            publish_commands: Vec::new(),
            first_release: request.first_release,
            release_date: release_date.to_string(),
            warnings: Vec::new(),
            plugin_manager,
        })
    }

    /// The available manifest changes, in declaration order.
    pub fn changes(&self) -> &[Change] {
        &self.changes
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
}
