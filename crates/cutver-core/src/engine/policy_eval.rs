//! Declarative `[policy]` evaluation returning structured [`PolicyVerdict`] reports (ADR-0023).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::policy::{Policy, PolicyVerdict};

/// UTC window during which releases are frozen (RFC 3339 timestamps).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeWindow {
    pub name: String,
    pub start_utc: String,
    pub end_utc: String,
}

impl FreezeWindow {
    /// Returns true when `now_rfc3339_utc` falls inside `[start_utc, end_utc]`.
    pub fn contains(&self, now_rfc3339_utc: &str) -> bool {
        now_rfc3339_utc >= self.start_utc.as_str() && now_rfc3339_utc <= self.end_utc.as_str()
    }
}

/// Declarative release policy rules evaluated before mutating operations.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PolicyRules {
    pub allowed_branches: BTreeMap<String, Vec<String>>,
    pub freeze_windows: Vec<FreezeWindow>,
    pub min_gates: usize,
    pub require_signed_commits: bool,
    pub require_signed_tags: bool,
}

/// Snapshot of runtime facts fed to [`PolicyEngine::evaluate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyContext {
    pub channel: String,
    pub branch: String,
    pub now_rfc3339_utc: String,
    pub attested_gates: usize,
    pub commit_signed: bool,
    pub tag_signed: bool,
}

/// Aggregate result of evaluating all configured policy rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnginePolicyReport {
    pub ok: bool,
    pub verdicts: Vec<PolicyVerdict>,
}

/// Evaluates [`PolicyRules`] without performing any I/O.
#[derive(Debug, Clone, Default)]
pub struct PolicyEngine {
    rules: PolicyRules,
}

impl PolicyEngine {
    /// Creates a policy engine enforcing `rules`.
    pub fn new(rules: PolicyRules) -> Self {
        Self { rules }
    }

    /// Returns the configured rules.
    pub fn rules(&self) -> &PolicyRules {
        &self.rules
    }

    /// Evaluates every rule against `ctx` and returns an aggregate report.
    pub fn evaluate(&self, ctx: &PolicyContext) -> EnginePolicyReport {
        let verdicts = vec![
            check_branch_restriction(&self.rules, ctx),
            check_freeze_window(&self.rules, ctx),
            check_minimum_gates(&self.rules, ctx),
            check_signed_commits(&self.rules, ctx),
            check_signed_tags(&self.rules, ctx),
        ];
        let ok = verdicts.iter().all(|v| v.outcome == crate::policy::Outcome::Satisfied);
        EnginePolicyReport { ok, verdicts }
    }
}

fn check_branch_restriction(rules: &PolicyRules, ctx: &PolicyContext) -> PolicyVerdict {
    let Some(allowed) = rules.allowed_branches.get(&ctx.channel) else {
        return PolicyVerdict::satisfied(Policy::BranchRestriction);
    };
    if allowed.iter().any(|b| b == &ctx.branch) {
        return PolicyVerdict::satisfied(Policy::BranchRestriction);
    }
    PolicyVerdict::refused(
        Policy::BranchRestriction,
        format!(
            "branch '{}' is not allowed for channel '{}' (allowed: {})",
            ctx.branch,
            ctx.channel,
            allowed.join(", ")
        ),
    )
    .with_site("policy evaluation before release")
    .with_fix("switch to an allowed branch or update [policy.allowed_branches]")
}

fn check_freeze_window(rules: &PolicyRules, ctx: &PolicyContext) -> PolicyVerdict {
    let Some(window) = rules.freeze_windows.iter().find(|w| w.contains(&ctx.now_rfc3339_utc)) else {
        return PolicyVerdict::satisfied(Policy::FreezeWindow);
    };
    PolicyVerdict::refused(
        Policy::FreezeWindow,
        format!(
            "release freeze window '{}' is active ({} .. {})",
            window.name, window.start_utc, window.end_utc
        ),
    )
    .with_site("policy evaluation before release")
    .with_fix("wait until the freeze window ends or adjust [policy.freeze_windows]")
}

fn check_minimum_gates(rules: &PolicyRules, ctx: &PolicyContext) -> PolicyVerdict {
    if ctx.attested_gates >= rules.min_gates {
        return PolicyVerdict::satisfied(Policy::MinimumGates);
    }
    PolicyVerdict::refused(
        Policy::MinimumGates,
        format!(
            "attested gates ({}) below required minimum ({})",
            ctx.attested_gates, rules.min_gates
        ),
    )
    .with_site("policy evaluation before release")
    .with_fix("record the missing gate attestations via `cutver gate attest`")
}

fn check_signed_commits(rules: &PolicyRules, ctx: &PolicyContext) -> PolicyVerdict {
    if !rules.require_signed_commits || ctx.commit_signed {
        return PolicyVerdict::satisfied(Policy::SignedCommits);
    }
    PolicyVerdict::refused(Policy::SignedCommits, "HEAD commit is unsigned")
        .with_site("policy evaluation before release")
        .with_fix("sign release commits before releasing")
}

fn check_signed_tags(rules: &PolicyRules, ctx: &PolicyContext) -> PolicyVerdict {
    if !rules.require_signed_tags || ctx.tag_signed {
        return PolicyVerdict::satisfied(Policy::SignedTags);
    }
    PolicyVerdict::refused(Policy::SignedTags, "release tag signing is required")
        .with_site("policy evaluation before release")
        .with_fix("enable tag signing in git config before releasing")
}
