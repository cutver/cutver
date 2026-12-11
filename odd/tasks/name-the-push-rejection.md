# Name the push rejection

S6 of `odd/tasks/ecosystem-gates.md`, re-scoped by the owner after the map proved the gate as
originally written names a capability git does not have. Issue: **#490**.

## Specs

- **S1** — The owner's decision, verbatim: "Reencuadrar S6: capturar el stderr del push".
- **S2** — The gate this replaces, verbatim from `odd/tasks/ecosystem-gates.md`: "**S6** — The closing
  phase refuses to start unless the floating major tag can move: the force push is probed before the
  bump writes anything, the way `[needs.publish]` already refuses a missing token."
- **S3** — Why S2 could not be built, and those three facts are the reason this document exists:
  `git push --dry-run` does not send ref updates, so the server never issues a verdict; cutver's own
  push `dry_run` is local-only and returns without executing
  (`crates/cutver-core/src/git/ops.rs:211-214`); `ls-remote` establishes existence and target, never
  acceptance of a non-fast-forward update (`crates/cutver-core/src/git/tags.rs:29-33`); and an API
  probe is barred by `CONTRACT.md:296-297` ("The core grows no HTTP client and no provider SDK").
- **S4** — The defect the re-scope actually fixes, verbatim from issue #490: the run failed with
  "`! [remote rejected] v1 -> v1 (failed)` and no policy message", and "the mechanism of that first
  failure is still unnamed".
- **S5** — The mechanism, verbatim from the exploration: `run_push` uses `Command::status()`
  (`crates/cutver-core/src/git/ops.rs:219-221`), so it inherits stderr and **captures nothing**; the
  detail it reports is ``"`{command}` exited with {status}"`` (`ops.rs:229`). The `ls-remote` path
  captures and quotes stderr (`git/tags.rs:68-77`), so the precedent for the fix already exists in
  this module.
- **S6** — Nothing in the repository records why the server refused the update: greps for
  `remote rejected`, `tag ruleset`, `non_fast_forward`, `immutable` and `#490` across `odd/`, `docs/`
  and `.github/` return only the issue text itself.

## Tasks

- **T1** — Capture the push's stderr and carry it into the failure detail, so the server's own words
  reach the error. Same shape as `git/tags.rs`. Where: `crates/cutver-core/src/git/ops.rs`,
  `crates/cutver-core/src/git/types.rs`.
- **T2** — Prove it: a test that a push failing with a given stderr surfaces that text, and that a
  passing push's captured output stays out of the success path. Where:
  `crates/cutver-core/src/git/tests.rs`.
- **T3** — Reconcile every pin that asserts the old detail text, without weakening any of them. Where:
  `tests/publish_json.rs` and whatever T2's run reports as red.
- **T4** — Record the surface in the pipeline documentation if the failure text is described there.
  Where: `docs/internals/pipeline.md`.

## Log

- **L1** (verbatim, the authorizing request) — "dale, y de paso el 490", then the owner's selection:
  "Reencuadrar S6: capturar el stderr del push".
- **L2** (evidence) — Repository map before writing: `needs::unmet`
  (`crates/cutver-core/src/bump/exec/needs.rs:158`) is the preflight S6 said to mirror; `finalize`
  (`crates/cutver-core/src/bump/exec/publish.rs:248-283`) is the closing phase's ordering authority;
  the only undo machinery is `MutationTransaction`, which ends at the commit
  (`crates/cutver-core/src/bump/exec/pipeline.rs:196-198`).
- **L3** (decision, supersedes S2) — S6 as a probe is withdrawn. It cannot be implemented without a
  server round trip, and the probe predicate is the very unknown it would need to test. What replaces
  it makes the unknown discoverable on the next failure instead of speculating about it now.
- **L4** (decision) — Push stderr goes into the existing `PushRef.detail`, not a new error variant and
  not a new field on the machine envelope: the shape stays additive, and `schemaVersion` does not move.
- **L5** (residual) — The rejection cause is still unnamed and this document does not name it. Naming
  it needs `admin:org` on the organisation's rulesets, which is the owner's credential, not this
  repository's code. S7 (`odd/tasks/ecosystem-gates.md`) stays blocked on it: its unit boundary depends
  on which phase failed and why.
