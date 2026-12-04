# #346 — what remains before 1.0 freezes the contract

The handoff for issue #346 ("v1.0.0: freeze the contract, and prove every promise before it ships"), measured on
`main` at `8b1046f` (2026-12-04). The issue is open and carries four blocks: two are closed, one is partial on work
that is already planned, and one is out of this repository. Read this before opening any of the four.

Every `path:line` below was read on that tree at that commit. Where a number came from a document rather than from the
tree, `## Log` says so, and says which numbers the tree corrected.

## Block 1 — the machine contract is frozen: CLOSED

`tests/schema_compat.rs` (10 tests) pins nine key sets, one constant per surface, and asserts `emitted ⊇ pinned`, so a
key that disappears or is renamed fails the suite: `:38` `plan`, `:63` `bump` and `--report`, `:83` `publish`, `:101`
`attest`, `:111` `init`, `:120` `doctor`, `:129` `plugin list`, `:136,139` the error envelope and its body.
`tests/changelog_context_docs.rs` is the other half — every key a consumer reads is named on the page that owns it —
and its header records why: 17 of the 37 keys of `changelog latest --json` were emitted, pinned and documented nowhere.

The read-side `schemaVersion` refusal is **closed by decision, not code**, and the decision is the right one to record:
the reader is total on purpose, so a version it does not know still reads as the shape the file holds, because refusing
it would disable a gate that had already vouched for the commit
(`crates/cutver-core/src/config/gates/store.rs:3`, `docs/internals/machine-contract-release-tail.md:107`, and
`odd/tasks/gate-attestation-gaps.md:28-37` states what a change of mind would cost). Nothing remains.

## Block 2 — compatibility is promised (#272): CLOSED

`tests/config_deprecations.rs:1` opens with "v1.0 block 2 of #346" and owns the channel that reaches a reader: the
sentence, the `::warning::` annotation and the exit code that does not move. `tests/deprecation_report.rs` owns the
half a machine reads — the same sentence as data in `doctor --json`, and the two surfaces the contract names as
migration warnings — over one table of deprecated spellings
(`crates/cutver-core/src/config/deprecations.rs`). Merged as `256a9e8` (PR #348);
`odd/tasks/v1-block-2-deprecation-channel.md` holds the record. Nothing remains.

## Block 3 — the transaction is complete: PARTIAL

Phases 1-5 landed: the chain #391-#396 (`--channel` with promotion, and `publish --resume`) and #398 (the phase-5
debts), recorded at `odd/tasks/prerelease-channel-and-resume.md:3,235` and `odd/tasks/phase5-debt-payment.md:3`.
Phase 6 is the remainder, and it is two open gaps of #326:

- **Gap 9 — the repository root is ambient. OPEN, and it is the next task.** No `--root` exists anywhere in `src/`
  (`grep -rn '"root"\|--root' src/` returns nothing), and `crates/cutver-core/src/config/discovery.rs:15,105` resolve
  every root against `std::env::current_dir()`. What remains is the flag and its plumbing, and nothing in it is
  undecided.
- **Gap 8 — no declared per-phase needs. OPEN, and it is still a decision.** Nothing declares what a phase needs; every
  `require` in the tree is a release gate (`crates/cutver-core/src/config/gates/table.rs:21`), which is a different
  concept. `odd/tasks/phase5-debt-payment.md:197` records it as a decision rather than a mechanism, so code written
  before that answer exists is the wrong order. The task below is the other gap, and it is the only one ready.

## Block 4 — the plugin surface is declared: PARTIAL, and out of this repository

`tests/plugin_wire_contract.rs` pins the envelope's four keys and refuses an answer that declares another protocol
(`:124`, `:150`); `crates/cutver-pdk/src/invocation.rs:11` is `PROTOCOL_VERSION = "1"`, and
`crates/cutver-pdk/Cargo.toml:3` its own `0.2.0`. What remains is a guide stating the compatibility rules — what breaks,
and in which release it is allowed to break — and it belongs where the plugins live, because that repository ships on
its own cycle. Nothing in this repository is left.

