# CLI noun taxonomy (2.0.0)

Regroup every first-level command under a noun, move all of it in this cycle, keep the old
spellings working as deprecated aliases, and declare the release as `2.0.0`.
Authority: `docs/adr/0008-group-the-command-surface-by-noun.md` (accepted 2026-12-08).

## Skills to load before work

- `C:\Users\Admin\.agents\skills\rust-skills\SKILL.md` — the Rust rule index for this repository (268
  rules, 26 categories, Rust 1.100 / edition 2024). Read the index, find the task in its
  task-to-categories table, then open `rules/<id>.md` for every rule that bears on the code in front of
  you. Report a finding by rule id, and either apply it or skip it for a stated reason.

It does not replace `CONTRACT.md`, which stays the authority on error shape, file order, atomic writes
and the three line budgets; where the two overlap the stricter one wins, and where they agree, cite
neither twice. Four places this repository already complies, so a reviewer should not "fix" them:
`thiserror` for error types, no `unwrap()`/`expect()` outside tests, error messages starting lowercase,
and `pub use` re-exporting items one by one rather than by glob.

## Specs

**S1 — The rule.** First level is a noun (the domain acted on); second level is a verb (the action).
`doctor` stays at first level because it is a noun and because it reads manifest drift, not
configuration alone. No new first-level verb may be introduced.

**S2 — The target tree, exactly.** The final tree is:

```
cutver release bump <level>      (was: cutver bump <level>)
cutver release plan              (was: cutver plan)
cutver release publish           (was: cutver publish)
cutver config init               (was: cutver init)
cutver repo open                 (was: cutver open)
cutver gate attest <GATE>        (was: cutver attest <GATE>)
cutver gate add|remove|list      (unchanged)
cutver gate verify               (reserved; lands with ADR-0009, NOT in this feature)
cutver changelog latest|show|open (unchanged)
cutver plugin …                  (unchanged)
cutver doctor                    (unchanged)
```

Every flag, positional and `--json` behaviour moves with its verb, unchanged. `gate verify` must not be
implemented here; the tree only has to leave the slot free.

**S3 — The old spellings keep working, and say so.** Each moved verb stays reachable under its old
name through one shim in argv normalization, applied before clap parses (`src/cli/args/normalize.rs`
holds that position today). A deprecated spelling prints one warning on stderr naming the replacement.
Removal is scheduled for `3.0.0`. The shim must not change the meaning of an invocation whose flag
*value* happens to equal an old verb name.

The warning is the only place a deprecated spelling is reported, and that is not a shortfall. `doctor`
cannot report one: a deprecated spelling is a property of the **call site**, and `doctor` reads
configuration and manifests, never the files a CI runs — ADR-0006 rule 3 refuses CI parsing outright.
The config deprecation table (`crates/cutver-core/src/config/deprecations.rs`) is keyed by
configuration spellings, so reusing it would make `doctor` report a configuration problem where the
repository has none. The schedule reaches the reader through the warning, the reference table (S5) and
the `BREAKING CHANGE` footer (S6) instead.

**S4 — The live surface teaches the new tree.** The 750 occurrences across 138 live files move to the new
spellings: `tests/`, `docs/reference`, `docs/guides`, `docs/internals`, `docs/integrations`,
`.github/workflows`, `.agents/skills/*`, `examples/`, `README.md`, `CONTRACT.md`. Every `cutver …` line
inside a `bash` fence is a transcript that `tests/documentation_examples.rs` parses against the real CLI,
so no stale transcript may remain. **The archive is not rewritten**: `odd/tasks/` and
`.github/releases/` keep the spelling of the tool that wrote them.

**S5 — Both spellings are documented.** The canonical spelling is what the reference teaches;
`docs/reference/cli.md` also lists each deprecated spelling and its replacement.
`tests/cli_reference_parity.rs` walks real clap commands against `docs/reference/**`, so both must agree.

