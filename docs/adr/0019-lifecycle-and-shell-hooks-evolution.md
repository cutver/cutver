# ADR-0019: Expand shell `[hooks]` and `lifecycle.v1` events across the two-phase release pipeline

**Status**: proposed
**Date**: 2026-12-24
**Owner**: repository maintainer
**Depends on**: [Pillar I.2](../../CONTRACT.md) and [Pillar VI.3](../../CONTRACT.md)

## Context

`cutver` currently exposes a narrow hook surface across its two extension mechanisms:

- Shell `[hooks]` accepts only `pre_bump` and `post_bump`, each as a single `Option<String>` command
  (`crates/cutver-core/src/bump/exec/hooks.rs:23-74`, `crates/cutver-core/src/config/types.rs:384-403`).
  `post_bump` auto-stages only `KNOWN_LOCKFILES` (`crates/cutver-core/src/bump/exec/hooks.rs:101-116`).
- Plugin `lifecycle.v1` exposes only `on_pre_bump`, `on_post_bump`, and `on_post_release`
  (`crates/cutver-pdk/src/lifecycle.rs:5-68`, `crates/cutver-core/src/bump/exec/pipeline.rs:133-228`).

That surface leaves concrete gaps once two-phase releases (`--defer-publish`, `--no-push`, and
`release publish`), prerelease promotion (ADR-0012, pending PR #520), and post-release notes sync
([ADR-0014](0014-forge-v1-capability-for-forge-release-operations.md)) are in play:

1. No hook runs before creating/pushing a tag in `release publish`, after creating the local tag
   (needed by tools reading `git describe`), or after pushing refs before registry uploads.
2. Under `--defer-publish --no-push`, `on_post_release` has not run yet, so nothing receives the
   newly created `commit_sha`.
3. Shell-only users have no `post_release` hook parity and no explicit `stage_paths` list for
   generated files beyond lockfiles (such as schemas or bindings).
4. Neither mechanism exposes best-effort failure hooks after a transaction rollback or a partial
   post-tag publish failure.
5. Single-string commands force non-portable `&&` chains across Windows and POSIX, and hooks lack
   channel filters, per-hook timeouts, or explicit `env` maps.

## Decision

Expand both `[hooks]` and `lifecycle.v1` additively so every meaningful boundary of the release
lifecycle carries one clear, documented hook while preserving full backward compatibility with
existing `cutver.toml` files and `v1` plugins.

### Proposed Lifecycle Hook Map

| Phase | Shell (`[hooks]`) | Plugin (`lifecycle.v1`) | Failure behavior |
| :--- | :--- | :--- | :--- |
| Pre-write validation | `pre_bump` (existing) | `on_pre_bump` (existing) | Aborts before touching disk |
| Inside `MutationTransaction` | `post_bump` (existing) + `stage_paths` | `on_post_bump` (existing) | Aborts and rolls back all files |
| Immediately after commit | `post_commit` | `on_post_commit` | Fails naming `commit_sha` (no rollback) |
| Closing phase, pre-tag | `pre_publish` | `on_pre_publish` | Aborts before creating or pushing tags |
| After local annotated tag | `post_tag` | `on_post_tag` | Fails naming `commit_sha`, `tag_name`, and `--resume` |
| After pushing commit and tag | `post_push` | `on_post_push` | Fails naming `commit_sha`, `tag_name`, and `--resume` |
| After publish completes | `post_release` | `on_post_release` (existing) | Attested for `--resume`; fails loudly |
| Prerelease promotion (ADR-0012) | `pre_promote`, `post_promote` | `on_pre_promote`, `on_post_promote` | `pre_promote` aborts before promotion |
| Notes sync ([ADR-0014](0014-forge-v1-capability-for-forge-release-operations.md)) | `post_notes_sync` | `on_post_notes_sync` | Fails without altering tags or attestations |
| Rollback notification | `on_rollback` | `on_rollback` | Best-effort; never masks original error |
| Post-tag publish failure | `on_publish_failed` | `on_publish_failed` | Best-effort; carries step and `--resume` command |

- **`stage_paths` on `post_bump`**: an explicit list of repository-relative forward-slash paths
  (Pillar II.3) allowed into the release commit alongside `KNOWN_LOCKFILES`, preserving the ban on
  `git add .`.
- **Best-effort observability hooks**: `on_rollback` and `on_publish_failed` run inside bounded
  timeouts; any error they raise is logged to stderr and reported in execution summary metadata,
  never replacing the causal release error (Pillar III.3 and III.4).

### Cross-Cutting `[hooks]` Configuration Upgrades

All additions stay additive and opt-in:

- **Command lists**: accept either `string` or `string[]` for any hook so multi-step commands run
  sequentially without shell-specific `&&` chaining.
- **Channel/track filters**: optional `when = "always" | "stable_only" | "prerelease_only"` and
  `channels = [...]` so hooks can target specific tracks (for example stable-only announcements).
- **Per-hook supervision**: optional `timeout_seconds` (overriding `[hooks] default_timeout`) and
  explicit `env` key-value pairs; every command executes with `root_dir` as its explicit working
  directory (Pillar IV.7).
- **Interpolation variables**: `{version}`, `{previous_version}`, `{tag}`, `{commit}`, `{channel}`,
  and `{package}` (when scoped to a package under [ADR-0017](0017-reopen-adr-0002-workspace-dependency-cascade-and-independent-releases.md)).

### Explicit Non-Goals

- No mutating hooks in `plan` or `doctor`; both stay read-only, with custom read-only diagnostics
  handled by [ADR-0015](0015-check-v1-capability-for-pluggable-doctor-and-preflight-guards.md) (`check.v1`).
- No `pre_commit` hook; it duplicates `post_bump` inside the same `MutationTransaction`.
- No forge release CRUD or package registry uploads in hooks; those belong in
  [ADR-0014](0014-forge-v1-capability-for-forge-release-operations.md) (`forge.v1`) and
  [ADR-0016](0016-publish-v1-capability-for-typed-registry-publishers.md) (`publish.v1`).

## Consequences

- Two-phase workflows, `git describe`-based builders, and promotion pipelines gain explicit,
  bounded extension points without forcing teams to write plugins for simple shell steps.
- Rollback and post-tag failure alerts become deterministic and never swallow the real failure.
- Existing `pre_bump`, `post_bump`, and `on_post_release` configurations keep working unchanged.
- Implementing the plugin events requires additive `cutver-pdk` DTOs, wire-contract fixtures
  (`tests/plugin_wire_contract.rs`), `cutver-core` API snapshot updates, and rule catalog entries
  for any new config keys (`tests/rule_suite_contract.rs`).

## Alternatives rejected

- **Adding a `pre_commit` hook** — overlaps with `post_bump` inside the exact same transaction
  boundary and adds configuration ambiguity.
- **Allowing `git add .` after `post_bump`** — violates Pillar II.1 and risks committing unrelated
  working-tree edits; explicit `stage_paths` keeps staging bounded.
- **Letting `on_rollback` or `on_publish_failed` fail the command with their own error** — hides
  the original rollback or publish failure and misleads operators recovering a release.

## Traceability

- Framework: [Pillar I.2](../../CONTRACT.md), [Pillar IV.7](../../CONTRACT.md), and
  [Pillar VI.3](../../CONTRACT.md)
- Related proposals: [ADR-0014](0014-forge-v1-capability-for-forge-release-operations.md),
  [ADR-0015](0015-check-v1-capability-for-pluggable-doctor-and-preflight-guards.md),
  [ADR-0016](0016-publish-v1-capability-for-typed-registry-publishers.md), and
  [ADR-0017](0017-reopen-adr-0002-workspace-dependency-cascade-and-independent-releases.md)
- Related pending decision: ADR-0012 (PR #520, custom prerelease channels and `release promote`)
- Existing hook runner: `crates/cutver-core/src/bump/exec/hooks.rs`
- Existing lifecycle DTOs: `crates/cutver-pdk/src/lifecycle.rs`
