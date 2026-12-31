//! The irreversible half of a release, in its own module so it can run after verification (#259).
//!
//! `run_with_first_release` does everything that must precede the release commit and then delegates
//! here: the annotated tag, its push, the floating major tag, `[publish].commands` and the
//! `on_post_release` plugins. `cutver publish` runs this same code from a separate process, after
//! the built artifacts were smoked, which is why the sequence lives here instead of inline in the
//! pipeline: one authority, two entry points.
//!
//! A facade, per Contract Pillar V.4: the checks that run before the first write live in
//! [`validate`], and the evidence `cutver publish --resume` accepts lives in [`resume`] (#326 S4).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use semver::Version;

use crate::bump::Error;
pub use crate::bump::exec::command::publish::{PublishCommand, PushLog, joined};
use crate::bump::exec::guard;
use crate::bump::exec::needs::{self, Stage};
use crate::changelog;
use crate::config::Config;
use crate::config::gates::{self, GateName};
use crate::git;
use crate::git::ops::{tag_force_push_args, tag_push_args};
use crate::plugin::PluginManager;

mod commands;
mod context;
mod hooks;
mod post_release;
mod publishers;
mod resume;
mod validate;

pub use publishers::PublishPluginReceipt;

/// Everything the publication half reads. One struct instead of ten positional arguments.
pub(crate) struct PublicationScope<'a> {
    pub config: &'a Config,
    pub plugin_manager: &'a PluginManager,
    pub repo: &'a Path,
    pub interp_ctx: &'a changelog::InterpolationContext,
    pub version: &'a Version,
    pub tag: &'a str,
    pub commit: &'a str,
    pub notes: Option<&'a str>,
    pub package: Option<&'a str>,
    pub dry_run: bool,
    /// Stop after the branch push and leave the rest to `cutver publish` (#259).
    pub defer_publish: bool,
    /// Which entry point is publishing, so a failure describes the state that phase really leaves.
    pub phase: Phase,
}

/// The entry points. `Inline` is `cutver bump`, which owns the branch push and creates the tag
/// before it pushes anything; `Closing` is `cutver publish`, which starts after an earlier run
/// already pushed the branch, so it pushes no branch and cannot claim nothing was pushed.
/// `Resuming` is the closing phase entered through `--resume`: it repeats the closing steps, runs
/// only the `[publish] commands` entries nothing attests, and dispatches `on_post_release` when
/// `post-release` is unattested and every command is attested (#326 D2, S4, S6).
#[derive(Clone, Copy)]
pub(crate) enum Phase {
    Inline,
    Closing,
    Resuming,
}

/// What the publication half did, for the run summary. The fields mirror `PublishSummary`, which
/// carries the docs a reader needs: this one only has to survive from `finalize` to it.
pub(crate) struct Published {
    pub tag_skipped: bool,
    pub floating_tag: Option<String>,
    pub publish_push_command: Option<String>,
    pub publish_commands: Vec<String>,
    pub deferred: bool,
    pub post_release: post_release::Dispatch,
    pub publish_command_results: Vec<PublishCommand>,
    pub resume_from: Option<usize>,
    pub commands_ran: usize,
    pub publish_receipts: Vec<PublishPluginReceipt>,
}

impl Published {
    fn deferred(planned: &[String]) -> Self {
        Self {
            tag_skipped: false,
            floating_tag: None,
            publish_push_command: joined(planned),
            publish_commands: Vec::new(),
            deferred: true,
            post_release: post_release::Dispatch::default(),
            publish_command_results: Vec::new(),
            resume_from: None,
            commands_ran: 0,
            publish_receipts: Vec::new(),
        }
    }
}

/// The closing phase of a release `bump --defer-publish` prepared (#259).
pub struct PublishRequest {
    pub tag: String,
    /// The release commit the caller verified; when given it must be HEAD.
    pub commit: Option<String>,
    /// Release notes for the `on_post_release` payload. The value `-` means standard input.
    pub notes_file: Option<PathBuf>,
    /// Gates this release must have an attestation for, in the order the caller asked (#326 S9).
    pub require_gate: Vec<GateName>,
    pub dry_run: bool,
    /// Continue a release an earlier run left unfinished, driven by repository evidence (#326 S4).
    pub resume: bool,
    /// The date this invocation interpolates as `{date}` in `[publish].commands` (#288 S2): supplied by
    /// the boundary so the closing phase still names the day it runs on, with no clock read here.
    pub release_date: String,
    /// Optional workspace package name for `[workspace] release_units = "independent"` (ADR-0017 Phase 3).
    pub package: Option<String>,
}

