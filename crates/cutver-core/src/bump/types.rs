use crate::config::glob::GlobError;
use crate::preflight;
use semver::Version;
use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Promotion(#[from] Box<crate::semver_bump::PromotionError>),
    #[error("git guard failed: {0}")]
    Git(#[from] crate::git::Error),
    #[error("failed to read '{path}': {source}")]
    Read { path: String, source: io::Error },
    #[error(
        "release notes on stdin were empty\n  Where: `cutver release publish --notes-file -`, before the tag, the pushes and the publish commands\n  Fix: pipe the rendered notes into the command (`cutver changelog latest --include-header | cutver release publish --tag <tag> --notes-file -`). A release published with no notes cannot be corrected by re-running, so this fails closed. Nothing was written."
    )]
    EmptyNotesStream,
    #[error("{0}")]
    NotesGate(String),
    #[error("{0}")]
    Hook(String),
    #[error("workspace graph drift: {0}")]
    WorkspaceGraph(String),
    #[error(
        "could not read '{path}' to record the bytes rollback would restore: {source}\n  Where: Phase 1, taking the pre-write snapshot, before anything was written\n  Fix: make the file readable again (its permissions, its encoding or the I/O path), then re-run. An unreadable target cannot be backed up, so nothing was written, staged, committed or tagged."
    )]
    ReadUnreadable { path: String, source: io::Error },
    #[error("current source '{path}': {source}")]
    CurrentSource {
        path: String,
        source: crate::manifest::Error,
    },
    #[error("manifest '{path}': {source}")]
    Manifest {
        path: String,
        source: crate::manifest::Error,
    },
    #[error("preflight failed: {0}")]
    Preflight(#[from] preflight::Error),
    #[error("changelog failed: {0}")]
    Changelog(#[from] crate::changelog::Error),
    #[error("stage failed: {0}")]
    Stage(#[source] crate::git::Error),
    #[error("commit failed: {0}")]
    Commit(#[source] crate::git::Error),
    #[error(
        "release tag name '{tag}' is not a valid git ref (built from `[git] tag_prefix = \"{prefix}\"`): {source}\n  Where: tag naming, before any file, commit or tag is written\n  Fix: change `[git] tag_prefix` in cutver.toml so that the prefix plus the version forms a valid git ref (git forbids whitespace and control characters, `~`, `^`, `:`, `?`, `*`, `[`, `\\`, `..`, `@{{`, a leading or trailing `/`, and a trailing `.` or `.lock`). Nothing was written, staged, committed or tagged."
    )]
    InvalidTagName {
        tag: String,
        prefix: String,
        #[source]
        source: crate::git::TagError,
    },
    #[error(
        "tag '{tag}' failed after commit {commit} was created: {source}\n  Where: tag creation, immediately after the release commit and before any push\n  Fix: the bump is already committed as {commit} and tag '{tag}' was not created; nothing was pushed. Once the cause is fixed, create the tag by hand (`git tag -a {tag} {commit}`) or undo the commit with a plain `git reset {commit}~1`, which keeps uncommitted work; do not reach for `--hard` here, it would discard changes this run never touched."
    )]
    Tag {
        tag: String,
        commit: String,
        // Boxed for the 128-byte `result_large_err` budget (`plugin::error::tests::plugin_error_stays_within_the_bump_result_budget`).
        #[source]
        source: Box<crate::git::Error>,
    },
    #[error(
        "tag '{tag}' failed in the closing phase of the release at commit {commit}: {source}\n  Where: tag creation in `cutver release publish`, after `cutver release bump --defer-publish` already pushed commit {commit} to the remote branch\n  Fix: tag '{tag}' was not created, so no tag push, no floating tag and no publish command ran. Unlike `cutver release bump`, this phase starts after the branch push, so the release commit may already be on the remote without a tag: confirm with `git ls-remote origin` before removing anything. Once the cause is fixed, re-run `cutver release publish --tag {tag}`, which creates only the missing tag and repeats the remaining steps; do not re-run `cutver release bump`, which would bump again."
    )]
    TagInClosingPhase {
        tag: String,
        commit: String,
        // Boxed for the same 128-byte `bump::Error` budget as `Tag` above.
        #[source]
        source: Box<crate::git::Error>,
    },
    #[error(
        "floating major tag '{tag}' failed after commit {commit} was created: {source}\n  Where: floating major tag update, which runs whether or not `[publish] push` is enabled; only the push of that tag depends on it\n  Fix: the local floating tag was not updated. Whether the branch and the release tag reached the remote depends on `[publish] push`; inspect with `git ls-remote origin` before removing anything, because a published ref stays published until you delete it. Recreate the floating tag by hand once the cause is fixed (`git tag -f -a {tag} {commit}`)."
    )]
    FloatingTag {
        tag: String,
        commit: String,
        #[source]
        source: Box<crate::git::Error>,
    },
    #[error(
        "release tag '{tag}' does not match the version the manifests declare at HEAD ('{declared}')\n  Where: `cutver release publish` validation, before the tag, the pushes and the publish commands\n  Fix: publish the tag this commit declares (`cutver release publish --tag {declared}`), or check out the release commit you meant to publish. Nothing was written."
    )]
    PublishTagMismatch { tag: String, declared: String },
    #[error(
        "release commit '{expected}' is not HEAD ('{actual}')\n  Where: `cutver release publish` validation, before the tag, the pushes and the publish commands\n  Fix: check out the commit you meant to publish (`git checkout {expected}`) and re-run. Dropping `--commit` is not an alternative: a plain `cutver release publish` with no `--commit` publishes the current HEAD, and `--resume` requires `--commit`. Nothing was written."
    )]
    PublishCommitMismatch { expected: String, actual: String },
    #[error(
        "`cutver release publish --resume` requires `--commit`: a resume cannot re-identify the release it continues\n  Where: `cutver release publish --resume` preconditions, before the clean-tree check and before the tag, the pushes and the publish commands\n  Fix: pass the release commit an earlier run left behind (`--commit $(git rev-parse HEAD)`). Nothing persists a run record, so `--commit` is the only thing a resume can compare HEAD, the tag and the attestations against; without it the invocation would be a plain publish, which is `cutver release publish --tag <tag>` with no `--resume`. Nothing was written, tagged, pushed or executed."
    )]
    ResumeNeedsCommit,
    #[error(
        "`cutver release publish --resume` cannot continue release '{tag}': the tag points at {actual} {found}, not at the release commit {expected}\n  Where: `cutver release publish --resume` preconditions, before the tag, the pushes and the publish commands\n  Fix: a tag naming another commit is a different release, so repeating a step over it would rewrite something this run did not do. Confirm what the remote holds (`git ls-remote origin`), then point the tag back at {expected}: in this repository that is `git tag -f -a {tag} {expected}`. On a remote, the local retag is not enough, because the resume reads the remote tag too, so the remote tag has to be moved explicitly (`git push --force origin {tag}`), which rewrites a published name: do that only if this release must own it. Otherwise publish the release {actual} belongs to. Nothing was written, pushed or executed."
    )]
    ResumeTagElsewhere {
        tag: String,
        found: String,
        expected: String,
        actual: String,
    },
    #[error(
        "`cutver release publish --resume` cannot read the `[publish] commands` attestations for commit {commit} as a contiguous prefix: entry {missing} ('{command}') is not attested while entry {attested} is (looked for '{attested_path}')\n  Where: `cutver release publish --resume` preconditions, before the tag, the pushes and the publish commands\n  Fix: only this program writes a `publish-<n>` record, and it writes them in declaration order, so a hole here is cutver's own bookkeeping and not a state a release is resumed from: the records and the run disagree about what happened, and executing the rest would guess at a command nobody can say ran. Compare the channel with `[publish] commands` and either delete the record for entry {attested} ('{attested_path}') so the resume starts from entry {missing}, or, if entry {missing} really finished outside this run, record it (`cutver gate attest publish-{missing} --commit {commit} --conclusion success`) and re-run the resume. Nothing was written, pushed or executed."
    )]
    ResumeAttestationGap {
        commit: String,
        missing: usize,
        attested: usize,
        command: String,
        attested_path: String,
    },
    #[error(
        "the run could not record its '{gate}' attestation for release commit {commit}: {reason}\n  Where: `cutver release publish`, immediately after the step the gate names completed and before the next one starts\n  Fix: the step really ran, so the release is further along than the gate channel says. Make '{dir}' writable, or move the channel with `[gates] dir`, and record the verdict this run could not (`cutver gate attest {gate} --commit {commit} --conclusion success`) before re-running: a resume reads that record to decide whether the step may be skipped. Nothing was rolled back, tagged or pushed again."
    )]
    PublishAttestation {
        gate: String,
        commit: String,
        dir: String,
        reason: String,
    },
    #[error(
        "declared artifact '{label}' matched {found} file(s), {required} required (glob '{glob}')\n  Where: `cutver release publish` artifact verification, after validation and before the tag, the pushes and the publish commands\n  Fix: build the files the glob names before publishing, or correct the `[[artifact]]` declaration in cutver.toml. Nothing was tagged, pushed or executed."
    )]
    ArtifactMissing {
        label: String,
        glob: String,
        found: usize,
        required: usize,
    },
    #[error("{}", .0.text())]
    NeedUnmet(Box<UnmetNeed>),
    #[error(
        "required gate '{gate}' has no attestation for commit {commit} in '{dir}'\n  Where: `cutver release publish` gate verification, after validation and before the tag, the pushes and the publish commands\n  {note}\n  Fix: record the verdict for this commit on the machine that verified it (`cutver gate attest {gate} --commit {commit} --conclusion success`), or, if this release does not depend on that gate, drop `--require-gate {gate}` and remove it from `[gates] require` in cutver.toml: the flag and the configuration are two sources, and dropping only the flag leaves a configured gate required. Attestations are data, not trust: cutver reads the file, it cannot verify the gate ran. Nothing was tagged, pushed or executed."
    )]
    GateMissing {
        gate: String,
        commit: String,
        dir: String,
        note: String,
    },
    #[error(
        "required gate '{gate}' recorded a failure for commit {commit} ({recorded})\n  Where: `cutver release publish` gate verification, after validation and before the tag, the pushes and the publish commands\n  Fix: the gate itself recorded a failure, so publishing would ship a release that did not pass it. Fix what the gate reported and record the passing verdict for this commit (`cutver gate attest {gate} --commit {commit} --conclusion success`), or, if this release does not depend on that gate, drop `--require-gate {gate}` and remove it from `[gates] require` in cutver.toml: the flag and the configuration are two sources, and dropping only the flag leaves a configured gate required. Nothing was tagged, pushed or executed."
    )]
    GateFailed {
        gate: String,
        commit: String,
        recorded: String,
    },
    #[error(
        "required gate '{gate}' failed `[gates.trust]` verification for commit {commit}: {detail}\n  Where: `cutver release publish` gate trust verification, before the tag, the pushes and the publish commands\n  Fix: re-attest '{gate}' with a trusted signer or run `cutver gate verify {gate} --commit {commit}` for details. Nothing was tagged, pushed or executed."
    )]
    GateUntrusted {
        gate: String,
        commit: String,
        detail: String,
    },
    #[error(
        "declared artifact glob '{pattern}' escapes the workspace root '{root}'\n  Where: resolving `[[artifact]]` declarations, before anything is tagged, pushed or executed\n  Fix: declare a glob relative to the workspace root that never walks out of it: no leading separator or drive, and no '..'. Nothing was tagged, pushed or executed."
    )]
    ArtifactGlobEscapes { pattern: String, root: String },
    #[error(
        "failed to read '{path}' while expanding the declared artifact glob '{pattern}': {source}\n  Where: resolving `[[artifact]]` declarations, before anything is tagged, pushed or executed\n  Fix: make the workspace readable again and re-run. Nothing was tagged, pushed or executed."
    )]
    ArtifactGlobRead {
        pattern: String,
        path: String,
        #[source]
        source: io::Error,
    },
    #[error(
        "the {level} release over '{range}' declares no compatibility decision\n  Where: the commit range '{range}', before any file, commit or tag is written\n  Fix: declare what this release does about compatibility in a commit inside that range: `BREAKING CHANGE: <migration>` (or `BREAKING-CHANGE:`, or a `!` after the type, as in `feat(api)!: rewrite the parser`) when it breaks, or `NO-BREAKING-CHANGE: <why this release stays compatible>` when it does not. A `patch` release needs neither declaration. Nothing was written, staged, committed or tagged."
    )]
    UndeclaredCompatibility { level: String, range: String },
    #[error("release tag {tag} already exists (points at {commit}) — resolve it before re-running")]
    TagExists { tag: String, commit: String },
    #[error(
        "release tag '{tag}' already exists remotely on '{remote}' (points at {commit}) — delete or resolve the remote tag before re-running"
    )]
    RemoteTagExists {
        tag: String,
        remote: String,
        commit: String,
    },
    #[error(
        "could not check release tag '{tag}' on remote '{remote}': {detail}\n  Where: tag collision check, before any file, commit or tag is written\n  Fix: make the remote reachable — offline CI, an expired or missing token, DNS and proxies are the usual causes — and confirm with `git ls-remote {remote}`. Nothing was written, staged, committed or tagged."
    )]
    RemoteTagCheck {
        tag: String,
        remote: String,
        detail: String,
    },
    #[error("write failed for '{path}'; rollback attempted. {rollback}")]
    WriteRollback {
        path: String,
        #[source]
        source: crate::atomic::Error,
        rollback: String,
    },
    #[error(
        "{error}\n  Where: rollback after the failure above\n  Rollback failed: {failures}\n  Fix: the working tree may no longer match its committed content. Inspect it with `git status` and restore each path named above from version control (`git checkout -- <path>`) or from your own copy; re-run the bump only once the tree is clean."
    )]
    RollbackFailed { error: Box<Error>, failures: String },
    #[error("pre_bump hook '{command}' failed with status {status}")]
    PreBumpHookFailed {
        command: String,
        status: std::process::ExitStatus,
    },
    #[error("failed to run pre_bump hook '{command}': {source}")]
    PreBumpHookSpawn {
        command: String,
        #[source]
        source: io::Error,
    },
    #[error("post_bump hook '{command}' failed with status {status}")]
    PostBumpHookFailed {
        command: String,
        status: std::process::ExitStatus,
    },
    #[error("failed to run post_bump hook '{command}': {source}")]
    PostBumpHookSpawn {
        command: String,
        #[source]
        source: io::Error,
    },
    #[error(
        "pre_bump hook '{command}' timed out after {elapsed_ms}ms (limit {timeout}s) and was killed with its process tree\n  Where: `[hooks] pre_bump`, which runs before any file is written\n  Fix: nothing was written, staged, committed or tagged, so there is nothing to unwind. Raise `[hooks] default_timeout` (seconds) if the hook legitimately needs longer, or fix the hook and re-run."
    )]
    PreBumpHookTimeout {
        command: String,
        timeout: u64,
        elapsed_ms: u128,
    },
    #[error(
        "post_bump hook '{command}' timed out after {elapsed_ms}ms (limit {timeout}s) and was killed with its process tree\n  Where: `[hooks] post_bump`, after the manifests and the changelog were written and before the release commit\n  Fix: no release commit was created, so nothing has to be reset by hand: the rollback restores the manifest and changelog files cutver wrote, the tag, the pushes and the publish commands never ran, and a file the hook itself created before it hung stays on disk, because it is not cutver's to delete — remove it by hand if the next run must start from a clean tree. Raise `[hooks] default_timeout` (seconds) if the hook legitimately needs longer, or fix the hook and re-run."
    )]
    PostBumpHookTimeout {
        command: String,
        timeout: u64,
        elapsed_ms: u128,
    },
    #[error(
        "publish push failed: {source}\n  Where: publish push, after commit {commit} and tag '{tag}' exist locally; the refspec that failed is named above and `git push` lists the refs that did land\n  Fix: the refs are pushed one at a time, in order (branch, release tag, floating tag), so nothing after the failed one ran. Inspect the actual remote state with `git ls-remote origin` before removing or reverting anything: a ref this run published stays published until you delete it, and a ref that existed before this run is not yours to delete. Do not re-run `cutver release bump` against already-bumped files."
    )]
    Push {
        commit: String,
        tag: String,
        #[source]
        source: Box<crate::git::Error>,
    },
    #[error("publish command '{command}' failed with status {status}")]
    PublishCommandFailed {
        command: String,
        status: std::process::ExitStatus,
    },
    #[error(
        "a publish command failed after release {tag} at commit {commit}: {source}\n  Where: publish commands, the last step, which run whether or not `[publish] push` is enabled\n  Fix: fix the command and re-run that command alone; do not re-run `cutver release bump`, which would bump again. Whether the branch and the tag are on the remote depends on `[publish] push`, so inspect with `git ls-remote origin` before deleting anything: a ref this run published stays published until you remove it, and a pre-existing ref is not yours to delete."
    )]
    PublishAfterCommit {
        commit: String,
        tag: String,
        #[source]
        source: Box<Error>,
    },
    #[error(
        "post-release plugin '{plugin}' failed after release {tag} at commit {commit}: {source}\n  Where: lifecycle hook 'on_post_release', the last step, which runs whether or not `[publish] push` is enabled\n  Fix: whether the release is published depends on `[publish] push`; inspect with `git ls-remote origin` before removing anything, because a ref this run published stays published until you delete it. Fix the plugin and dispatch `on_post_release` by hand rather than re-running `cutver release bump`."
    )]
    PostReleasePlugin {
        plugin: String,
        tag: String,
        commit: String,
        #[source]
        source: Box<crate::plugin::PluginError>,
    },
    #[error("failed to run publish command '{command}': {source}")]
    PublishCommandSpawn {
        command: String,
        #[source]
        source: io::Error,
    },
    #[error("publish command '{command}' timed out after {elapsed_ms}ms (limit {timeout}s)")]
    PublishCommandTimeout {
        command: String,
        timeout: u64,
        elapsed_ms: u128,
    },
    #[error("plugin error: {0}")]
    Plugin(#[from] crate::plugin::PluginError),
    #[error("invalid plugin name '{0}': {1}")]
    InvalidPluginName(String, crate::plugin::types::PluginNameError),
    #[error(
        "plugin '{plugin}' returned invalid SemVer version '{version}': {reason}\n  Where: plugin versioning resolution\n  Fix: ensure the versioning plugin produces a valid SemVer 2.0 version string."
    )]
    InvalidPluginVersion {
        plugin: String,
        version: String,
        reason: String,
    },
    #[error(
        "plugin '{plugin}' rejected pre-bump checks: {reason}\n  Where: lifecycle hook 'on_pre_bump'\n  Fix: resolve the pre-bump condition reported above."
    )]
    PreBumpRejected {
        plugin: crate::plugin::PluginName,
        reason: String,
    },
    #[error(
        "cutver release plan cannot compute this release: {what}\n  Where: `cutver release plan`, before it reports anything; the command dispatches no plugin code at all, because its only promise is that it changes nothing. Nothing was written.\n  Fix: {fix}"
    )]
    PlanNeedsPlugin { what: String, fix: String },
    #[error(
        "cutver release plan cannot report the notes for '{tag}': {reason}\n  Where: rendering the entry a real bump would prepend to '{path}', before anything is written (`cutver release plan` writes nothing, and it fails closed instead of printing `notes: null`)\n  Fix: give the project a renderable changelog — declare `[changelog] path` in cutver.toml, make that file readable, fix the template it names — and remove any existing '## [{tag}]' entry, which makes the prepend a no-op. Then re-run `cutver release plan`."
    )]
    PlanNotes { path: String, tag: String, reason: String },
}