## The dependency, and why it gates the freeze

Gaps 8 and 9 are phase 6 of #326 (`odd/tasks/release-channel-dogfooding.md:7`), and phase 6 is the declared
feature-freeze trigger. The release notes already put it that way: the transaction is "complete through phase 4; those
two are the freeze's third block" (`.github/releases/v0.21.0.md:91-93`). So 1.0 cannot freeze the contract while a
program still has to `cd` into the repository it drives, and while a phase cannot declare what it needs. Gap 9 is the
half that needs no decision.

## The next task — `--root <PATH>`

One global flag, and no behaviour change when it is absent: the invocation resolves the repository root from the flag
instead of the process working directory, and everything that reads `cutver.toml`, the manifests or `.git` follows.

| File | What changes |
| :--- | :--- |
| `src/cli/args/commands.rs` | the flag, in the global block that already holds `--config`, `--ci` and `--verbose` (`:10-22`) |
| `src/cli/runner/*` | each runner takes the resolved root instead of asking the process where it is |
| `crates/cutver-core/src/config/discovery.rs` | `discover` (`:100`) accepts the root it was given instead of resolving one from the cwd (`:15`, `:105`) |
| `docs/reference/cli.md` | one row under `## Global Options` (`:31`), and one worked example that runs from elsewhere |

Two checks carry it. `tests/cli_reference_parity.rs` derives the flag surface from the clap tree and from
`docs/reference/**`, so a flag with no reference row fails the suite for free — and it cannot tell you the flag works.
The new test that can runs the binary with `--root <tmp>` from a working directory that holds no `cutver.toml`, and
asserts the command succeeds against the repository the flag names: the shape `tests/e2e_*` already uses for *No
inherited ambient state* (`CONTRACT.md`, Pillar IV.7).

## The five documentation debts this change closes

1. `CONTRACT.md` cited `tests/freeze_scope_list.rs`, `tests/config_deprecations.rs` and `tests/plugin_wire_contract.rs`
   but never `tests/schema_compat.rs`: block 1's pin was the one the contract did not name. It is named now, with its
   nine key sets, where the machine surfaces are enumerated.
2. Pillar VII.2 still said "Nothing compares two releases' shapes yet, so this is a Target". The level was right and the
   reason was stale — #347 compares them now — so the reason says what is compared, says what the read side still
   refuses to do, and keeps the **Target** on that.
3. `odd/tasks/v1-freeze-scope-list.md` counted `tests/freeze_scope_list.rs` at 4 tests, `CONTRACT.md` at 259 lines, and
   cited four `CONTRACT.md` line numbers that had moved. It says 9, 341, and the current lines.
4. `odd/tasks/v1-block-2-deprecation-channel.md:51` said "the six surfaces pinned by #347"; `tests/schema_compat.rs`
   pins nine key sets.
5. `odd/tasks/plugin-contract-v2.md` still read `Status: In Progress · Target v0.13.0` although the envelope and
   `PROTOCOL_VERSION = "1"` shipped. The header now says what shipped and in which release, and what did not.

## Log

**L1 — where this document came from, and what it is not.** The map of the four blocks was produced by an explorer
working without shell access, so its numbers came from the documents it could read rather than from the tree, and the
parent re-verified each one before handing it over. Three did not survive the tree, and are corrected here and in the
documents this change fixes: `tests/freeze_scope_list.rs` has 9 tests, not the 4 its own task document claims;
`CONTRACT.md` is 341 lines, not 259; and `tests/schema_compat.rs` pins nine key sets, not the "six surfaces" two
documents count. The map's `src/config/discovery.rs` is `crates/cutver-core/src/config/discovery.rs` today, after the
engine extraction (ADR-0007). Everything else it reported held at `8b1046f`, including the fact the next task turns on:
no `--root` exists anywhere in `src/`.