/// `--notes-file -` names standard input, not a file called `-`: the notes never have to exist in the
/// worktree, which is what makes a transient render impossible to mistake for a change (#306).
pub const NOTES_STDIN: &str = "-";

/// Whether this invocation carries its notes over a stream instead of naming a file.
fn notes_are_streamed(request: &PublishRequest) -> bool {
    request.notes_file.as_deref() == Some(Path::new(NOTES_STDIN))
}

/// What the closing phase did, for `cutver publish` to print.
#[derive(Debug, serde::Serialize)]
pub struct PublishSummary {
    pub tag: String,
    pub commit: String,
    /// The refspecs `git` really received, in push order (#404 S1).
    pub push_refs: Vec<String>,
    pub floating_tag: Option<String>,
    pub publish_push_command: Option<String>,
    pub publish_commands: Vec<String>,
    /// Each `[publish] commands` entry with its 1-based position and the code its child exited with.
    /// An entry a resume left alone because the gate channel attests it carries no code: none ran.
    pub publish_command_results: Vec<PublishCommand>,
    /// The 1-based `[publish] commands` entry a resume started from because nothing attested it — the
    /// entry the `Resume` line names. `None` means either that this was not a resume or that it found
    /// nothing left to run; it is not a count and nothing may read it as one (#326 S4).
    pub resume_from: Option<usize>,
    /// How many `[publish] commands` entries this invocation really executed: `0` on a `--dry-run`,
    /// and on a resume only the entries it ran, never the attested prefix it left alone.
    pub commands_ran: usize,
    /// The `on_post_release` plugins this run left alone (#326 D2).
    pub post_release_left_alone: Vec<String>,
    /// The plugins the phase dispatched, which is the other half of the same outcome (#404 S1).
    pub post_release_dispatched: Vec<String>,
    /// Whether the release tag already pointed at HEAD, so this run created none.
    pub tag_skipped: bool,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub publish_receipts: Vec<PublishPluginReceipt>,
}

impl PublishSummary {
    /// The `Stable-only` line this run prints when the floating major tag it left alone was a
    /// deliberate skip (#326 T6): the rule and its wording stay beside the function that decides.
    pub fn floating_tag_skipped(&self, config: &Config) -> Option<String> {
        let version: Version = self.tag.strip_prefix(config.git.tag_prefix.as_str())?.parse().ok()?;
        context::floating_tag(config, &version).skipped
    }
}

/// Publishes a prepared release: tag, tag push, floating major tag, `[publish].commands` and the
/// post-release plugins, after validating every input the caller supplied and before anything is
/// written or pushed.
pub fn run_publish(config: &Config, request: &PublishRequest) -> Result<PublishSummary, Error> {
    // D5, and before anything is read: a resume continues a named release, and `--commit` is what
    // names it. Nothing persists a run record, so without the commit the invocation could only be a
    // plain publish wearing a flag that promises the opposite.
    if request.resume && request.commit.is_none() {
        return Err(resume::require_commit());
    }
    // Runs before any other validation: the declared version is read from the working tree below, so
    // the tree must be the one the tag names — an uncommitted manifest would validate one version
    // and publish another (#259 findings R1-002 and R3-001). The notes file is the one input this
    // invocation declares, so the guard is told about it instead of refusing the command's own
    // argument (#302); a streamed invocation declares nothing and every untracked entry still aborts
    // (#306) unless the attestation directory is the other input, below.
    let mut declared_inputs: Vec<PathBuf> = if notes_are_streamed(request) {
        Vec::new()
    } else {
        request.notes_file.iter().cloned().collect()
    };
    // An attestation is evidence the command reads, not a change in the tree the tag would carry
    // (#326 S10), and `gates::declared_input` is the one authority both guards read.
    declared_inputs.extend(gates::declared_input(config));
    git::status::require_clean_tree_except(&config.root_dir, config.git.require_clean_tree, &declared_inputs)?;
    let plugin_manager = Arc::new(PluginManager::from_config(&config.plugins, &config.root_dir)?);
    let (version, head) = validate::validate(config, request, &plugin_manager)?;
    validate::verify_artifacts(config)?;
    guard::verify_gates(config, &request.require_gate, &head)?;
    // The closing phase's own declaration, before anything irreversible. `finalize` keeps its
    // per-boundary backstops for the deferred and resumed paths that do not pass through here, but a
    // plain publish must not reach `create_tag` while a need the phase declares goes unmet.
    let mut closing = vec![needs::Phase::Publish];
    if config.publish.push {
        closing.push(needs::Phase::Push);
    }
    // The commit exists from an earlier `bump`; the tag does not, and the refusal says exactly that.
    needs::check(config, &closing, Stage::Committed, request.dry_run)?;
    publish_prepared(config, request, &version, &head, &plugin_manager)
}

