# cutver-pr

Issue #505. The design is `docs/adr/0011-drive-release-prs-through-an-adapter-over-the-two-phase-contract.md`
(proposed); this document is the work plan and the place a worker is sent.

Sequenced immediately after `cutver-mcp` (`odd/tasks/mcp-server.md`, #324) so both adapters build on the
same hardened `schemaVersion: 1` machine contract and non-inheriting `--json` stdio guarantee.

## Specs

- **S1** — Forge-agnostic core (CONTRACT.md Pillar VII.1): `cutver` and `cutver-core` gain zero HTTP
  clients, zero GitHub SDKs, and zero pull-request subcommands. All PR creation, labeling, update, and
  merge-detection logic lives in the external channel adapter.
- **S2** — Local deferred cut: `cutver release bump --defer-publish --no-push` creates the release commit
  locally while still running `[preflight]`, `[hooks]`, `[git] require_branch`, `[git] require_clean_tree`,
  and emitting `--json` / `--report`, then stops before pushing any branch or tag. Passing `--no-push`
  without `--defer-publish` fails closed with a typed CLI/validation error (a tag created without pushing
  is a different semantic and must not be conflated).
- **S3** — Read-only planning drives the PR decision: Phase A runs `cutver release plan --json` first. When
  no releasable commits exist, Phase A exits cleanly without touching branches or PRs.
- **S4** — Idempotent single Release PR: Phase A maintains at most one open Release PR per release track
  (branch `cutver/release-<channel-or-main>`), updating manifest/changelog changes as new commits arrive on
  `main` without clobbering human edits to `.github/releases/<tag>.md`.
- **S5** — Notes & compatibility interplay: when `[release_notes]` is configured or a minor/major bump needs
  a compatibility declaration, the adapter surfaces the exact blocker in the PR body (or seeds a draft
  notes file on the release branch) rather than failing silently.
- **S6** — Closing phase reuses `cutver release publish` verbatim: on Release PR merge into `main`, Phase B
  runs `cutver release publish --tag <TAG> --commit <MERGE_SHA> --notes-file -`, preserving `[gates]`,
  `[needs.publish]`, closing-phase attestations, and `--resume` (#495) with zero duplicated logic.
- **S7** — Clean channel separation: the GitHub Action adapter installs `cutver` via `cutver/setup`, drives
  `--json` / `--report`, and never scrapes human terminal prose.
- **S8** — Each prerequisite below lands as its own commit and pull request (`CONTRACT.md` IV.4), with
  tests and docs alongside, before the adapter ships.

## Prerequisites, verified at `b0f9002`

- **P1 — closed.** `cutver release bump --defer-publish --no-push` creates the release commit locally
  without pushing any branch or tag and fails closed when `--no-push` is passed without `--defer-publish`
  (`src/cli/args/release.rs`, `src/cli/runner/dispatch.rs`, `tests/release_bump_no_push.rs`). Handled in
  the CLI dispatch layer by overriding `config.publish.push = false` for the invocation only, leaving
  `cutver-core`'s public API (`api-signatures.txt`) and `cutver.toml` untouched.
- **P2 — closed (`61de783`, #507).** Non-inheriting stdout in `--json` mode (`odd/tasks/mcp-server.md`
  P2/S7): chatty hooks or preflight steps route stdout to stderr and cannot corrupt `--json`.
- **P3 — verify before Phase A implementation.** `[release_notes]` preflight inside `cutver release bump`:
  confirm how `bump --defer-publish --no-push` behaves when `.github/releases/<tag>.md` does not exist yet
  during PR creation vs after the reviewer commits it on the PR branch.
- **P4 — closed.** `run_publish` (`crates/cutver-core/src/bump/exec/publish.rs:162-198`) already validates
  manifests at `HEAD`, `--tag`, `--commit`, `[gates]`, and `[needs]` without assuming `bump` pushed the
  branch directly. Do not re-implement closing validation in the adapter.

## Tasks

- **T1 — done** — P1 (`cutver/cutver`): `--no-push` added to `cutver release bump` (allowed only with
  `--defer-publish`, refused closed otherwise), skipping `push_branch` and `[needs.push]` for the local
  cut while preserving `[git] require_branch`, `[preflight]`, `[hooks]`, `--json`, `--report`, and
  `cutver.toml`'s `[publish] push` for Phase B `release publish`. Verified by
  `tests/release_bump_no_push.rs` and documented in `docs/reference/cli.md`,
  `docs/reference/cli-groups.md`, and `docs/internals/machine-contract.md`.
- **T2 — next** — P3 (`cutver/cutver`): verify and document the `[release_notes]` + `NO-BREAKING-CHANGE` contract
  for PR-drafted releases; add any minimal opt-in or seeding rule decided under D2 with focused tests.
- **T3** — Adapter Phase A (`cutver-pr` Action / driver): `release plan --json` -> `release bump auto
  --defer-publish --no-push --json` -> push release branch -> open/update Release PR with structured body
  (version delta, `manifests[]`, `notes`, `needs`, `blockers`) while preserving human edits to
  `.github/releases/<tag>.md`.
- **T4** — Adapter Phase B (`cutver-pr` Action / driver): detect merged Release PR on `main`, resolve
  `<TAG>` and `<MERGE_SHA>`, wait for/verify `[gates]` if configured, and invoke `cutver release publish
  --tag <TAG> --commit <MERGE_SHA> --notes-file -`.
- **T5** — End-to-end proof in `cutver/sandbox`: automated canary workflow demonstrating push -> Release PR
  opened -> second commit updates PR without overwriting edited notes -> merge -> `vX.Y.Z` tag and release
  published cleanly.
- **T6** — Documentation: add `docs/integrations/release-pr-workflow.md` (with `bash`-verified transcripts
  and comparison against the direct `workflow_dispatch` workflow), link from `README.md`, and move
  ADR-0011 from *proposed* to *accepted*.

## Open decisions for the owner

- **D1** — Adapter home: host the GitHub Action in the existing `cutver/release` repository (v2 mode or
  sibling entrypoint) or in a dedicated `cutver/release-pr` repository.
- **D2** — `[release_notes]` on first PR open: should Phase A seed `.github/releases/<tag>.md` from
  `plan.notes` before running `bump --defer-publish --no-push`, or should `bump` accept a flag/mode that
  defers the notes check until `release publish`?
- **D3** — Branch strategy: single rolling branch (`cutver/release-main`, updated in place like
  `release-please`) or versioned branch (`cutver/release-v2.2.0`, renamed when level escalates from patch
  to minor). Recommendation: single rolling branch per target branch so open PR URL and review comments
  survive version-level escalations.

## Log

- **L1** (owner, 2026-12-16) — "me hace sentido, prepara todo para trabajar cutver-mcp y cutver-pr
  consecutivamente". Confirmed sequence: finish `cutver-mcp` (#324, T2-T9) first, then execute `cutver-pr`
  (#505, T1-T6).
- **L2** (measurement at `b0f9002`) — verified `crates/cutver-core/src/bump/exec/publish.rs:162-198,251-252,310`
  and `src/cli/args/release.rs:17-42`: `run_publish` already supports merged release commits (P4 closed),
  while `bump --defer-publish` unconditionally pushes the branch when `[publish] push = true` (P1 open).
- **L3** (issue & design) — opened #505 and recorded `docs/adr/0011-drive-release-prs-through-an-adapter-over-the-two-phase-contract.md`
  (proposed). Note #501 (`Publish dry-run` vs `cutver-core` snapshot gate) will be hit on T1 if still open,
  because `--no-push` touches `BumpRequest` in `cutver-core`.
