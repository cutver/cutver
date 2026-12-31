//! The accepted key sets the schema pass checks `cutver.toml` against.
//!
//! Split out of `validation.rs` so that file stays inside its recorded source-line cap
//! (`tests/source_line_budget.rs`): the ratchet allows it to shrink, never to grow.

/// Accepted top-level keys of `cutver.toml`.
///
/// `project` is deliberately absent: 1.0.0 removed the table, whose only key was parsed and read by
/// nothing (`docs/reference/configuration.md` § "Removed in 1.0.0"). A document that declares it is
/// refused as an unknown key rather than accepted and ignored.
pub(super) const ROOT_KEYS: &[&str] = &[
    "version",
    "workspace",
    "manifest",
    "artifact",
    "preflight",
    "changelog",
    "git",
    "release_notes",
    "hooks",
    "publish",
    "plugins",
    "gates",
    "needs",
];
pub(super) const VERSION_KEYS: &[&str] = &["current_source", "strategy", "plugin"];
pub(super) const WORKSPACE_KEYS: &[&str] = &["versioning", "release_units", "tag_template"];
/// Union of every `ManifestKind` variant's keys. The flattened enum owns these,
/// so the schema pass cannot know which kind a given table declares without
/// duplicating serde's tag dispatch; the union keeps every valid key accepted.
pub(super) const MANIFEST_KEYS: &[&str] = &[
    "path",
    "glob",
    "package",
    "primary",
    "versioning",
    "changelog",
    "kind",
    "field",
    "version_name_field",
    "version_code_field",
    "pattern",
    "replacement",
    "table",
    "plugin",
    "template",
];
pub(super) const CHANGELOG_KEYS: &[&str] = &[
    "path",
    "format",
    "mode",
    "entry_template",
    "template",
    "template_file",
    "full_template",
    "header_template",
    "include_scopes",
    "fallback_entry",
    "ignore_release_commits",
    "ignore_scopes",
    "plugin",
    "new_contributors",
];
pub(super) const GIT_KEYS: &[&str] = &[
    "tag_prefix",
    "commit_message",
    "require_clean_tree",
    "require_branch",
    "floating_major_tag",
];
/// `[release_notes]` is closed too: where notes live and where the gate starts, nothing else.
pub(super) const RELEASE_NOTES_KEYS: &[&str] = &["dir", "since"];
pub(crate) const HOOKS_KEYS: &[&str] = &[
    "pre_bump",
    "post_bump",
    "post_commit",
    "pre_publish",
    "post_tag",
    "post_push",
    "post_release",
    "pre_promote",
    "post_promote",
    "post_notes_sync",
    "on_rollback",
    "on_publish_failed",
    "default_timeout",
    "stage_paths",
];
pub(super) const PUBLISH_KEYS: &[&str] = &["push", "commands", "default_timeout"];
/// `[[artifact]]` is a closed key set: a typo here is rejected exactly like one in `[publish]`.
pub(super) const ARTIFACT_KEYS: &[&str] = &["glob", "at_least", "description"];
/// `[gates]` is a closed key set: the attestation directory, required gates, and optional trust policy.
pub(crate) const GATES_KEYS: &[&str] = &["dir", "require", "trust"];
/// `[gates.trust]` policy keys (ADR-0021).
pub(crate) const GATES_TRUST_KEYS: &[&str] = &[
    "require_signed",
    "issuer",
    "workflow_ref",
    "public_keys",
    "max_age_seconds",
    "trust_root_path",
];
/// `[needs.<phase>]` accepts the two checks that are decidable locally. `network` is deliberately
/// absent: a probe the lean build cannot make would be a declaration nothing verifies (#326 gap 8).
pub(crate) const NEEDS_KEYS: &[&str] = &["env", "path"];
pub(super) const PLUGIN_KEYS: &[&str] = &[
    "runtime",
    "source",
    "hash",
    "command",
    "capabilities",
    "operations",
    "lockfiles",
    "events",
    "phases",
    "advisory",
    "manifest_match",
    "permissions",
    "timeout_seconds",
    "config",
];
pub(super) const PERMISSIONS_KEYS: &[&str] = &["network", "env", "filesystem"];
