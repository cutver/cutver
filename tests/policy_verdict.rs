//! The policy skeleton proven from outside the crate (#449 S3).
//!
//! `PolicyVerdict` is a library surface: no command serializes it, so the only contract it has is the
//! one asserted here — the wire shape of the five decisions, which clauses a verdict carries, and that
//! the two renderings reproduce the message this code prints today. The strings below are read from
//! the code that produces them, not retyped from memory: `crates/cutver-core/src/bump/plan/guards.rs`
//! (the blocker remedy) and `crates/cutver-core/src/bump/plan/tests.rs` (the clean-tree detail).

use cutver_core::policy::{Policy, PolicyVerdict};
use serde_json::{Value, json};

/// The remedy the plan appends to a dirty tree, verbatim from `dirty_tree_blocker`.
const DIRTY_TREE_FIX: &str = "commit or stash them, or set `[git] require_clean_tree = false` to plan a \
                              tree that is not committed yet";

/// The detail `git::status` carries today for one modified and one untracked entry.
const DIRTY_TREE_DETAIL: &str =
    "working tree has uncommitted changes:\n M crates/cutver-core/src/bump/plan.rs\n?? notes.md";

fn shape(verdict: &PolicyVerdict) -> Value {
    serde_json::to_value(verdict).expect("a verdict is serializable")
}

#[test]
fn each_policy_serializes_the_decision_it_names() {
    let cases = [
        (Policy::CleanTree, "clean-tree"),
        (Policy::RequiredGates, "required-gates"),
        (Policy::ResumeNeedsCommit, "resume-needs-commit"),
        (Policy::ResumeTag, "resume-tag"),
        (Policy::ResumeCommand, "resume-command"),
        (Policy::Needs, "needs"),
    ];
    for (policy, name) in cases {
        assert_eq!(
            shape(&PolicyVerdict::satisfied(policy)),
            json!({ "policy": name, "outcome": "satisfied" }),
            "a satisfied verdict is the policy and the outcome, and nothing else"
        );
        assert_eq!(
            shape(&PolicyVerdict::refused(policy, "why")),
            json!({ "policy": name, "outcome": "refused", "reason": "why" }),
            "a refusal without clauses carries the reason alone"
        );
    }
}

#[test]
fn a_satisfied_verdict_carries_no_reason_site_or_fix() {
    let verdict = PolicyVerdict::satisfied(Policy::RequiredGates);
    assert_eq!(verdict.outcome, cutver_core::policy::Outcome::Satisfied);
    assert!(verdict.reason.is_none(), "{verdict:?}");
    assert!(verdict.site.is_none(), "{verdict:?}");
    assert!(verdict.fix.is_none(), "{verdict:?}");
    assert_eq!(verdict.abort_message(), "");
    assert_eq!(verdict.blocker(), "");
}

#[test]
fn a_refused_verdict_carries_the_clauses_it_was_given() {
    let bare = PolicyVerdict::refused(Policy::ResumeTag, "the tag names another commit");
    assert!(bare.site.is_none(), "{bare:?}");
    assert!(bare.fix.is_none(), "{bare:?}");
    assert_eq!(
        bare.abort_message(),
        "the tag names another commit",
        "a bare refusal adds no clause it does not carry"
    );

    let with_site = bare
        .clone()
        .with_site("`cutver release publish --resume` preconditions");
    assert_eq!(
        with_site.abort_message(),
        "the tag names another commit\n  Where: `cutver release publish --resume` preconditions"
    );
    assert_eq!(with_site.blocker(), "the tag names another commit");

    let full = with_site.with_fix("point the tag back at the release commit");
    assert_eq!(
        shape(&full),
        json!({
            "policy": "resume-tag",
            "outcome": "refused",
            "reason": "the tag names another commit",
            "site": "`cutver release publish --resume` preconditions",
            "fix": "point the tag back at the release commit"
        })
    );
    assert_eq!(
        full.abort_message(),
        "the tag names another commit\n  Where: `cutver release publish --resume` preconditions\n  Fix: point \
         the tag back at the release commit"
    );
}

#[test]
fn the_clean_tree_verdict_reproduces_the_abort_message_and_the_blocker() {
    // The abort message: the detail the guard hands `git::Error::Guard`, unchanged (#326 S4).
    let verdict = PolicyVerdict::refused(Policy::CleanTree, DIRTY_TREE_DETAIL);
    assert_eq!(verdict.abort_message(), DIRTY_TREE_DETAIL);

    // The blocker: the same decision collapsed to one line and given its remedy, byte for byte what
    // `dirty_tree_blocker` returns today.
    let blocker = verdict.with_fix(DIRTY_TREE_FIX).blocker();
    assert_eq!(
        blocker,
        "working tree has uncommitted changes: M crates/cutver-core/src/bump/plan.rs ?? notes.md; \
         commit or stash them, or set `[git] require_clean_tree = false` to plan a tree that is not \
         committed yet"
    );
    assert!(!blocker.contains('\n'), "a blocker is one line: {blocker:?}");
}

#[test]
fn a_verdict_round_trips_through_its_serialized_shape() {
    let verdict = PolicyVerdict::refused(Policy::ResumeCommand, "the gate channel holds no entry")
        .with_site("`cutver release publish --resume` preconditions")
        .with_fix("record the verdict and re-run the resume");
    let text = serde_json::to_string(&verdict).expect("a verdict is serializable");
    let read: PolicyVerdict = serde_json::from_str(&text).expect("a verdict is deserializable");
    assert_eq!(read, verdict);
}