/// Phase 2: build the release context the publish commands interpolate against, then publish.
fn publish_prepared(
    config: &Config,
    request: &PublishRequest,
    version: &Version,
    head: &str,
    plugin_manager: &PluginManager,
) -> Result<PublishSummary, Error> {
    let (interp_ctx, notes) = context::publish_context(config, request, version)?;
    let mut pushes = PushLog::default();
    let scope = PublicationScope {
        config,
        plugin_manager,
        repo: &config.root_dir,
        interp_ctx: &interp_ctx,
        version,
        tag: &request.tag,
        commit: head,
        notes: notes.as_deref(),
        package: request.package.as_deref(),
        dry_run: request.dry_run,
        defer_publish: false,
        phase: if request.resume {
            Phase::Resuming
        } else {
            Phase::Closing
        },
    };
    let published = finalize(&scope, &mut pushes)?;
    Ok(PublishSummary {
        tag: request.tag.clone(),
        commit: head.to_string(),
        push_refs: pushes.performed_refs,
        floating_tag: published.floating_tag,
        publish_push_command: joined(&pushes.performed),
        publish_commands: published.publish_commands,
        publish_command_results: published.publish_command_results,
        resume_from: published.resume_from,
        commands_ran: published.commands_ran,
        post_release_left_alone: published.post_release.left_alone,
        post_release_dispatched: published.post_release.dispatched,
        tag_skipped: published.tag_skipped,
        dry_run: request.dry_run,
        publish_receipts: published.publish_receipts,
    })
}

/// Publishes the release: tag, branch push, tag push, floating major tag, `[publish].commands`,
/// post-release plugins — in that order, recording every push it made in `pushes`.
pub(crate) fn finalize(scope: &PublicationScope<'_>, pushes: &mut PushLog) -> Result<Published, Error> {
    // A deferred run stops after the branch push: the tag, its pushes, the publish commands and
    // the post-release plugins belong to `cutver publish`, which runs once the built artifacts
    // pass their smoke (#259). The commit must be reachable by the jobs that build and smoke it.
    if scope.defer_publish {
        push_branch(scope, pushes)?;
        return Ok(Published::deferred(&pushes.planned));
    }
    // The baseline order: the tag exists locally before the branch reaches the remote, so a failed
    // tag never leaves a release commit published without one (#259 finding R4-001). Only the
    // inline phase pushes the branch; the closing phase starts after an earlier run pushed it.
    // #326 gap 8: the publish need is answered before the tag, which is this phase's first
    // irreversible step. A dry run tags nothing, so it refuses nothing (S7).
    needs::check(scope.config, &[needs::Phase::Publish], Stage::Committed, scope.dry_run)?;
    let ch = crate::semver_bump::channel_of(scope.version);
    hooks::pre_publish(scope, ch)?;
    let tag_skipped = create_tag(scope)?;
    let on_fail = |step: &str, err: Error| hooks::failed(scope, ch, step, err);
    hooks::post_tag(scope, ch).map_err(|e| on_fail("post_tag", e))?;
    if let Phase::Inline = scope.phase {
        push_branch(scope, pushes).map_err(|e| on_fail("push_branch", e))?;
    }
    push_release_tag(scope, pushes).map_err(|e| on_fail("push_release_tag", e))?;
    let floating_tag = handle_floating_tag(scope, pushes).map_err(|e| on_fail("floating_tag", e))?;
    hooks::post_push(scope, &pushes.performed_refs, ch).map_err(|e| on_fail("post_push", e))?;
    let commands = commands::run(scope).map_err(|e| on_fail("publish_commands", e))?;
    let publish_receipts = publishers::run(scope).map_err(|e| on_fail("publish_plugins", e))?;
    let post_release = post_release::dispatch(scope).map_err(|e| on_fail("post_release", e))?;
    Ok(Published {
        tag_skipped,
        floating_tag,
        publish_push_command: joined(&pushes.planned),
        publish_commands: commands.results.iter().map(|c| c.command.clone()).collect(),
        publish_command_results: commands.results,
        resume_from: commands.resume_from,
        commands_ran: commands.executed,
        publish_receipts,
        post_release,
        deferred: false,
    })
}

