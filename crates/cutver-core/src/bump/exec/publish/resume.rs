//! The attestations of a closing phase: the ones the run writes, and the ones a resume reads
//! (#326 S2, S3, S4, S5, D2, D4).
//!
//! An attestation has two jobs, and one module owns both because splitting them is how the two
//! meanings diverge (S2): the closing phase writes one as its own record that a step completed, and a
//! resume reads the same file as the evidence that says where to continue. Nothing else persists a run
//! record, so the channel is the plan the next invocation re-reads — the release tag here and on the
//! remote, the floating major tag, one `publish-<i>` attestation per `[publish] commands` entry, and
//! `post-release` for the plugin dispatch.
//!
//! Within that evidence a resume repeats only the steps that are harmless to repeat; the attested
//! prefix is a list of steps it must not repeat, never an authorization to skip the rest (S4). A hole
//! in that prefix is refused as this program's own bookkeeping defect rather than executed (S5).
//! Everything this module refuses would repeat a step whose evidence names another release, which is
//! the failure D2 exists to prevent — a retry that re-runs `cargo publish` because the tool could not
//! tell.
//!
//! A gate name becomes an attestation *file name* (`crates/cutver-core/src/config/gates/store.rs`), so a command line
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

/// The gate name prefix that attests a `publish.v1` plugin target (ADR-0016).
const PUBLISHER_GATE_PREFIX: &str = "publish-plugin-";

