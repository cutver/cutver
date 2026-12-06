# #346 — what remains before 1.0 freezes the contract

The handoff for issue #346 ("v1.0.0: freeze the contract, and prove every promise before it ships"), measured on
`main` at `adc6efb` (2026-12-05). The issue is open and carries four blocks: three are closed and one lives in another
repository, so **nothing in this tree is runnable on this issue any more**. Read this before opening any of the four,
and read `## What remains` before planning a session.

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

## Block 3 — the transaction is complete: CLOSED

Phases 1-5 landed: the chain #391-#396 (`--channel` with promotion, and `publish --resume`) and #398 (the phase-5
debts), recorded at `odd/tasks/prerelease-channel-and-resume.md:3,235` and `odd/tasks/phase5-debt-payment.md:3`.
Phase 6 was the remainder, two open gaps of #326, and both are closed:

- **Gap 9 — the repository root is ambient. CLOSED** in #464 (squash `39d2133`). The global `--root <PATH>` names the
  start of discovery, and `cli::root::repository_start` answers it per command, so a workspace no longer has to be the
  process directory. `tests/root_flag.rs` drives it from a directory that holds no `cutver.toml`.
- **Gap 8 — no declared per-phase needs. CLOSED** in #465 (squash `adc6efb`). `[needs.<phase>]` declares `env` and
  `path` for `bump`, `push` and `publish`; `doctor` and `plan --json` report `applied`/`unmet`, and an unmet need
  refuses before the phase's first irreversible step as one `Policy::Needs` verdict. The decision, the two deliberate
  exclusions and the four review findings are recorded in `odd/tasks/phase-needs.md`. `crates/cutver-core 0.3.0` was
  published first, per ADR-0007's ordering rule.

The freeze trigger this block was waiting on is therefore satisfied: the transaction is complete through phase 6.

## Block 4 — the plugin surface is declared: PARTIAL, and out of this repository

`tests/plugin_wire_contract.rs` pins the envelope's four keys and refuses an answer that declares another protocol
(`:124`, `:150`); `crates/cutver-pdk/src/invocation.rs:11` is `PROTOCOL_VERSION = "1"`, and
`crates/cutver-pdk/Cargo.toml:3` its own `0.2.0`. What remains is a guide stating the compatibility rules — what breaks,
and in which release it is allowed to break — and it belongs where the plugins live, because that repository ships on
its own cycle. Nothing in this repository is left.

## The dependency, and why it gated the freeze

Gaps 8 and 9 were phase 6 of #326 (`odd/tasks/release-channel-dogfooding.md:7`), and phase 6 was the declared
feature-freeze trigger: 1.0 could not freeze the contract while a program had to `cd` into the repository it drives and
while a phase could not declare what it needs. Both landed on 2026-12-05, so **the trigger is satisfied** and
#346 itself **closed on 2026-12-05**, handing its last piece — the plugin compatibility policy — to
`cutver/plugins`. That policy was then decided on 2026-12-06 to live in this repository instead:
`docs/reference/plugin-compatibility.md`.

## What remains

Nothing in this repository, and nothing that a session here can finish:

- **Block 4 — the plugin surface is declared: PARTIAL, out of this repository.** `tests/plugin_wire_contract.rs` pins
  the envelope's four keys and refuses another declared protocol, `crates/cutver-pdk/src/invocation.rs:11` is
  `PROTOCOL_VERSION = "1"`, and `crates/cutver-pdk/Cargo.toml` its own version. What remains is a guide stating the
  compatibility rules: what breaks, and in which release it is allowed to break. It belongs where the plugins live,
  because that repository ships on its own cycle.
- **Two documented exclusions inside gap 8**, so a later session does not read them as omissions: `network` is not a
  need kind (a probe needs an HTTP client the lean build does not carry, and a declaration nothing verifies is the
  worse liar), and `plugin restore` is not a phase (the closed set is `bump`, `push`, `publish`, the three places with
  a real boundary; adding one later is additive and explicit).
- **The optional live observations** `odd/tasks/release-channel-dogfooding.md:5-7` still names: a duplicate-publish
  refusal and a counter-only prerelease increment.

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

**L2 — both halves landed, and this document is out of work (2026-12-05).** `main` is `adc6efb`. `--root <PATH>` shipped
as #464 and `[needs.<phase>]` as #465, with `cutver-core 0.3.0` published before the second could go green; each slice's
own evidence is in `odd/tasks/repository-root-flag.md` and `odd/tasks/phase-needs.md`. Block 3 moved from PARTIAL to
CLOSED, the freeze trigger it gated is satisfied, and what is left of #346 is block 4 in the plugins repository. The
measurement at `8b1046f` above is kept as the map this work was planned from; the dates and citations inside that map
describe that tree, not this one.