/// One unmet `[needs.<phase>]` declaration (#326 gap 8), boxed inside [`Error::NeedUnmet`].
#[derive(Debug)]
pub struct UnmetNeed {
    pub phase: String,
    pub kind: String,
    pub name: String,
    pub detail: String,
    pub site: String,
    pub fix: String,
}

impl UnmetNeed {
    /// The three clauses a run prints: the reason, then the site, then the remedy.
    pub fn text(&self) -> String {
        format!(
            "`[needs.{}]` in cutver.toml declares {} '{}', which this host does not meet: {}
  Where: {}
  Fix: {}",
            self.phase, self.kind, self.name, self.detail, self.site, self.fix
        )
    }
}

impl From<crate::semver_bump::PromotionError> for Error {
    fn from(error: crate::semver_bump::PromotionError) -> Self {
        Self::Promotion(Box::new(error))
    }
}
impl From<GlobError> for Error {
    fn from(error: GlobError) -> Self {
        match error {
            GlobError::OutsideWorkspace { pattern, root } => Error::ArtifactGlobEscapes { pattern, root },
            GlobError::Read { pattern, path, source } => Error::ArtifactGlobRead { pattern, path, source },
        }
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Touched {
    pub path: String,
    pub old: String,
    pub new: String,
}

#[derive(Debug, serde::Serialize)]
pub struct Drift {
    pub path: String,
    pub expected: String,
    pub actual: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct ChangelogDrift {
    pub missing_in_changelog: Vec<String>,
    pub orphan_sections: Vec<String>,
}

impl ChangelogDrift {
    pub fn is_empty(&self) -> bool {
        self.missing_in_changelog.is_empty() && self.orphan_sections.is_empty()
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Change {
    pub path: String,
    pub old: Version,
    /// What rollback restores. `None` means absent before run (#261).
    pub original: Option<String>,
    pub new: String,
    pub changed: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BumpLevel {
    Patch,
    Minor,
    Major,
    Auto,
}

impl From<crate::semver_bump::Bump> for BumpLevel {
    fn from(b: crate::semver_bump::Bump) -> Self {
        match b {
            crate::semver_bump::Bump::Patch => BumpLevel::Patch,
            crate::semver_bump::Bump::Minor => BumpLevel::Minor,
            crate::semver_bump::Bump::Major => BumpLevel::Major,
        }
    }
}