/// The gate name that attests a successful `on_post_release` dispatch (S3).
const POST_RELEASE_GATE: &str = "post-release";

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
         release publish --tag <tag>` with no `--resume`. Nothing was written, tagged, pushed or executed.",
    );
    policy::checked(&verdict, Error::ResumeNeedsCommit)
}

/// Everything a resume needs the repository to agree with before it repeats a single step.
pub(super) fn require_evidence(config: &Config, request: &PublishRequest, commit: &str) -> Result<(), Error> {
    require_release_tag(config, request, commit)?;
    require_contiguous_commands(config, commit, request.package.as_deref())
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

/// The `[publish] commands` record has to be a prefix, and a hole in it is refused (S5).
///
/// Only this program writes a `publish-<n>` attestation, and it writes them in declaration order, so
/// an attested entry after an unattested one means the records and the run disagree — cutver's own
/// bookkeeping defect, not a release state. It is named rather than executed: the command that would
/// run is one whose predecessors nothing can vouch for.
fn require_contiguous_commands(config: &Config, commit: &str, package: Option<&str>) -> Result<(), Error> {
    let missing = first_unattested(config, commit, package)?;
    let mut attested = None;
    for index in missing + 1..=config.publish.commands.len() {
        if is_attested_command(config, commit, index, package)? {
            attested = Some(index);
            break;
        }
    }
    let Some(attested) = attested else {
        return Ok(());
    };
    let command = config.publish.commands[missing - 1].clone();
    let gate = command_gate(config, commit, attested, package)?;
    let attested_path = gates::relative(config, &gates::path_of(config, &gate));
    let verdict = PolicyVerdict::refused(
        Policy::ResumeCommand,
        format!(
            "`cutver release publish --resume` cannot read the `[publish] commands` attestations for \
             commit {commit} as a contiguous prefix: entry {missing} ('{command}') is not attested while \
             entry {attested} is (looked for '{attested_path}')"
        ),
    )
    .with_site(RESUME_SITE)
    .with_fix(format!(
        "only this program writes a `publish-<n>` record, and it writes them in declaration order, so a \
         hole here is cutver's own bookkeeping and not a state a release is resumed from: the records and \
         the run disagree about what happened, and executing the rest would guess at a command nobody can \
         say ran. Compare the channel with `[publish] commands` and either delete the record for entry \
         {attested} ('{attested_path}') so the resume starts from entry {missing}, or, if entry {missing} \
         really finished outside this run, record it (`cutver gate attest publish-{missing} --commit \
         {commit} --conclusion success`) and re-run the resume. Nothing was written, pushed or executed."
    ));
    Err(policy::checked(
        &verdict,
        Error::ResumeAttestationGap {
            commit: commit.to_string(),
            missing,
            attested,
            command,
            attested_path,
        },
    ))
}

/// Where the attested prefix ends: the 1-based position of the first entry with no `success`
/// attestation for `(package, commit)`, or `commands.len() + 1` when every entry is attested (S4).
pub(super) fn first_unattested(config: &Config, commit: &str, package: Option<&str>) -> Result<usize, Error> {
    let total = config.publish.commands.len();
    for index in 1..=total {
        if !is_attested_command(config, commit, index, package)? {
            return Ok(index);
        }
    }
    Ok(total + 1)
}

/// Whether the channel attests every `[publish] commands` entry for `(package, commit)`.
pub(super) fn all_commands_attested(config: &Config, commit: &str, package: Option<&str>) -> Result<bool, Error> {
    Ok(first_unattested(config, commit, package)? > config.publish.commands.len())
}

/// Whether the channel attests the `on_post_release` dispatch for `(package, commit)`.
pub(super) fn post_release_attested(config: &Config, commit: &str, package: Option<&str>) -> Result<bool, Error> {
    Ok(is_attested(
        config,
        &post_release_gate(config, commit, package)?,
        commit,
        package,
    ))
}

/// Records that `[publish] commands` entry `index` completed for `(package, commit)`.
pub(super) fn record_command(config: &Config, commit: &str, index: usize, package: Option<&str>) -> Result<(), Error> {
    record(config, &command_gate(config, commit, index, package)?, commit, package)
}

/// Records that the `on_post_release` dispatch completed for `(package, commit)`.
pub(super) fn record_post_release(config: &Config, commit: &str, package: Option<&str>) -> Result<(), Error> {
    record(config, &post_release_gate(config, commit, package)?, commit, package)
}

/// Whether the attestation store records `plugin_name` as already published for `(package, commit)`.
pub(super) fn is_plugin_publisher_attested(
    config: &Config,
    commit: &str,
    plugin_name: &str,
    package: Option<&str>,
) -> Result<bool, Error> {
    Ok(is_attested(
        config,
        &publisher_gate(config, commit, plugin_name, package)?,
        commit,
        package,
    ))
}

/// Records that `publish.v1` plugin `plugin_name` completed for `(package, commit)`.
pub(super) fn record_plugin_publisher(
    config: &Config,
    commit: &str,
    plugin_name: &str,
    package: Option<&str>,
) -> Result<(), Error> {
    record(
        config,
        &publisher_gate(config, commit, plugin_name, package)?,
        commit,
        package,
    )
}

/// The one writer path: `gates::record_for_package`, matching `cutver gate attest`.
fn record(config: &Config, gate: &GateName, commit: &str, package: Option<&str>) -> Result<(), Error> {
    gates::record_for_package(config, gate, commit, gates::Conclusion::Success, None, package)
        .map(|_recorded| ())
        .map_err(|source| {
            let reason = match source {
                gates::AttestError::Write { source, .. } => source.to_string(),
                other => other.to_string(),
            };
            Error::PublishAttestation {
                gate: gate.to_string(),
                commit: commit.to_string(),
                dir: gates::relative(config, &gates::dir(config)),
                reason,
            }
        })
}

fn is_attested(config: &Config, gate: &GateName, commit: &str, package: Option<&str>) -> bool {
    gates::read(config, gate)
        .filter(|attestation| attestation.covers_package(commit, package))
        .is_some_and(|attestation| attestation.conclusion.passed())
}

fn is_attested_command(config: &Config, commit: &str, index: usize, package: Option<&str>) -> Result<bool, Error> {
    Ok(is_attested(
        config,
        &command_gate(config, commit, index, package)?,
        commit,
        package,
    ))
}

fn parse_scoped_gate(config: &Config, commit: &str, raw: String) -> Result<GateName, Error> {
    GateName::parse(&raw).map_err(|source| Error::PublishAttestation {
        gate: raw,
        commit: commit.to_string(),
        dir: gates::relative(config, &gates::dir(config)),
        reason: source.to_string(),
    })
}

fn command_gate(config: &Config, commit: &str, index: usize, package: Option<&str>) -> Result<GateName, Error> {
    let raw = match package {
        Some(pkg) => format!("{}-{COMMAND_GATE_PREFIX}{index}", gate_slug(pkg)),
        None => format!("{COMMAND_GATE_PREFIX}{index}"),
    };
    parse_scoped_gate(config, commit, raw)
}

fn post_release_gate(config: &Config, commit: &str, package: Option<&str>) -> Result<GateName, Error> {
    let raw = match package {
        Some(pkg) => format!("{}-{POST_RELEASE_GATE}", gate_slug(pkg)),
        None => POST_RELEASE_GATE.to_string(),
    };
    parse_scoped_gate(config, commit, raw)
}

fn publisher_gate(config: &Config, commit: &str, plugin_name: &str, package: Option<&str>) -> Result<GateName, Error> {
    let slug = gate_slug(plugin_name);
    let raw = match package {
        Some(pkg) => format!("{}-{PUBLISHER_GATE_PREFIX}{slug}", gate_slug(pkg)),
        None => format!("{PUBLISHER_GATE_PREFIX}{slug}"),
    };
    parse_scoped_gate(config, commit, raw)
}

fn gate_slug(package: &str) -> String {
    if !package.is_empty()
        && !package.starts_with('.')
        && package
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return package.to_string();
    }
    let trimmed = package.strip_prefix('@').unwrap_or(package);
    let mut slug = String::with_capacity(trimmed.len() + 2);
    for ch in trimmed.chars() {
        if ch == '/' {
            slug.push_str("--");
        } else if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
            slug.push(ch);
        } else {
            slug.push('_');
        }
    }
    slug.trim_start_matches('.').to_string()
}
