//! `[needs.<phase>]` enforced: an unmet declaration refuses before its phase's first irreversible
//! step (#326 gap 8, S6-S8).
//!
//! The table itself lives in [`crate::config::needs`], and its reporting in `doctor` and
//! `plan --json`. What lives here is the decision the declaration exists for: which phases an
//! invocation will really run, and the one [`PolicyVerdict`] an unmet need answers with.
//!
//! **One decision, three boundaries.** [`ReleasePlan::prepare`](crate::bump::plan::ReleasePlan)
//! is the primary — it knows the phases a `cutver bump` will run, so an unmet `[needs.push]` refuses
//! before the tag exists instead of after it — and the closing phase (`cutver publish`, resumed or
//! not) reaches neither `prepare` nor a plan, so [`finalize`](super::publish::finalize) asks the same
//! question at each of its own boundaries. Both build the verdict the same way and pass it through
//! [`policy::checked`], so the prose a run prints cannot drift from the decision it declares.
//!
//! **What a refusal must not do.** It refuses a phase's first irreversible step, not a rehearsal:
//! nothing here fires on a `--dry-run`, which tags, commits and pushes nothing, and nothing fires for
//! a no-op release, which has no step to guard. A document that declares nothing, or whose
//! declarations this host meets, changes no command's output, refusal or exit code (S8).

use crate::bump::Error;
use crate::bump::types::UnmetNeed;
use crate::config::Config;
use crate::config::needs::{Need, NeedKind, NeedStatus};
use crate::policy::{self, Policy, PolicyVerdict};

/// A phase a need can be declared for, named where the enforcement happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Bump,
    Push,
    Publish,
}

impl Phase {
    /// Every phase, in the order [`crate::config::needs::PHASES`] reports them.
    const ALL: [Self; 3] = [Self::Bump, Self::Push, Self::Publish];

    /// The spelling `[needs.<phase>]` uses.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Bump => "bump",
            Self::Push => "push",
            Self::Publish => "publish",
        }
    }

    /// The phase a reported need was declared for.
    fn of(declared: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|phase| phase.as_str() == declared)
    }

    /// The `Where:` clause: what had not happened yet when this phase refused.
    ///
    /// One clause per phase rather than per call site, because both sites of a phase refuse the same
    /// thing at the same place: `bump` before the release commit and therefore before the tag, the
    /// pushes and the publish commands, whichever line noticed it.
    const fn site(self) -> &'static str {
        match self {
            Self::Bump => {
                "the `bump` boundary, before the release commit, and therefore before the tag, the pushes and the \
                 publish commands"
            }
            Self::Push => "the `push` boundary, before the branch and the release tag reach the remote",
            Self::Publish => "the `publish` boundary, before the tag, its pushes and the publish commands",
        }
    }

    /// What this refusal leaves undone, stated in the phase's own words.
    ///
    /// The `push` clause is the one that cannot say nothing was written: in a single-phase release the
    /// commit and the tag already exist locally when the branch push is refused, and undoing them is
    /// not the operator's remedy.
    const fn undone(self) -> &'static str {
        match self {
            Self::Bump => {
                "Nothing was committed, tagged, pushed or published, and a file this run had already rewritten was \
                 rolled back."
            }
            Self::Push => {
                "Nothing was pushed or published, and the release commit and tag that already exist locally are not \
                 undone."
            }
            Self::Publish => "Nothing was tagged, pushed, published or executed.",
        }
    }
}

/// One unmet declared need, as the guard that refused on it.
pub(crate) struct Refusal {
    phase: Phase,
    need: Need,
}

impl Refusal {
    /// The verdict: the reason, the site and the remedy, as data (#326 S6).
    pub(crate) fn verdict(&self) -> PolicyVerdict {
        PolicyVerdict::refused(Policy::Needs, reason(&self.need))
            .with_site(self.phase.site())
            .with_fix(fix(&self.need, self.phase))
    }

    /// The one-line form a plan reports as a blocker: the condition, then what resolves it (S4).
    pub(crate) fn blocker(&self) -> String {
        self.verdict().blocker()
    }