**S6 — The release is `2.0.0` and says why.** The commit that moves the tree declares the break — `4839f95`
carries `feat(cli)!:`, which is one of the three spellings `conventional::parse` accepts — and
`.github/releases/v2.0.0.md` names that commit's pull request, which is what `cutver doctor --check-notes`
looks for in a breaking range. The migration half is one line per moved verb plus the deprecation warnings
that make a stale invocation name its replacement.

**Rewritten 2026-12-08 (L11):** the notes cover the taxonomy alone. The claim they were originally scoped to
after — the attestation signing of ADR-0009 — is designed and **not implemented**: `signature` is reserved
and inert (`crates/cutver-core/src/config/gates/store.rs:50`) and no task document exists for it. Shipping
notes that describe it would be the claim this record refuses elsewhere, so the signing moves to its own
release, whose number is decided when that work is planned.

## Tasks

| ID | Task | Specs | Route | Commit |
| :--- | :--- | :--- | :--- | :--- |
| T1 | CLI tree: add `release`, `config`, `repo` groups; move the five verbs; `gate attest`; the argv shim; the stderr deprecation warning | S1, S2, S3 | worker | pending |
| T2 | Tests migration: every `tests/` occurrence and every `bash`-fence transcript | S4 | worker | pending |
| T3 | `docs/reference/cli.md`: canonical rows plus deprecated rows; parity green | S4, S5 | worker | pending |
| T4 | Guides, internals, integrations, `README.md`, `CONTRACT.md` | S4 | worker | pending |
| T5 | `.github/workflows`, `.agents/skills/*`, `examples/` | S4 | worker | pending |
| T6 | `2.0.0` declaration: `BREAKING CHANGE:` footer, `.github/releases/v2.0.0.md`, migration table. **Rewritten 2026-12-08 (L11): the notes describe the noun taxonomy alone.** The attestation signing of ADR-0009 does not ship in `2.0.0`, because it is designed and not implemented, so it moves to its own release rather than being described here before it exists | S6 | parent | pending |
| T7 | ~~The `doctor` row for a deprecated spelling~~ | S3 | dropped | — |
| T8 | The hints the binary prints: `doctor`'s "or run", the plan tree's `deferred:` line, the CI step-summary headings, the gate and init next steps, and the three doc lines that quote them | S4 | worker | `07e5c7a` |
| T9 | A `bash` fence may not spell a moved verb, because the shim accepts it and `External` parses it | S7 | parent | `a6f73b6` |
| T10 | The `Where:`/`Fix:` remediation text in the engine — the strings a user reads and copies when a release is refused | S4 | parent | 81de931 |

T10 is bounded on purpose. A bounded grep of `src/cli` and `crates/cutver-core/src` finds two classes of
`cutver <old>` in the engine, and only one reaches a user:

**In scope, the printed refusal text** — six files:

- `crates/cutver-core/src/bump/exec/guard.rs:96, 112, 140` — `GATE_SITE` and the two `Fix:` lines naming `cutver attest {gate}`
- `crates/cutver-core/src/bump/exec/publish/resume.rs:32, 42, 46, 93, 134, 144` — `RESUME_SITE`, four refusals and the `cutver attest {gate}` remedy
- `crates/cutver-core/src/bump/plan/resolve.rs:140` and `bump/plan.rs:197` — the ``run `cutver bump --dry-run` `` remedy
- `crates/cutver-core/src/bump/types.rs:101, 122, 131, 291` — the notes and channel refusals, and the line `tests/ci_output.rs:571` pins
- `crates/cutver-core/src/config/types.rs:53` and `crates/cutver-core/src/init/scaffold/runner.rs:22, 26` — the "no cutver.toml found" remedy and the `--update`/`--force` refusals
- `src/cli/runner/publish.rs:73, 161` and its pin `src/cli/runner/publish/tests.rs:26`

