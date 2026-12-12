# Closing phase completion

S7/T7 of `odd/tasks/ecosystem-gates.md`, and the second of the two things the owner sequenced before
`cutver-mcp` (#324). Issue #490: a release that dies inside its closing phase cannot be finished.

## Specs

- **S1** — (verbatim, `ecosystem-gates.md`) "The closing phase (release tag, floating tag, `[publish]`
  commands, release object, assets, promotion) completes as one unit or not at all. A failure inside it
  leaves a state that can be finished, not one that must be published in pieces."
- **S2** — Every `[publish] commands` entry that exits `0` is attested by the closing phase itself, as
  gate `publish-{index}` for the release commit, written **before** the next command starts. The writer
  is the run, not a human: today nothing in the product writes one, which is why `--resume` demands an
  attestation no run can produce (`crates/cutver-core/src/bump/exec/publish/resume.rs:122-160`).
- **S3** — A successful `on_post_release` dispatch is attested as `post-release` for the release commit.
  That is the only release-object evidence the binary can produce: the draft object is created by the
  plugin, and nothing can query it from here.
- **S4** — `--resume` runs from the first unattested publish command, and says so: the line names the
  command it is about to run and that it was not attested. It reads the attested prefix as steps it
  must not repeat, never as an authorization to skip the rest.
- **S5** — Resume refuses a non-contiguous prefix. `publish-1` and `publish-3` without `publish-2` is
  this program's own bookkeeping defect, not a state a release is resumed from, and it is named as
  such rather than executed.