fn create_tag(scope: &PublicationScope<'_>) -> Result<bool, Error> {
    let report = git::tag(scope.repo, scope.tag, &scope.version.to_string(), scope.dry_run)
        .map_err(|source| tag_error(scope, source))?;
    Ok(report.is_some() && !scope.dry_run)
}

/// The tag failure each phase can report honestly: the inline phase is still before every push, and
/// both closing phases are not.
fn tag_error(scope: &PublicationScope<'_>, source: crate::git::Error) -> Error {
    let (tag, commit, source) = (scope.tag.to_string(), scope.commit.to_string(), Box::new(source));
    match scope.phase {
        Phase::Inline => Error::Tag { tag, commit, source },
        Phase::Closing | Phase::Resuming => Error::TagInClosingPhase { tag, commit, source },
    }
}

/// Pushes the branch carrying the release commit, one named ref, and only when `[publish] push`
/// asks for it. A failure names the release tag, as it always has: the branch is what makes that
/// tag reachable.
fn push_branch(scope: &PublicationScope<'_>, pushes: &mut PushLog) -> Result<(), Error> {
    if !scope.config.publish.push {
        return Ok(());
    }
    // #326 gap 8: before the ref leaves the machine, and only when a push is configured at all. A
    // deferred run stops before `create_tag`, so the tag does not exist at that site yet.
    let stage = Stage::at_push(scope.defer_publish);
    needs::check(scope.config, &[needs::Phase::Push], stage, scope.dry_run)?;
    let pushed =
        git::push(scope.repo, scope.config.git.require_branch.as_deref(), scope.dry_run).map_err(|source| {
            Error::Push {
                commit: scope.commit.to_string(),
                tag: scope.tag.to_string(),
                source: Box::new(source),
            }
        })?;
    if let Some(cmd) = pushed {
        pushes.planned.push(cmd);
    }
    Ok(())
}

/// Pushes the release tag, one named ref, and only when `[publish] push` asks for it.
fn push_release_tag(scope: &PublicationScope<'_>, pushes: &mut PushLog) -> Result<(), Error> {
    if !scope.config.publish.push {
        return Ok(());
    }
    // #326 gap 8: the second ref the push need guards, refused before it is sent — the commit and the
    // tag both exist at this boundary, and the refusal says so.
    needs::check(scope.config, &[needs::Phase::Push], Stage::Tagged, scope.dry_run)?;
    let pushed = git::push_tag(scope.repo, scope.tag, scope.dry_run).map_err(|source| Error::Push {
        commit: scope.commit.to_string(),
        tag: scope.tag.to_string(),
        source: Box::new(source),
    })?;
    if let Some(cmd) = pushed {
        pushes.planned.push(cmd);
    }
    pushes.record(&tag_push_args(scope.tag));
    Ok(())
}

/// Moves the floating major tag and force-pushes it, in that order, and only once the release push has
/// succeeded. Moving it before the push is what orphaned `v0` in issue #263; the force refspec lives on
/// this path alone (Pillar II.2).
fn handle_floating_tag(scope: &PublicationScope<'_>, pushes: &mut PushLog) -> Result<Option<String>, Error> {
    if scope.package.is_some() {
        return Ok(None);
    }
    let Some(f_tag) = context::floating_tag(scope.config, scope.version).tag else {
        return Ok(None);
    };
    git::update_floating_tag(scope.repo, &f_tag, "HEAD", scope.dry_run).map_err(|source| Error::FloatingTag {
        tag: f_tag.clone(),
        commit: scope.commit.to_string(),
        source: Box::new(source),
    })?;
    if !scope.config.publish.push {
        return Ok(Some(f_tag));
    }
    if let Some(cmd) = git::push_tag_force(scope.repo, &f_tag, scope.dry_run).map_err(|source| Error::Push {
        commit: scope.commit.to_string(),
        tag: f_tag.clone(),
        source: Box::new(source),
    })? {
        pushes.planned.push(cmd);
    }
    pushes.record(&tag_force_push_args(&f_tag));
    Ok(Some(f_tag))
}
