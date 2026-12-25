# ADR-0014: Add `forge.v1` capability for typed forge release and notes-sync operations

**Status**: proposed
**Date**: 2026-12-24
**Owner**: repository maintainer
**Depends on**: [Pillar VII.1](../../CONTRACT.md) (ADR-ratified capability contracts)

## Context

`cutver-pdk` currently ships four capability slots: `manifest.v1`, `lifecycle.v1`, `changelog.v1`,
and `versioning.v1` (`crates/cutver-pdk/src/types.rs:7-16`). Forge operations such as creating a
GitHub release currently sit inside `lifecycle.v1` via `on_post_release` (`cutver.toml:77-99`),
which creates three limits:

1. **No post-release notes update path.** Once a tag is pushed and the `post-release` attestation is
   recorded, `release publish` refuses existing tags and `release publish --resume` skips
   `on_post_release` because that attestation already exists for the commit
   (`crates/cutver-core/src/bump/exec/publish/resume.rs:34,186-189`). Editing `.github/releases/<tag>.md`
   after publication therefore leaves published forge release notes stale unless updated outside
   `cutver`.
2. **Overloaded lifecycle semantics.** `on_post_release` means "run after a release commit is
   published" (creating a release, notifying chat, or triggering webhooks). Re-running it to patch a
   release body risks resetting `draft`/`prerelease` flags or firing unrelated side effects.
3. **No provider-neutral forge contract.** GitHub, GitLab, Forgejo/Gitea, and Bitbucket share the
   same release operations (create/update a release record, update notes, attach artifacts), yet
   `lifecycle.v1` gives plugins no typed DTO for idempotent updates or partial dry-run reporting.

Under Pillar VII.1 of [the engineering contract](../../CONTRACT.md), `cutver-core` keeps no HTTP
client and no provider SDK, while [ADR-0011](0011-drive-release-prs-through-an-adapter-over-the-two-phase-contract.md)
keeps Release PR orchestration in an external adapter. A dedicated `forge.v1` slot brings typed
release-host operations to plugins without weakening either boundary.

## Prerequisite Core Fix

Before implementing `forge.v1`, a non-breaking core slice should fix the existing `[release_notes]`
source-of-truth mismatch:

- `notes::check_pending` blocks `bump` when `<dir>/<tag>.md` is missing and states that the release
  body comes from that file (`crates/cutver-core/src/bump/exec/notes.rs:76-136`), yet
  `pipeline.rs` sends the rendered `CHANGELOG.md` entry in `PostReleasePayload.notes`
  (`crates/cutver-core/src/bump/exec/pipeline.rs:153-157`).
- `release publish` reads only `--notes-file` and sends `notes: None` when omitted instead of
  falling back to `config.release_notes.path_for(tag)`
  (`crates/cutver-core/src/bump/exec/publish/context.rs:43-59`).
- `[release_notes]` lacks workspace-confinement validation on `dir`, and unparseable `since` values
  silently become `None` (`crates/cutver-core/src/bump/exec/notes.rs:206-210`).

That slice ships independently in `cutver-core` with no PDK wire change.

## Decision

Introduce a new versioned plugin capability, `Capability::ForgeV1` (`"forge.v1"`), in `cutver-pdk`
and `cutver-core` to isolate idempotent forge release operations behind explicit capability grants.

### Proposed Wire Contract (`forge.v1`)

| Operation | Purpose | Idempotency |
| :--- | :--- | :--- |
| `upsert_release` | Create or update a forge release for an existing tag (`title`, `notes`, `draft`, `prerelease`) | Keyed by `tag_name`; does not rewrite Git history or tags |
| `sync_notes` | Update only the body of an existing release for `tag_name`, preserving `draft`, `prerelease`, title, and assets | Repeating with identical `notes` yields the same remote body |
| `upload_asset` | Attach a build artifact digest-verified on disk (`path`, `name`, `sha256`) to an existing release | Replaces or skips matching asset name according to explicit mode |

```text
Request  (sync_notes): { root_dir, version, tag_name, commit_sha, notes, dry_run, source }
Response (sync_notes): { release_id, release_url, changed, dry_run }
```

### Proposed CLI & MCP Surface

- A new subcommand (`cutver release notes-sync`) would accept `--tag <TAG>`, optional
  `--notes-file <PATH>`, `--dry-run`, and `--json`.
- Notes resolution order: explicit `--notes-file`, then `[release_notes] path_for(tag)` when
  configured, else fail closed without synthesizing a fallback body.
- When `[release_notes]` is declared, reuse the existing notes validator (non-blank file and
  breaking-commit reference check) before dispatching to plugins.
- `cutver-mcp` would expose the matching mutating tool behind `elicitation/create` by shelling out
  to the CLI `schemaVersion: 1` contract (`tests/engine_surface.rs`).
- Updating release notes via `sync_notes` does not mutate Git history, tags, or existing
  `post-release` attestations.

### Security & Compatibility

- Plugins implementing `forge.v1` receive zero ambient authority (Pillar VI.2): network hosts and
  token environment variables must be explicitly declared under `[plugins.<name>.permissions]`.
- `forge.v1` ships additively alongside `lifecycle.v1`; existing `v1` plugins such as
  `github-publish` continue operating unchanged until migrated.
- `cutver-core` gains no HTTP client, no GitHub token handling, and no provider-specific logic.

## Consequences

- Teams can edit release notes after cutting a release and synchronize the published forge body
  through one typed, dry-runnable command across GitHub, GitLab, or Forgejo/Gitea plugins.
- `lifecycle.v1` returns to pure lifecycle notifications rather than carrying forge release CRUD.
- Implementing `forge.v1` requires a coordinated `cutver-pdk` minor bump, wire-contract fixture
  updates (`tests/plugin_wire_contract.rs`), a `cutver-core` API snapshot update, and plugin-side
  adoption.
- Until `forge.v1` ships, CI workflows can update notes via an external step (for example
  `gh release edit`) after `cutver doctor --check-notes` passes.

## Alternatives rejected

- **Overloading `on_post_release` for notes updates** — conflates creating a release with editing
  its body, breaks the single-meaning guarantee of the `post-release` attestation, and can re-fire
  unrelated notification hooks.
- **Adding a GitHub HTTP client inside `cutver-core`** — violates Pillar VII.1, expands the core
  dependency graph, and couples the engine to one forge.
- **Leaving notes sync solely to ad-hoc CI scripts** — forces every downstream repository to
  re-implement tag checks, validation, and provider-specific API calls outside `cutver`.

## Traceability

- Framework: [Pillar VII.1](../../CONTRACT.md)
- Related decision: [ADR-0011](0011-drive-release-prs-through-an-adapter-over-the-two-phase-contract.md)
- Existing wire DTOs: `crates/cutver-pdk/src/types.rs` and `crates/cutver-pdk/src/lifecycle.rs`
