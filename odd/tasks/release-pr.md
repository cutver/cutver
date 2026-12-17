# cutver-pr

Issue #505. The design is `docs/adr/0011-drive-release-prs-through-an-adapter-over-the-two-phase-contract.md`
(accepted); this document is the work plan and the place a worker is sent.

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
- **P3 — closed.** Verified (`crates/cutver-core/src/bump/exec/pipeline.rs:130`, `tests/release_bump_no_push.rs`):
  when `[release_notes]` is declared, `bump --defer-publish --no-push` enforces `notes::check_pending`
  before preflights and commits (zero CLI bypass). Under D2, Phase A seeds `.github/releases/<tag>.md`
  from `release plan --json`'s `notes` and commits it before running `bump --defer-publish --no-push`,
  preserving any human edits already present on the rolling release branch. Minor/major compatibility
  declarations (`NO-BREAKING-CHANGE:` / `BREAKING CHANGE:`) remain strictly enforced.
- **P4 — closed.** `run_publish` (`crates/cutver-core/src/bump/exec/publish.rs:162-198`) already validates
  manifests at `HEAD`, `--tag`, `--commit`, `[gates]`, and `[needs]` without assuming `bump` pushed the
  branch directly. Do not re-implement closing validation in the adapter.

## Tasks

- **T1 — done (`9776379`, #514)** — P1 (`cutver/cutver`): `--no-push` added to `cutver release bump` (allowed only with
  `--defer-publish`, refused closed otherwise), skipping `push_branch` and `[needs.push]` for the local
  cut while preserving `[git] require_branch`, `[preflight]`, `[hooks]`, `--json`, `--report`, and
  `cutver.toml`'s `[publish] push` for Phase B `release publish`. Verified by
  `tests/release_bump_no_push.rs` and documented in `docs/reference/cli.md`,
  `docs/reference/cli-groups.md`, and `docs/internals/machine-contract.md`.
- **T2 — done (`50e0b5f`, #515)** — P3 (`cutver/cutver`): verified and pinned the `[release_notes]` seeding flow (D2) and
  `NO-BREAKING-CHANGE` enforcement under `bump --defer-publish --no-push` in
  `tests/release_bump_no_push.rs` (5/5 tests, zero CLI bypass flags added).
- **T3 — done (`cutver/release-pr@085a46b`)** — Adapter Phase A (`cutver/release-pr`): `release plan --json` -> seed/preserve
  `.github/releases/<tag>.md` -> `release bump auto --defer-publish --no-push --json` -> push rolling
  branch (`cutver/release-<base>`) -> open/update Release PR with structured body.
- **T4 — done (`cutver/release-pr@085a46b`)** — Adapter Phase B (`cutver/release-pr`): detect merged Release PR on `main`, resolve
  `<TAG>` and `<MERGE_SHA>`, pass notes via committed file or temp file outside repo (`--json` forbids
  `--notes-file -`), and invoke `cutver release publish --tag <TAG> --commit <MERGE_SHA> --notes-file <PATH> --json`.
- **T5 — done (`cutver/sandbox#1`, `v1.2.0`)** — End-to-end proof in `cutver/sandbox`: automated canary workflow demonstrating push -> Release PR
  opened (`v1.1.1`, run `50044188077`) -> human note edit preserved across second commit escalating the
  same PR to `v1.2.0` (run `50046416483`) -> merge -> `v1.2.0` tag and GitHub Release published cleanly
  via `cutver/setup@v1` (`v2.2.0`) and `cutver/release-pr@v1` (`v1.0.1`, run `50047034363`). Closed #505.
- **T6 — done (`cac7ad7`, #516)** — Documentation: added `docs/integrations/release-pr-workflow.md` (with `bash`-verified
  transcripts and comparison against the direct `workflow_dispatch` workflow), linked from `README.md` and
  `docs/integrations/github-actions.md`, and moved ADR-0011 from *proposed* to *accepted*.

## Decisions (resolved by owner)

- **D1 — decided (`cutver/release-pr`):** Dedicated repository `cutver/release-pr` consuming `cutver/setup` + `--json` (the legacy `cutver/release` action is deprecated).
- **D2 — decided (Phase A seeding, zero CLI bypass):** When `[release_notes]` is configured, Phase A seeds `.github/releases/<tag>.md` from `plan.notes` (preserving existing human edits on the rolling branch) and commits it before `bump --defer-publish --no-push`.
- **D3 — decided (single rolling branch):** One rolling branch per target track (`cutver/release-<base>`, or `cutver/release-<base>-<channel>` for prereleases) so the open PR URL and review discussion survive patch -> minor/major escalations.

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
- **L4** (progress, 2026-12-17) — T1 (`9776379`, #514) and T2 (`50e0b5f`, #515) landed in `cutver/cutver`
  without moving `cutver-core`'s API; T3+T4 shipped in `cutver/release-pr@085a46b` (Node 24 zero-dependency
  Action, locally E2E-tested against `cutver` binary); T6 docs + ADR-0011 acceptance landed in #516
  (`cac7ad7`); `cutver-mcp` `no_push` parity landed in #517 (`465bd10`) and shipped in `cutver v2.2.0`
  (`2331e33`). T5 passed live in `cutver/sandbox` (`cutver/sandbox#1` -> `v1.2.0`) against `cutver/release-pr@v1`
  (`v1.0.1`, then `v1.0.2` adding `changelog latest` markdown rendering and auto-`--resume`). Issue #505 closed.
