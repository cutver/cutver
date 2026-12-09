//! What `cutver publish --resume` accepts as evidence, and what it refuses (#326 S4, D2, D4).
//!
//! Nothing persists a run record, so the plan a resume re-reads is the repository itself: the release
//! tag here and on the remote, the floating major tag, and one `publish-<i>` attestation per
//! `[publish] commands` entry. Within that evidence a resume repeats only the steps that are harmless
//! to repeat; everything this module refuses would repeat a step whose evidence names another release,
//! which is the failure D2 exists to prevent — a retry that re-runs `cargo publish` because the tool
//! could not tell.
//!
//! `[publish] commands` is the one step that is not repeatable, because it is an arbitrary command. A
//! gate name becomes an attestation *file name* (`crates/cutver-core/src/config/gates/store.rs`), so a command line
//! cannot be one: the identity is the entry's 1-based position in declaration order — `publish-1`,
//! `publish-2` (D4). The index is stable because the list lives in `cutver.toml`, and a reordering is
//! a config change a reviewer sees.

use crate::bump::Error;
use crate::bump::exec::guard;
use crate::config::Config;
use crate::config::gates::{self, GateName};
use crate::git;
use crate::policy::{self, Policy, PolicyVerdict};

use super::PublishRequest;

/// The remote every push and every remote tag question names (`git::ops` sends `origin`).
const REMOTE: &str = "origin";

/// The gate name that attests `[publish] commands` entry `index`, which is 1-based (D4).
const COMMAND_GATE_PREFIX: &str = "publish-";

/// The `Where:` clause the tag and the command preconditions share.
const RESUME_SITE: &str = "`cutver release publish --resume` preconditions, before the tag, the pushes and the \
                          publish commands";

/// The refusal for `cutver publish --resume` without `--commit` (D5).
///
/// Pure, and answered before anything is read: `--commit` is what names the release a resume
/// continues, so without it the invocation could only be a plain publish wearing the opposite flag.
pub(super) fn require_commit() -> Error {
    let verdict = PolicyVerdict::refused(
        Policy::ResumeNeedsCommit,
        "`cutver release publish --resume` requires `--commit`: a resume cannot re-identify the release it \
         continues",
    )
    .with_site(
        "`cutver release publish --resume` preconditions, before the clean-tree check and before the tag, the \
         pushes and the publish commands",
    )
    .with_fix(
        "pass the release commit an earlier run left behind (`--commit $(git rev-parse HEAD)`). Nothing \
         persists a run record, so `--commit` is the only thing a resume can compare HEAD, the tag and \
         the attestations against; without it the invocation would be a plain publish, which is `cutver \
         publish --tag <tag>` with no `--resume`. Nothing was written, tagged, pushed or executed.",
    );
    policy::checked(&verdict, Error::ResumeNeedsCommit)
}

/// Everything a resume needs the repository to agree with before it repeats a single step.
pub(super) fn require_evidence(config: &Config, request: &PublishRequest, commit: &str) -> Result<(), Error> {
    require_release_tag(config, request, commit)?;
    require_publish_commands(config, commit)
}

/// The release tag a resume continues, wherever it already exists: absent is a step to repeat, a tag
/// at `commit` is a step already done, and a tag anywhere else is another release's.
fn require_release_tag(config: &Config, request: &PublishRequest, commit: &str) -> Result<(), Error> {
    let repo = &config.root_dir;
    if git::tag_exists(repo, &request.tag)? {
        let actual = git::rev_parse(repo, &format!("{}^{{commit}}", request.tag))?;
        same_commit(&request.tag, "in this repository", commit, actual)?;
    }
    match git::remote_tag_exists(repo, REMOTE, &request.tag) {
        Ok(Some(actual)) => same_commit(&request.tag, "on remote 'origin'", commit, actual),
        Ok(None) => Ok(()),
        // A remote that cannot answer is not "no remote tag" (#262), and a resume must not treat an
        // unknown as evidence of anything.
        Err(unreachable) => Err(guard::TagCollision::Unreachable {
            remote: unreachable.remote,
            detail: unreachable.detail,
        }
        .into_error(&request.tag)),
    }
}

/// Accepts the tag only when it names the release commit this resume continues.
fn same_commit(tag: &str, found: &str, expected: &str, actual: String) -> Result<(), Error> {
    if actual.eq_ignore_ascii_case(expected) {
        return Ok(());
    }
    let verdict = PolicyVerdict::refused(
        Policy::ResumeTag,
        format!(
            "`cutver release publish --resume` cannot continue release '{tag}': the tag points at {actual} \
             {found}, not at the release commit {expected}"
        ),
    )
    .with_site(RESUME_SITE)
    .with_fix(format!(
        "a tag naming another commit is a different release, so repeating a step over it would rewrite \
         something this run did not do. Confirm what the remote holds (`git ls-remote origin`), then \
         point the tag back at {expected}: in this repository that is `git tag -f -a {tag} {expected}`. \
         On a remote, the local retag is not enough, because the resume reads the remote tag too, so the \
         remote tag has to be moved explicitly (`git push --force origin {tag}`), which rewrites a \
         published name: do that only if this release must own it. Otherwise publish the release {actual} \
         belongs to. Nothing was written, pushed or executed."
    ));
    Err(policy::checked(
        &verdict,
        Error::ResumeTagElsewhere {
            tag: tag.to_string(),
            found: found.to_string(),
            expected: expected.to_string(),
            actual,
        },
    ))
}

/// One `publish-<i>` attestation per `[publish] commands` entry, in declaration order (D4).
///
/// A recorded `failure` answers no better than an absent file: the point of the rule is that the gate
/// channel already holds the step as done for this commit, and a `failure` says it is not.
fn require_publish_commands(config: &Config, commit: &str) -> Result<(), Error> {
    for index in 1..=config.publish.commands.len() {
        let gate = command_gate(index);
        let attested = gates::read(config, &gate).filter(|attested| attested.covers(commit));
        if attested.is_some_and(|attested| attested.conclusion.passed()) {
            continue;
        }
        let command = config.publish.commands[index - 1].clone();
        let path = gates::relative(config, &gates::path_of(config, &gate));
        let verdict = PolicyVerdict::refused(
            Policy::ResumeCommand,
            format!(
                "`cutver release publish --resume` will not repeat `[publish] commands` entry {index} \
                 ('{command}'): the gate channel holds no '{gate}' attestation with conclusion \
                 'success' for release commit {commit} (looked for '{path}')"
            ),
        )
        .with_site(RESUME_SITE)
        .with_fix(format!(
            "a `[publish] commands` entry is an arbitrary command, so a resume repeats it only when the \
             gate channel already records it as done for this commit, and '{gate}' names the entry's \
             1-based position in the declaration. Once that step really succeeded, record the verdict \
             (`cutver gate attest {gate} --commit {commit} --conclusion success`) and re-run the resume. \
             Nothing was written, pushed or executed."
        ));
        return Err(policy::checked(
            &verdict,
            Error::ResumePublishCommandUnattested {
                index,
                command,
                gate: gate.to_string(),
                commit: commit.to_string(),
                path,
            },
        ));
    }
    Ok(())
}

/// The gate name of `[publish] commands` entry `index`, which is 1-based (D4).
fn command_gate(index: usize) -> GateName {
    // `<prefix><n>` is letters, a dash and digits: the parse cannot fail on input, so a failure here
    // would be a bug in this file rather than something a caller can act on.
    GateName::parse(format!("{COMMAND_GATE_PREFIX}{index}")).expect("`publish-<n>` is a valid gate name")
}
