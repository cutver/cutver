//! The one shape every release guard answers with (#449 S3).
//!
//! A [`PolicyVerdict`] is what a guard decided, as data: which [`Policy`] was asked, whether it was
//! [`Outcome::Satisfied`] or refused, and — when it refused — the reason, the site the check ran at
//! and the fix that resolves it. The five scattered questions a release run asks (`require_clean_tree`,
//! `--require-gate` with `[gates] require`, the three `--resume` preconditions, and
//! `[needs.<phase>]`) each build one of these and then derive the text they already printed from it,
//! so the decision has a single author instead of one per call site.
//!
//! **This is a library surface, not a machine surface.** Nothing serializes a verdict onto a command's
//! output: `cutver plan --json`, `cutver publish --json` and every other document keep exactly the
//! bytes they had before this module existed, and `schemaVersion` does not move. The `Serialize` and
//! `Deserialize` impls exist so a later consumer — an MCP server, a report writer, a sibling binary —
//! can carry the same decision without re-deriving it from prose.
//!
//! The variants are the decisions the code actually has, not one per flag: `--require-gate` and
//! `[gates] require` are **one** decision with two sources ([`Policy::RequiredGates`]),
//! `--resume` asks three ([`Policy::ResumeNeedsCommit`], [`Policy::ResumeTag`],
//! [`Policy::ResumeCommand`]), and the three phases of `[needs.<phase>]` are **one** decision with
//! three boundaries ([`Policy::Needs`]).

use serde::{Deserialize, Serialize};

/// A guard's answer: the policy that was asked and how it came out, with the clauses a refusal prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyVerdict {
    pub policy: Policy,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

/// The question a guard answers. One variant per decision, not per flag: two sources of the same
/// required gate are [`Policy::RequiredGates`], and a resume keeps its three questions apart because
/// the run can satisfy one and refuse another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Policy {
    /// The working tree is the commit the release would carry (`[git] require_clean_tree`).
    CleanTree,
    /// Every gate this release requires attests the commit being published.
    RequiredGates,
    /// Every need `[needs.<phase>]` declared for a phase this invocation will run is met (#326 gap 8).
    Needs,
    /// `cutver publish --resume` was given the `--commit` it cannot re-identify a release without.
    ResumeNeedsCommit,
    /// The release tag a resume continues either does not exist or names the release commit.
    ResumeTag,
    /// Every `[publish] commands` entry is attested as done for the release commit.
    ResumeCommand,
    /// Release channel is restricted to an explicit allowlist of branch names (ADR-0023).
    BranchRestriction,
    /// Active release freeze window blocks non-emergency releases (ADR-0023).
    FreezeWindow,
    /// Minimum required attested gates before release proceeds (ADR-0023).
    MinimumGates,
    /// Release commits must carry a valid signature (ADR-0023).
    SignedCommits,
    /// Release tags must carry a valid signature (ADR-0023).
    SignedTags,
}

/// Whether the policy held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Satisfied,
    Refused,
}

impl PolicyVerdict {
    /// The policy held: a satisfied verdict carries no reason, site or fix.
    pub fn satisfied(policy: Policy) -> Self {
        Self {
            policy,
            outcome: Outcome::Satisfied,
            reason: None,
            site: None,
            fix: None,
        }
    }

    /// The policy refused, for `reason`: the first line of the message the run prints.
    pub fn refused(policy: Policy, reason: impl Into<String>) -> Self {
        Self {
            policy,
            outcome: Outcome::Refused,
            reason: Some(reason.into()),
            site: None,
            fix: None,
        }
    }

    /// The `Where:` clause: where the check ran, so a reader knows what had not happened yet.
    pub fn with_site(self, site: impl Into<String>) -> Self {
        Self {
            site: Some(site.into()),
            ..self
        }
    }

    /// The `Fix:` clause: what resolves the refusal.
    pub fn with_fix(self, fix: impl Into<String>) -> Self {
        Self {
            fix: Some(fix.into()),
            ..self
        }
    }

    /// The multi-line message an aborted run prints: the reason, then each clause it carries.
    ///
    /// The clauses are added only when present, so a verdict with a reason alone renders exactly that
    /// reason — the shape `git::Error::Guard` already passes through unchanged.
    pub fn abort_message(&self) -> String {
        let Some(reason) = &self.reason else {
            return String::new();
        };
        let mut text = reason.clone();
        if let Some(site) = &self.site {
            text.push_str("\n  Where: ");
            text.push_str(site);
        }
        if let Some(fix) = &self.fix {
            text.push_str("\n  Fix: ");
            text.push_str(fix);
        }
        text
    }

    /// The one-line form a plan reports as a blocker: the condition, then what resolves it (#326 S4).
    ///
    /// One line, always: a plan renders its blockers into a JSON array and a table, so a `\n` here
    /// would split one refusal into two claims.
    pub fn blocker(&self) -> String {
        let mut text = one_line(self.reason.as_deref().unwrap_or_default());
        if let Some(fix) = &self.fix {
            text.push_str("; ");
            text.push_str(&one_line(fix));
        }
        text
    }
}

/// A multi-line text reduced to one line, the collapse a blocker applies (#326 S4).
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ties the output a guard already produces to the verdict that authored it.
///
/// A structured error renders from its own `#[error(..)]` template, so a guard builds both: the
/// verdict, which is the decision, and the error, which keeps the variant and the fields every caller
/// matches on. This holds the two renderings together — a debug build stops on the first byte of
/// drift — so the prose cannot diverge from the verdict without a test going red.
///
/// `pub` because it is how a guard outside this crate wires its own refusal to a verdict, and the
/// tripwire has to travel with the type it protects.
pub fn checked<E: std::fmt::Display>(verdict: &PolicyVerdict, output: E) -> E {
    debug_assert_eq!(
        output.to_string(),
        verdict.abort_message(),
        "a guard's output and its verdict must render the same message"
    );
    output
}