- **S6** — `--resume` dispatches `on_post_release` when `post-release` is unattested and every publish
  command is attested (`crates/cutver-core/src/bump/exec/publish/post_release.rs:29-41` skips it today,
  so CI's asset upload finds no draft release: `.github/workflows/release.yml:644`).
- **S7** — Nothing that already refuses may start allowing: `--resume` without `--commit`, a release
  tag that points somewhere other than the commit, and a plain `cutver release publish` on a tag
  collision all keep refusing exactly as they do today.
- **S8** — `docs/internals/release-resume.md` states the contract this lands: an attestation records
  that a step completed and is the repair handle for the one that did not; the manual path the page
  promises today is the one `publish/validate.rs:76-80` blocks.
- **S9** — Test-first, one RED test per numbered behaviour in S2-S6, each asserting the observable
  effect (the attestation file's presence or absence, the command actually re-run, the dispatch line in
  the output), through the public interface. Plus one test per existing behaviour S7 names, asserting
  it still refuses.

## Where the code is (map, verified with `path:line`)

- `crates/cutver-core/src/bump/exec/publish.rs:248` `finalize()` sequences the six writes:
  `create_tag` (:262), `push_branch` (:263-265, `Phase::Inline` only), `push_release_tag` (:266),
  `handle_floating_tag` (:267), `commands::run` (:268), `post_release::dispatch` (:269). No rollback
  between them.
- `crates/cutver-core/src/bump/exec/publish/commands.rs:13` is the only place a command runs, and the
  only honest place to attest one.
- `crates/cutver-core/src/config/gates/store.rs:149` `record()` is the one writer of attestations;
  `src/cli/runner/gate/attest.rs:49` is its only caller today.
- `crates/cutver-core/src/bump/exec/publish/resume.rs:59-62` `require_evidence` =
  `require_release_tag` (:66-84) + `require_publish_commands` (:122-160, `command_gate` :162-167).
- `crates/cutver-core/src/bump/exec/publish/validate.rs:76-80` branches resume vs `check_tag_collisions`.
- `crates/cutver-core/src/bump/exec/publish/post_release.rs:29-41` skips the dispatch on
  `Phase::Resuming` and reports `left_alone`.
- Existing coverage: `tests/release_deferred_publish.rs` (:1275 resume contract, :1292 `attest_step`
  helper, :1584 refuses unattested command, :1652 the crate-publish residual, :1832/:1898 resume
  dispatches no `on_post_release`). **Two of those pin the behaviour S4 and S6 change**: they are
  rewritten to the new contract, and the rewrite has to keep the property they were protecting — a
  publish step is never repeated silently.

## Design notes

**Why resume runs the first unattested command instead of refusing.** Today's refusal is a dead end:
a command that genuinely failed can never be attested honestly, and plain `cutver release publish`
cannot be used because the release tag exists (`validate.rs:79`). The owner's rule is that nothing is
published unless everything is correct, so the safe direction is: resume names the step, runs it, and
stops at the first failure — an explicit human invocation, never a silent skip, never an automatic
retry of an earlier step. `cargo publish` fails loudly if the crate is already on the registry, so the
worst case of re-running a succeeded-but-unattested command is a refusal to continue, not a duplicate.

**Why the attestation is the repair handle.** `cutver gate attest publish-2 --commit <sha>` already
exists for a human who verified a step landed outside the run. With S2, the same gate name becomes the
record the run writes itself, so the two meanings cannot diverge.

**CI's asset upload and package promotion stay outside this unit.** `.github/workflows/release.yml`
(`:644` upload, `:704` promote) cannot be resumed by the binary; this document says so and the
internals page repeats it, rather than promising a completeness the binary cannot deliver.

## Tasks

- **T1** — S9's RED tests first: the failing-command case leaves `publish-1` and no `publish-2`; resume
  completes from the gap; `post-release` dispatch on resume; the non-contiguous prefix; and the three
  refusals of S7 that must survive.
- **T2** — S2/S3: the writer, in `commands.rs` and after `post_release::dispatch`.
- **T3** — S4/S5/S6: the resume path and the dispatch decision.
- **T4** — S8: `docs/internals/release-resume.md`, and `docs/internals/pipeline.md` if it repeats the
  old contract.
- **T5** — Verification: `scripts/check.sh`, plus independent verification — this changes release
  semantics, so `Risk: item 5` applies.

## Log

- **L1** (owner, verbatim) — "tenemos 2 cosas pendiente antes de ir a el mcp"
- **L2** (owner, decision) — "S1 primero (gate de firmas), luego S7". S1 is landed (#493).
- **L3** (owner, decision) — on what "completes as one unit" should mean: **"Dime como conviene más"**,
  i.e. the shape is delegated. Chosen: attest-as-you-go (S2-S7), rejected alternatives were
  "withdraw `--resume`" (leaves the `v1.0.1` half-cut state unfinishable, contradicting S1) and
  "preflight only" (cannot cover the release object or the assets, which live in CI).
- **L4** (map, verified by a read-only explorer) — the six writes, the missing writer, the skipped
  dispatch and the blocked escape hatch, each with `path:line` in "Where the code is" above.

## Follow-ups

Opened by the independent verification of this unit. Neither is in scope here: both are decisions
about the product's shape rather than repairs to the contract this task lands.

- **F1 — the gates directory is written, not committed, and nothing says so yet.** Two halves:
  - `cutver init` (and the release documentation) should scaffold a `.gitignore` entry for `[gates]
    dir`. The clean-tree exemption covers untracked evidence only (`is_untracked(line) &&
    is_declared(..)`, `crates/cutver-core/src/git/status.rs:82`), so a checkout that commits
    `.cutver/attestations/` has the next run rewrite a tracked file, and the release after that
    refuses on ` M`. `cutver init` scaffolds no `.gitignore` at all today (`src/cli/runner/init.rs`),
    so this is a decision about scaffolding one, including what it means for a project that wants to
    keep attestations in history — not a line of code under this task. The rule is documented
    meanwhile in `docs/internals/release-resume.md`.
  - Whether a declared *evidence* directory may be exempt from modified-but-tracked detection, while a
    declared *input* like `--notes-file` may not. One rule answers both today and must keep doing so
    until something says otherwise: an edited notes file is a change in the tree the tag would carry,
    and an attestation the run itself rewrote is not. Widening `undeclared_changes` is not the fix;
    deciding the distinction is.
- **F2 — one `post-release` record covers every `on_post_release` plugin.** The dispatch is attested
  once, after all of them returned, so with two plugins where the second fails a resume re-dispatches
  the first — arbitrary code that already ran, which is what the S6 rule exists to prevent. Per-plugin
  records (a `post-release-<plugin>` gate, read as a prefix the way `publish-<n>` is) would close it.
  Until then the limit is documented in `docs/internals/release-resume.md`, and the repair is to attest
  the dispatch by hand (`cutver gate attest post-release --commit <sha> --conclusion success`).

- **L5** (verification, round one) — an independent read-only verifier confirmed S2-S7 by probe, not
  by reading my summary: the attestation names the release commit and a failing entry leaves none, an
  attested entry is never re-run, a hole in the prefix refuses with nothing written, a dispatch happens
  only when the channel attests no `post-release`, and a damaged or foreign-commit attestation reads as
  unattested. It also found four things. **D1 (blocker)**: the inline `release bump` path wrote the
  record and its clean-tree guard did not declare the directory, so the next release refused on
  `?? .cutver/` — fixed by giving the bump path the same `gates::declared_input` the publish path uses,
  not a second spelling of the path. **D2**: `publish_commands_run` counted the declaration, not what
  ran. **D3**: `--resume --dry-run` did not name the entry the real resume would run. **D4**:
  `--resume` without `--commit` panicked in a debug build, so the test that pinned that refusal was
  passing on a panic.
- **L6** (verification, round two, and a defect it took two passes to kill) — the fixes for D1, D3 and
  D4 held and were confirmed by probe; D2 did not. The first fix derived the count from
  `resume_from.map_or(0, |from| from - 1)`, and `resume_from` is `None` both when this was not a resume
  and when a resume found every entry attested — so a resume that ran nothing reported the whole
  declaration. My own read of that diff found it before the worker's tests did, the second verifier
  reproduced it, and the fix moved the tally to the only place that knows it: the step that spawns the
  child (`Ran.executed` → `PublishSummary.commands_ran`). Arithmetic across module boundaries produced
  this bug twice; a value the code already holds cannot drift again.
- **L7** (slice record) — 1,715 authored changed lines over two commits (`baab580` the spec,
  `7ec3336` the work), past the 400-line target. One unit because the contract does not split: the
  writer, the reader, the resume decision and the docs describe one behaviour, and any subset leaves a
  release flow that either writes evidence nothing reads or reads evidence nothing writes. It ships as
  one pull request against `main`; the seams are `publish/resume.rs` (writer, prefix reader, gap
  refusal), `publish/commands.rs` + `post_release.rs` (the two decision points), `src/cli/runner` +
  `src/cli/ci` (what a human and a machine read) and `tests/release_deferred_publish.rs` (the proofs,
  51 tests).

- **L8** (CI, 2026-12-12, and the engine version this costs) — the pull request went red on all seven
  test legs and on `Publish dry-run`, one cause with two faces. The branch was cut from `main` before
  #493 landed, so it carried no snapshot and the public surface moved freely while the version stood
  still; rebased onto `main`, the gate said exactly that, naming `bump::types => pub enum Error`. And
  `Publish dry-run` packages the CLI and resolves `cutver-core` from the registry, where 0.5.0 has
  neither the new error variants nor the new summary fields. Both are the architecture working: the
  engine is published separately (ADR-0007), so an engine surface change has to publish before the CLI
  can. `cutver-core` therefore moves **0.5.0 → 0.6.0** here — a minor on a 0.x crate, which is where the
  enum rename belongs — the snapshot is refreshed at the new version, and the root declaration follows.
  The precedent is the same one that made 0.4.0 and 0.5.0 land within an hour, and it is the cost S1
  exists to make visible at the commit instead of at the release.

- **L9** (an intermittent gate failure, named as one) — one `scripts/check.sh` run stopped at `test
  (plugins feature)`; the same suite passed on its own (`cargo test --locked --workspace --features
  plugins`, no failure lines) and the gate passed on the rerun of the same tree (`PASS, 10 passed, 0
  failed, 1 not run here`). The failing run's log did not survive, because I piped the gate through
  `tail -25` and threw away the test output before reading it — a method error worth recording next to
  the result. The difference between that run and the standalone suite is the environment `check.sh`
  injects (`GITHUB_ACTIONS=true`, `GITHUB_OUTPUT`, `GITHUB_STEP_SUMMARY`, `CARGO_PROFILE_DEV_DEBUG=0`),
  and this repository already knows a failure of that shape (`odd/tasks/env-grant-test-race.md`: a
  suite that fails one run in N teaches re-running instead of reading). Not closed here, and not
  called transient: the next run that fails keeps its full log, and the test gets named.
