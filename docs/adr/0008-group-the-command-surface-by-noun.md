# ADR-0008: Group the command surface by noun, and regroup all of it in one cycle

**Status**: accepted
**Date**: 2026-12-08
**Owner**: repository maintainer
**Review date**: 2027-06-08

**Implementation**: in progress. Approved by the maintainer on 2026-12-08 with one condition: the
regrouping is not deferred to a later major version. Every first-level verb moves in this cycle, the old
spellings survive as deprecated aliases through one major version, and the release that carries the move
is `2.0.0`.

## Context

`cutver` v1.0.0 shipped on 2026-12-06 with ten first-level commands. Three are noun groups. Seven are
leaves.

| First level | Shape |
| :--- | :--- |
| `init`, `plan`, `publish`, `doctor`, `open` | leaf |
| `bump <level>` | leaf, with a positional level |
| `attest <GATE>` | leaf, with a positional gate |
| `gate` | group — `add`, `remove`, `list` |
| `changelog` | group — `latest`, `show`, `open` |
| `plugin` | group |

The split is not arbitrary. The three groups are the three surfaces that grew a second action:
`changelog` gained `latest|show|open`, `plugin` its own family, and `gate` gained `add|remove|list`
under ADR-0006 rule 2. The leaves are surfaces that have not yet needed one — except `attest`, which
needs one now and cannot have it.

**`attest` takes the gate as a positional** (`src/cli/args/commands.rs:117-120`):

```rust
Attest {
    #[arg(value_name = "GATE")]
    gate: String,
```

So the word after `attest` is a gate name, and a gate name may be any word of letters, digits, `-`,
`_` and an inner `.` (`src/cli/args/gate.rs`). Two consequences, both read from the code rather than
imagined:

1. **There is no free verb slot under `attest`.** `cutver attest verify --commit X --conclusion
   success` is a **valid v1.0.0 invocation** that records a gate literally named `verify`. The
   attestation work needs exactly that slot, and taking it would silently change what that line means.
2. **The siblings have nowhere to go but first level.** `attest sign`, `attest verify-all` and
   `attest export` would each become a first-level command — the most expensive place to add one,
   because `docs/reference/cli.md`, the `docs/reference/**` scope of `tests/cli_reference_parity.rs`
   and every adapter in a workflow all pay for it.

**A first-level verb is a sink.** It has no room for a sibling, so the second capability related to it
either steals the first level again or collides with its positional. A first-level noun has a free verb
slot beside it, permanently, and grows without touching the surface a user types first.

**What the regroup costs, measured in this tree.** `cutver <verb>` appears 2885 times in 189 files. Of
those, 2135 live in `odd/tasks/` (54 files) and `.github/releases/` (9 files) — records of what the tool
said in the past, which must keep saying it. The **live surface is 138 files and 750 occurrences**:
`tests/` (34), `docs/guides` (10), `docs/internals` (7), `docs/reference` (6), `docs/integrations` (4),
`src/cli/runner` (7), `crates/`, `.github/workflows`, `.agents/skills/*`, `examples/`, `CONTRACT.md`
and `README.md`. `tests/documentation_examples.rs` parses every `cutver …` line inside a `bash` fence
against the real CLI, so no transcript can be left stale.

## Decision

Four rules.

1. **First level is a noun; second level is a verb.** The noun names the domain acted on, the verb the
   action. This does not impose a shape on the project: `changelog latest|show|open` and `plugin …`
   already comply, and `doctor` complies because it is a noun — the doctor, an idiom this ecosystem
   shares with `brew` and `flutter` — and because it reads manifest drift, not configuration alone, so
   `config doctor` would narrow a name that is already wider than the group it would join.

2. **All of it moves in this cycle.** The target tree, final:

   | Command today | Target |
   | :--- | :--- |
   | `bump <level>` | `release bump <level>` |
   | `plan` | `release plan` |
   | `publish` | `release publish` |
   | `init` | `config init` |
   | `open` | `repo open` |
   | `attest <GATE>` | `gate attest <GATE>` |
   | `gate add\|remove\|list` | unchanged |
   | `changelog latest\|show\|open` | unchanged |
   | `plugin …` | unchanged |
   | `doctor` | unchanged — it is a noun |

   `gate verify` is not in this record. ADR-0009 needs the slot and fills it when it lands; this record
   only guarantees that the slot exists.

   The archive is not rewritten. `odd/tasks/` and `.github/releases/` keep the spelling of the tool they
   were written by: a v0.20.0 release note that says `cutver bump` is a truthful record, and editing it
   to say `cutver release bump` would falsify the history it exists to preserve.