    /// The structured error, held to the verdict it renders by [`policy::checked`].
    pub(crate) fn into_error(self) -> Error {
        let verdict = self.verdict();
        let need = &self.need;
        policy::checked(
            &verdict,
            Error::NeedUnmet(Box::new(UnmetNeed {
                phase: need.phase.to_string(),
                kind: need.kind.as_str().to_string(),
                name: need.name.clone(),
                detail: detail(need.kind).to_string(),
                site: self.phase.site().to_string(),
                fix: fix(need, self.phase),
            })),
        )
    }
}

/// The first unmet need among `phases`, in the order `doctor` reports them.
///
/// One at a time, and the same one every surface names: a refusal that listed every unmet need would
/// either print a wall of text or need a shape no other guard has.
pub(crate) fn unmet(config: &Config, phases: &[Phase]) -> Option<Refusal> {
    config.needs.resolve(&config.root_dir).into_iter().find_map(|need| {
        if need.status != NeedStatus::Unmet {
            return None;
        }
        Phase::of(need.phase)
            .filter(|phase| phases.contains(phase))
            .map(|phase| Refusal { phase, need })
    })
}

/// Refuses the first unmet need among `phases`, unless this is a rehearsal.
///
/// A dry run performs none of the steps a need guards — it commits, tags and pushes nothing — so it
/// keeps the behaviour it had (S7, S8); a caller that wants the declaration preflighted reads
/// `plan --json`, whose `needs` array is exactly that answer (S5).
pub(crate) fn check(config: &Config, phases: &[Phase], dry_run: bool) -> Result<(), Error> {
    if dry_run {
        return Ok(());
    }
    match unmet(config, phases) {
        None => Ok(()),
        Some(refusal) => Err(refusal.into_error()),
    }
}

/// The phases one invocation will really run, in the order it reaches them (S7).
///
/// `bump` always: a release that is not a no-op writes a commit. `push` only when `[publish] push` is
/// on, because a declaration nothing pushes owes nothing. `publish` unless this is a deferred
/// rehearsal, which stops before the tag and leaves the closing phase to `cutver publish` — the phase
/// set the invocation really runs, never the whole roadmap it could run.
pub(crate) fn phases(config: &Config, defer_publish: bool) -> Vec<Phase> {
    let mut phases = vec![Phase::Bump];
    if config.publish.push {
        phases.push(Phase::Push);
    }
    if !defer_publish {
        phases.push(Phase::Publish);
    }
    phases
}

/// The first line of the refusal: the phase, the kind, the spelling and the file that declared it.
fn reason(need: &Need) -> String {
    format!(
        "`[needs.{}]` in cutver.toml declares {} '{}', which this host does not meet: {}",
        need.phase,
        need.kind.as_str(),
        need.name,
        detail(need.kind)
    )
}

/// Why the need is unmet, in the kind's own terms.
const fn detail(kind: NeedKind) -> &'static str {
    match kind {
        NeedKind::Env => "the variable is absent or empty",
        NeedKind::Path => "the file is missing or cannot be read",
    }
}

/// The remedy: the route that satisfies the declaration, and the route that removes it.
///
/// Both are named because both are legitimate — a phase that does not need the variable should not
/// carry the declaration — and neither sends the reader to a weaker check.
fn fix(need: &Need, phase: Phase) -> String {
    let remedy = match need.kind {
        NeedKind::Env => format!(
            "put '{}' in the environment of the process that runs the phase, non-empty (`export {}=<value>` locally, \
             or the CI secret the job maps onto it), or, if the phase does not need it, delete the entry from \
             `[needs.{}]` in cutver.toml",
            need.name, need.name, need.phase
        ),
        NeedKind::Path => format!(
            "make '{}' an existing readable file — a leading `~` expands to the home directory, and a relative path \
             resolves against the directory of cutver.toml — or, if the phase does not need it, delete the entry \
             from `[needs.{}]` in cutver.toml",
            need.name, need.phase
        ),
    };
    format!("{remedy}. {}", phase.undone())
}
