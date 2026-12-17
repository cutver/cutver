# ADR-0011: Drive Release PRs through a forge adapter (`cutver-pr`) over the two-phase contract

**Status**: accepted
**Date**: 2026-12-16
**Owner**: repository maintainer
**Review date**: 2027-06-16
**Issue**: #505

## Context

Teams evaluating `cutver` often run protected default branches where direct bot pushes are disallowed or
undesired. Instead of dispatching a manual release workflow, they expect a **Release PR** that opens or
updates on every push to `main`, lets reviewers inspect manifest diffs and edit release notes in place,
and publishes the release when merged.

Four facts constrain the design, each verified against this tree at `b0f9002`:

- **The core must stay forge-agnostic.** `CONTRACT.md` Pillar VII.1 forbids HTTP clients, provider SDKs,
  and GitHub-specific workflows inside `cutver` and `cutver-core` ("GitHub is a channel and never an
  identity").
- **The closing phase already works on a merged Release PR.** `run_publish`
  (`crates/cutver-core/src/bump/exec/publish.rs:162-198`) validates that manifests at `HEAD` match
  `--tag`, checks `--commit`, enforces `[gates]` and `[needs.publish]`/`[needs.push]`, creates and pushes
  the tag and floating major tag, runs `[publish].commands`, and dispatches `on_post_release`. Nothing in
  `run_publish` requires the commit to have been pushed directly by `bump`.
- **The planning surface already carries the PR body inputs.** `cutver release plan --json` emits
  `current_version`, `next_version`, `tag`, `commit_message`, `manifests[]`, `notes`, `gates`, `needs`,
  and `blockers` with `read_only: true` (`docs/internals/machine-contract.md`).
- **The one real gap is local-only deferred cutting.** `cutver release bump --defer-publish`
  unconditionally calls `push_branch` whenever `[publish] push = true`
  (`crates/cutver-core/src/bump/exec/publish.rs:251-252,310`) and enforces `[git] require_branch`
  (`src/cli/args/release.rs:17-42`). A Release-PR driver therefore cannot prepare a release commit on a
  local checkout of `main` without pushing directly to `main`, nor can it run on a `cutver/release-*`
  branch without disabling `[git] require_branch`.

## Decision

**`cutver-pr` is a thin forge adapter outside the Rust core that drives the installed `cutver` binary
through its `schemaVersion: 1` machine contract and two-phase release lifecycle.**

1. **One surgical primitive in the CLI, zero forge knowledge in core.** `cutver release bump` gains an
   explicit `--no-push` flag valid with `--defer-publish`: it runs `[preflight]`, `[hooks]`, manifest
   rewrites, changelog updates, and creates the release commit locally while still enforcing
   `[git] require_branch`, then stops before `push_branch`. `cutver-core` gains no HTTP client, no PR
   concept, and no GitHub dependency.
2. **Phase A (PR preparation on push to `main`).** The adapter runs `cutver release plan --json`. When a
   releasable bump exists, it runs `cutver release bump auto --defer-publish --no-push --json` on `main`,
   pushes the resulting commit to one rolling branch per target track (`cutver/release-<base>`, or
   `cutver/release-<base>-<channel>` for prereleases), and opens or updates one Release PR whose body
   renders the plan's `manifests[]`, `notes`, `needs`, and `blockers`.
3. **Human review and optional note editing live inside the PR.** Reviewers may edit `.github/releases/<tag>.md`
   or commit a `NO-BREAKING-CHANGE:` declaration directly on the release branch before merging. When
   `[release_notes]` is enabled, the adapter seeds or preserves `.github/releases/<tag>.md` inside the PR
   so the notes gate passes without a separate pre-release PR.
4. **Phase B (closing phase on PR merge).** When the Release PR merges into `main`, the adapter detects
   the merged release commit, waits for required `[gates]` (e.g. build + smoke attestations), and runs
   `cutver release publish --tag <TAG> --commit <MERGE_SHA> --notes-file <PATH> --json` (passing a file
   path rather than `-`, since `--json` mode forbids stdin notes to protect protocol stdio). Every
   existing guarantee — `[needs.publish]`, `[gates]`, closing-phase attestations, and `--resume` (#495) —
   applies unchanged.
5. **Channel separation.** The GitHub implementation lives as a thin GitHub Action adapter in the
   dedicated `cutver/release-pr` repository (the legacy `cutver/release` action remains deprecated),
   consuming the binary installed by `cutver/setup`. Future GitLab or Forgejo MR adapters consume the
   exact same CLI contract.

## Consequences

- `cutver` core stays small and forge-independent; only one additive flag (`--no-push` on
  `release bump`, handled in the CLI dispatch layer by overriding `config.publish.push = false` for that
  invocation, leaving `cutver-core`'s public API and `cutver.toml` untouched) enters this repository.
- Both `cutver-mcp` (#324) and `cutver-pr` (#505) sit on the same `schemaVersion: 1` JSON contract and
  non-inheriting `--json` stdio guarantee (`odd/tasks/mcp-server.md` T2), so sequencing `cutver-pr`
  directly after `cutver-mcp` avoids duplicating contract work.
- Repositories using `cutver-pr` do not need a ruleset-bypassing GitHub App token on `main` for the bump
  phase; only the tag push in Phase B needs tag-write permission (or a bot token if tags are protected).
- Re-running Phase A after new commits land on `main` must preserve human edits on the release branch
  (e.g. `.github/releases/<tag>.md`) instead of silently overwriting them with a force-push.

## Alternatives rejected

- **`cutver pr` subcommand or GitHub API client inside `cutver-core`** — violates Pillar VII.1, drags
  HTTP/TLS and forge auth into the lean binary, and couples releases to GitHub.
- **Implementing Release PRs as a `lifecycle.v1` WASM plugin** — `lifecycle.v1` executes inside an
  already-decided release transaction; a PR workflow decides *whether* to open or update a PR before any
  tag exists and must react to a separate PR-merge webhook event.
- **Disabling `[publish] push = true` globally in `cutver.toml`** — breaks `cutver release publish`
  (which reads `[publish] push` to push the tag and floating major tag) and turns a per-invocation choice
  into a permanent config mutation.