**Out of scope, the doc comments** — `//!` and `///` in the same crates and in `src/cli/runner/{plan,publish}.rs`, `bump/exec/{changelog,needs,notes,pipeline}.rs`, `bump/exec/command/publish.rs`, `bump/plan/{document,finish}.rs`. They name a module after the command it implements and are never printed. Migrating thirty-odd of them is a mechanical sweep with no user-visible effect and a review cost that is not paid back; S4's unit is the string a reader meets, and this is the line between the two.

## Log

**L1** (2026-12-08, verbatim): "Los comando de primer nivel no devería ser únicos, deben agrupar, qué me
recomiendas?"

**L2** (2026-12-08, verbatim): "Esta vez no estoy de acuerdo con posponer hasta la v2, todo lo
modificaremos, el adr está aprobado pero con esa condición"

**L3** (2026-12-08, decision): old spellings keep working as deprecated aliases and are removed in
`3.0.0`; the release that carries the move is `2.0.0`. Chosen over a hard cut, because a release tool
that breaks every downstream workflow on upgrade day is the tool people pin and never move.

**L4** (2026-12-08, evidence): `cutver <verb>` appears 2885 times in 189 files; 2135 of those are in
`odd/tasks/` and `.github/releases/`, which are records and stay as written. The live surface is 138
files and 750 occurrences. `tests/documentation_examples.rs` parses `bash`-fence transcripts against the
real CLI, which is why S4 cannot be done by search and replace alone.

**L5** (2026-12-08, correction): the first revision of ADR-0008 deferred the regrouping to a major
version and moved only `gate`. The maintainer rejected that on 2026-12-08; the record was rewritten to
execute the full move in this cycle, and the deferral entry moved to Alternatives as rejected.

**L6** (2026-12-08, correction): T7 is dropped and S3 lost its `doctor` half. A deprecated spelling is a
property of the call site, and `doctor` reads configuration and manifests, never the files a CI runs —
ADR-0006 rule 3 refuses CI parsing outright. The config deprecation table is keyed by configuration
spellings, so reusing it would report a configuration problem that does not exist. Shipping a `doctor`
row would have meant either crossing rule 3 or inventing a table of "spellings you use". The schedule
reaches the reader through the stderr warning, the reference table (S5) and the `BREAKING CHANGE`
footer (S6).

**L7** (2026-12-08, working agreement): Rust written or reviewed from here on follows
`C:\Users\Admin\.agents\skills\rust-skills\SKILL.md`, and the section above is how it reaches a worker.
The pack and `CONTRACT.md` agree on the precepts that matter most in this tree — `thiserror`, no
`unwrap`/`expect` outside tests, lowercase error messages, re-exports one item at a time — so the
agreement adds review vocabulary rather than a second style. Two places it will bite if applied
mechanically: `perf-iter-over-index` wants iterators over index loops, and `command_index` in
`src/cli/args/normalize.rs` indexes on purpose because it has to skip a flag's value; and
`api-non-exhaustive` cannot apply to the clap `Commands` enum without fighting the derive. Both are
skips with a reason, not defections.

**L8** (2026-12-08, stop point). The chain stops here at the maintainer's request, after T1–T5 and T8–T9
landed and T10 was scoped but not started. What the tree proves: the whole workspace suite green, `fmt`
clean, the gate run once on this branch. What it does **not** prove: T10's six files still print the 1.x
spelling in a `Where:` or a `Fix:`, and their pins pass precisely because those strings were not
touched — so the branch is coherent and incomplete, never half-written.

Open for the next session, in order: T10 (bounded above, one work unit); then the `2.0.0` release notes,
which cover this taxonomy **and** the attestation signing per L9 and are therefore written after that
signing lands; then the signing work itself, which has an accepted ADR and no task document yet.