3. **The old spellings keep working, and say so.** Every moved verb stays reachable under its old name
   through one shim in argv normalization — clap aliases rename one token, and these moves insert one,
   so the shim belongs before clap parses (`src/cli/args/normalize.rs` holds that position today). A
   deprecated spelling warns once on stderr and reports a row through `cutver doctor`, which is how this
   project already surfaces an accepted-and-ignored key
   (`crates/cutver-core/src/config/deprecations.rs`, `tests/config_deprecations.rs`). Both spellings are
   documented and both sit under `tests/cli_reference_parity.rs`, which walks real clap commands.

   Removal has a home: `3.0.0` drops the shim, and this rule is the schedule rather than a wish.

4. **The release is `2.0.0`, declared.** `CONTRACT.md:181` requires a major bump and migration tooling
   for a breaking surface, and the documented tree is what breaks. The commits that move it carry a
   `BREAKING CHANGE:` footer naming the mapping above, `tests/breaking_change_declaration.rs` holds the
   declaration, and `.github/releases/v2.0.0.md` names the commits the release-notes preflight looks for.
   The migration half is a table a reader can execute — one line per moved verb — plus the deprecation
   warnings, which make a stale invocation name its replacement instead of failing anonymously.

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| **Null case** — keep the flat tree, add `cutver verify` at first level | Nothing to migrate | **rejected** — one more sink, and `verify` at first level is a bare verb with no domain, so the next verification has to invent a second word |
| Defer the regrouping to a later major, moving only `gate` | A calm cycle | **rejected by the maintainer, 2026-12-08** — a table nobody executes is the wish-with-a-citation `CONTRACT.md` names, and the tree stays half-grouped while the next verb arrives |
| Make `attest` a group with a default subcommand, keeping `<GATE>` positional | The familiar spelling survives | **rejected** — clap cannot separate a positional gate name from a subcommand name, so `cutver attest verify` flips meaning silently, which is the exact failure this record exists to prevent |
| Hard cut in this cycle: no aliases, `bump` errors | Zero debt, one tree | **rejected** — a release tool that breaks every downstream workflow on the day of the upgrade is the tool people pin and never move; the shim costs one file and buys the whole install base |
| One `release` group for everything, verbs beneath | The rule taken to its limit | **rejected** — `gate`, `changelog` and `plugin` are not phases of a release; nesting them would claim a lifecycle that does not exist |
| **This record**: noun rule, full move now, deprecated aliases until `3.0.0`, release `2.0.0` | Two documented spellings for one major version | **accepted** |

## Consequences

- **Easier**: a new verb beside an existing noun costs no first-level entry, no reference section of its
  own and no new adapter surface. `gate attest` is the first proof, and `gate verify` is the second.
- **Easier**: the tree teaches the model the tool already follows, so a reader who learns `gate` knows
  where `attest` lives without reading a second page.
- **Harder**: 750 occurrences across 138 files move in one cycle. They go in chained pull requests — the
  CLI, then the tests, then the reference, then the guides and workflows — because a single diff of that
  size is one nobody reviews.
- **Harder**: two spellings are documented for one major version, and `cli_reference_parity.rs` will
  require both. Forgetting the deprecated one is a red suite, which is the right kind of forgetting.
- **Downside**: the shim is code that exists only to be deleted, and its deletion is a promise `3.0.0`
  has to keep. Nothing enforces that today beyond this paragraph.
- **Kept honestly**: the old spellings still running is what keeps this from being a flag day, and it is
  also why the break is real — the documented surface changes, so the version does.

## Residual

- Not verified: what `src/cli/args/normalize.rs` does today, and therefore whether the shim extends it
  or replaces it. Its existence is a fact; its contents are read before it is edited.
- Not measured: the diff size per chained pull request. The counts in Context are of occurrences, not of
  changed lines, and the first slice will report its own.
- Not decided here: whether `3.0.0` removes the shim in one step or deprecates it again. That is a
  decision for whoever cuts it, and this record only names the version.
- Not verified: that every deprecated spelling can be normalized before clap parses. A flag whose value
  happens to equal an old verb name is the case to look for, and the shim's tests must include it.

## Reopen condition

Reopens with evidence that the shim cannot cover a moved verb — a spelling whose normalization changes
the meaning of a valid invocation — or with a maintainer decision that `3.0.0` should keep the aliases
rather than drop them. It does not reopen on the observation that two spellings are more work than one,
which is recorded above as the price this record chose.

## Traceability

- Raised by: ADR-0009, whose verbs have no slot under `attest`.
- Approved by: the maintainer on 2026-12-08, conditioned on executing the full move in this cycle rather
  than deferring it.
- Boundary: [`CONTRACT.md`](../../CONTRACT.md) — the major-bump rule for a breaking surface, and the
  deprecation table this record reuses.
- Evidence: `src/cli/args/commands.rs` (the tree and the positional), `src/cli/args/gate.rs` (gate names
  and `wants_json`), `tests/cli_reference_parity.rs` (the `docs/reference/**` scope),
  `tests/documentation_examples.rs` (transcripts are parsed), `tests/schema_compat.rs` (nine pinned
  surfaces), `tests/breaking_change_declaration.rs`.
- Related: ADR-0006 rule 2 — `cutver gate add|remove|list`, the group this record extends.
