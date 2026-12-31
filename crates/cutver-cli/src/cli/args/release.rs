//! Clap shapes for `cutver release`: the three verbs that cut a release (ADR-0008, S2).
//!
//! They live in their own file for the reason the plugin and gate shapes do: the first level is a noun
//! and the verbs under it are the noun's family, so the family owns its file instead of sitting in the
//! root command's. Every flag moved here with its verb, unchanged — same long name, same short alias,
//! same value name, same help sentence — because 2.0.0 moves the tree and not the surface (S2).

use std::path::PathBuf;

use clap::Subcommand;

use super::commands::{BumpLevel, Channel};

#[derive(Subcommand, Debug)]
pub enum ReleaseCommands {
    /// Synchronize versions across manifests, run preflight checks, update changelog, and create a Git commit and tag
    Bump {
        /// SemVer level to increment
        #[arg(value_enum, default_value = "auto")]
        level: BumpLevel,
        /// Publish the version the level cuts on this channel: `stable` is the release itself, and any valid lowercase SemVer prerelease identifier (`alpha`, `beta`, `rc`, `dev`, `canary`, `preview`, ...) appends the channel and starts its counter (`1.3.0` becomes `1.3.0-alpha.1`). The bare word "channel" always means this ladder, never the CI output channel or the gate channel
        #[arg(long, value_name = "CHANNEL")]
        channel: Option<Channel>,
        /// Simulate the release pipeline without modifying files or creating Git commits/tags
        #[arg(long)]
        dry_run: bool,
        /// Skip named preflight verification steps (repeatable)
        #[arg(long, value_name = "STEP")]
        skip_preflight: Vec<String>,
        /// Initial release without incrementing version strings in manifests (Gradle versionCode still increments)
        #[arg(long = "first-release", visible_alias = "fr")]
        first_release: bool,
        /// Create the release commit and push the branch, then stop: the tag, its pushes, `[publish] commands` and the post-release plugins wait for `cutver release publish`
        #[arg(long)]
        defer_publish: bool,
        /// Stop after creating the local release commit without pushing the branch (requires `--defer-publish`). Leaves `[publish] push` in `cutver.toml` unchanged so `cutver release publish` still pushes the tag once a Release PR merges
        #[arg(long)]
        no_push: bool,
        /// Print the release result as a single JSON object on stdout instead of the plan tree. Child processes (`[preflight]`, `[hooks]`, `[publish] commands` and `git`) route their stdout to stderr so stdout carries only the JSON object; `--report` writes the same object to a file atomically
        #[arg(long)]
        json: bool,
        /// Write the release result to this file as one JSON line, atomically, and nothing else. Applies to real and `--dry-run` runs alike, and is independent of `--json`
        #[arg(long, value_name = "PATH")]
        report: Option<PathBuf>,
        /// Target one package in an independent workspace (`[workspace] release_units = "independent"`)
        #[arg(long, value_name = "NAME")]
        package: Option<String>,
    },
    /// Compute the release the workspace is about to cut and print it without changing anything
    Plan {
        /// SemVer level to increment
        #[arg(value_enum, default_value = "auto")]
        level: BumpLevel,
        /// Report the version the run would cut on this channel: `stable` is the release itself, and any valid lowercase SemVer prerelease identifier (`alpha`, `beta`, `rc`, `dev`, `canary`, `preview`, ...) appends the channel and starts its counter (`1.3.0` becomes `1.3.0-alpha.1`). A plan computes it and writes nothing, exactly like a plan on the ladder without the flag
        #[arg(long, value_name = "CHANNEL")]
        channel: Option<Channel>,
        /// Print the plan as one JSON object on stdout instead of the plan tree
        #[arg(long)]
        json: bool,
        /// Skip named preflight verification steps (repeatable). A skipped step is reported as skipped and never run
        #[arg(long, value_name = "STEP")]
        skip_preflight: Vec<String>,
        /// Plan the initial release, which tags the version the manifests already declare
        #[arg(long = "first-release", visible_alias = "fr")]
        first_release: bool,
        /// Target one package in an independent workspace (`[workspace] release_units = "independent"`)
        #[arg(long, value_name = "NAME")]
        package: Option<String>,
    },
    /// Promote an existing prerelease forward to a target channel (defaults to `stable`). Fails closed if the current version is already stable or if the target would downgrade precedence in SemVer 2.0 order
    Promote {
        /// Target channel: `stable` (default) or any valid lowercase SemVer prerelease identifier (`alpha`, `beta`, `rc`, `dev`, `canary`, `preview`, ...)
        #[arg(default_value = "stable", value_name = "CHANNEL")]
        channel: Channel,
        /// Simulate the promotion pipeline without modifying files or creating Git commits/tags
        #[arg(long)]
        dry_run: bool,
        /// Skip named preflight verification steps (repeatable)
        #[arg(long, value_name = "STEP")]
        skip_preflight: Vec<String>,
        /// Create the release commit and push the branch, then stop: the tag, its pushes, `[publish] commands` and the post-release plugins wait for `cutver release publish`
        #[arg(long)]
        defer_publish: bool,
        /// Stop after creating the local release commit without pushing the branch (requires `--defer-publish`). Leaves `[publish] push` in `cutver.toml` unchanged so `cutver release publish` still pushes the tag once a Release PR merges
        #[arg(long)]
        no_push: bool,
        /// Print the promotion result as a single JSON object on stdout instead of the plan tree. Child processes route their stdout to stderr so stdout carries only the JSON object; `--report` writes the same object to a file atomically
        #[arg(long)]
        json: bool,
        /// Write the promotion result to this file as one JSON line, atomically, and nothing else
        #[arg(long, value_name = "PATH")]
        report: Option<PathBuf>,
        /// Target one package in an independent workspace (`[workspace] release_units = "independent"`)
        #[arg(long, value_name = "NAME")]
        package: Option<String>,
    },
    /// Publish a release `release bump --defer-publish` prepared: create the tag, push it, move the floating major tag, and run `[publish] commands`
    Publish {
        /// Release tag to publish; it must match the version the manifests declare at HEAD
        #[arg(long, value_name = "TAG")]
        tag: String,
        /// Release commit the caller verified; it must be HEAD
        #[arg(long, value_name = "SHA")]
        commit: Option<String>,
        /// Release notes for the `on_post_release` plugins. The clean-tree check exempts this
        /// file: it is an input to the command, not a change in the tree. Pass `-` to read the
        /// notes from standard input, which declares no input at all
        #[arg(long, value_name = "PATH")]
        notes_file: Option<PathBuf>,
        /// Refuse to publish unless this gate has an attestation for the commit being published
        /// (repeatable). The attestation directory is exempt from the clean-tree check, exactly
        /// like `--notes-file`
        #[arg(long, value_name = "NAME")]
        require_gate: Vec<String>,
        /// Validate and print the plan without creating a tag, pushing anything or running a command
        #[arg(long)]
        dry_run: bool,
        /// Continue a release an earlier `cutver release publish` left unfinished, driven by the repository instead of a run record: the steps that are harmless to repeat are repeated, and anything the evidence contradicts is refused. Requires `--commit`. It runs from the first `[publish] commands` entry nothing attests — the entries already attested as `publish-<i>` (1-based position) are never repeated — and dispatches `on_post_release` when every entry is attested and `post-release` is not
        #[arg(long)]
        resume: bool,
        /// Print the closing phase as one JSON object on stdout instead of the plan tree: the tag published, the commit, the refs pushed, whether the floating major tag moved, each `[publish] commands` result with its exit code, and which `on_post_release` plugins ran. A `--dry-run` reports the same keys with the values of a run that published nothing
        #[arg(long)]
        json: bool,
        /// Target one package in an independent workspace (`[workspace] release_units = "independent"`)
        #[arg(long, value_name = "NAME")]
        package: Option<String>,
    },
    /// Synchronize published release notes for an existing tag through a `forge.v1` plugin without rewriting Git history, tags, or attestations
    NotesSync {
        /// Existing release tag whose published notes should be synchronized
        #[arg(long, value_name = "TAG")]
        tag: String,
        /// Optional path to the release notes file (defaults to `[release_notes] path_for(tag)` when declared; pass `-` to read from stdin)
        #[arg(long, value_name = "PATH")]
        notes_file: Option<PathBuf>,
        /// Target `forge.v1` plugin name when more than one plugin declares `forge.v1`
        #[arg(long, value_name = "NAME")]
        plugin: Option<String>,
        /// Validate notes and preview the plugin dispatch without mutating the remote release
        #[arg(long)]
        dry_run: bool,
        /// Print the sync result as one JSON object on stdout instead of human text
        #[arg(long)]
        json: bool,
    },
    /// Report current release version, branch, clean state, latest tag, and required gates
    Status {
        /// Print release status as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// List structured Conventional Commits in a release range
    Commits {
        /// Start Git ref (defaults to latest release tag)
        #[arg(long, value_name = "REF")]
        from: Option<String>,
        /// End Git ref (defaults to HEAD)
        #[arg(long, value_name = "REF")]
        to: Option<String>,
        /// Print commits as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Roll back a local-only release commit and tag (refuses if already pushed)
    Rollback {
        /// Explicit local tag name to delete alongside `HEAD`
        #[arg(long, value_name = "TAG")]
        tag: Option<String>,
        /// Preview the local rollback without deleting tags or resetting `HEAD`
        #[arg(long)]
        dry_run: bool,
        /// Print rollback details as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Execute a release plan strictly bound to its SHA-256 `PlanDigest`
    Apply {
        /// SemVer level matching the reviewed plan
        #[arg(value_enum, default_value = "auto")]
        level: BumpLevel,
        /// Approved 64-character SHA-256 plan digest emitted by `cutver plan`
        #[arg(long, value_name = "SHA256")]
        digest: String,
        /// Optional release channel matching the reviewed plan
        #[arg(long, value_name = "CHANNEL")]
        channel: Option<Channel>,
        /// Verify digest and preview execution without modifying files or Git state
        #[arg(long)]
        dry_run: bool,
        /// Print the release result as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
    /// Verify release readiness (manifest drift, clean tree, and required gate attestations)
    Verify {
        /// Print verification report as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
}