The chain is pushed at `406aff5` and reviewed as pull request
[#484](https://github.com/cutver/cutver/pull/484). The gate failed once, on formatting, and that is
fixed in `406aff5`; the rest of CI runs on the remote, so shutting the laptop loses nothing here.

Known debt carried out of this cycle, not fixed: the eight `cutver-*` entries in `skills-lock.json`
record a `computedHash` for content that T5 replaced, and nothing in the repository verifies the lock
against the installed `SKILL.md` files. A `skills` sync would restore the pre-migration text and
silently undo T5's work in the documentation other agents read.

**L9** (2026-12-08, decision, verbatim): "Sí, la firma de adr 009 va en 2.0.0 y cuando termine el gate
push, pr".

Consequence for this record: `2.0.0` is one release carrying two changes — the noun taxonomy here and
the attestation signing of ADR-0009 — so T6's notes are written once, after the signing lands, and must
name both. It also means the PR opened for this chain is the taxonomy slice and not the release: a
release whose notes describe work that does not exist yet is the kind of claim this repository refuses.

**L10** (2026-12-08, evidence): T10 landed on `fix/engine-remediation-spelling` — 53 printed strings
across ten source files now spell the new tree, and the 14 assertion sites that pin them (**eight**
files) moved in the same change. Test-first, as with every other task here: the pins were rewritten
first and five of them reddened against the unchanged engine before any producer string moved.

Two files the task body above does not list are in the change —
`crates/cutver-core/src/config/gates/store.rs` (`cutver attest` in two `Where:` clauses) and
`crates/cutver-core/src/preflight.rs` (`cutver bump auto --skip-preflight` in a `Fix:`) — because S4's
unit is the string a reader meets, and both are printed to stderr. The enumeration in that paragraph was
written from a grep that stopped at six files; the class it describes is what governed, not the list.
What stayed outside, also by that line: the `//!`/`///` comments (never printed),
`docs/reference/cli-groups.md`'s deprecated-side column (S5 requires it there), and
`tests/documentation_examples.rs`'s stale-fence case, which keeps `cutver bump patch` on purpose because
rejecting it is what the new check exists to prove.

Known debt carried out of T10, not fixed: 68 developer-facing strings in `tests/` and in the crates'
`tests.rs` modules still spell the 1.x tree — `.expect("failed to execute cutver bump")`,
`assert_surface` labels, `e2e_init`'s assertion messages. None of them is program output and no
expectation reads them, so moving them changes nothing a user meets; they are a mechanical sweep for
whoever next opens those files.

One consequence of the merge worth recording rather than repairing: #484 was squashed, so the commits
T8 and T9 cite (`07e5c7a`, `a6f73b6`) are unreachable from `main` — they resolve only in a clone that
still holds the deleted branch's objects. The rows stay as written, because the work landed and the
names are what held it; a reader on a fresh clone cannot resolve them, and the next record should cite
the merge commit instead.

**L11** (2026-12-08, verbatim): "Vamos con T6" — and, asked how to resolve that T6's precondition was
unmet, the maintainer chose **"T6 acotado a lo entregado"**: "Escribo v2.0.0.md con la taxonomía y T10, y
registro en el Log que la firma se muda a su propio release (cambia S6/L9: decisión tuya)".

Consequence: S6 is rewritten to scope the notes to the taxonomy, and the two-halves-of-one-release plan in
L9 is superseded. What did not change: L9's decision that the signing is wanted, and that its gate push
and pull request are the maintainer's to authorize.

T6 landed as `.github/releases/v2.0.0.md` (96 lines) plus this record. Its claims, each checked in the tree
it ships with: the mapping table and the removal version `3.0.0` (`docs/reference/cli-groups.md`), the
`warning:` line quoted verbatim from `src/cli/args/normalize.rs:36`, the flag-value and `--` exceptions
(the shim reads the command position only), 53 remediated strings and 68 developer-facing ones left
(L10), `gate verify` absent from `src/cli/args/commands.rs`, and `signature` inert at
`config/gates/store.rs:50`. The date is the local day of the merge, which is the convention
`v1.0.1.md` already follows (notes dated 2026-12-06, tag cut 2026-12-07T01:20Z).
