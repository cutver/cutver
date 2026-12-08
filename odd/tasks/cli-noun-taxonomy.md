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

**S6 — The release is `2.0.0` and says why.** The commits that move the tree carry a `BREAKING CHANGE:`
footer naming the mapping in S2, `tests/breaking_change_declaration.rs` holds the declaration, and
`.github/releases/v2.0.0.md` names the commits the release-notes preflight looks for. The migration half
is one line per moved verb plus the deprecation warnings that make a stale invocation name its
replacement.

## Tasks

| ID | Task | Specs | Route | Commit |
| :--- | :--- | :--- | :--- | :--- |
| T1 | CLI tree: add `release`, `config`, `repo` groups; move the five verbs; `gate attest`; the argv shim; the stderr deprecation warning | S1, S2, S3 | worker | pending |
| T2 | Tests migration: every `tests/` occurrence and every `bash`-fence transcript | S4 | worker | pending |
| T3 | `docs/reference/cli.md`: canonical rows plus deprecated rows; parity green | S4, S5 | worker | pending |
| T4 | Guides, internals, integrations, `README.md`, `CONTRACT.md` | S4 | worker | pending |
| T5 | `.github/workflows`, `.agents/skills/*`, `examples/` | S4 | worker | pending |
| T6 | `2.0.0` declaration: `BREAKING CHANGE:` footer, `.github/releases/v2.0.0.md`, migration table | S6 | parent | pending |
| T7 | ~~The `doctor` row for a deprecated spelling~~ | S3 | dropped | — |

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
