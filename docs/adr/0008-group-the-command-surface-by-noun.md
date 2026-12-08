# ADR-0008: Group the command surface by noun, and migrate by table instead of by rename

**Status**: proposed
**Date**: 2026-12-08
**Owner**: repository maintainer
**Review date**: 2027-12-08 (proposal; not yet committed by the maintainer)

**Implementation**: not started. This record is written before the attestation signing work
(ADR-0009) adds a verb to the gate surface, because that is the change which would otherwise decide
the question by accident.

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
   attestation work needs exactly that slot, and taking it would silently change what that line
   means.
2. **The siblings have nowhere to go but first level.** `attest sign`, `attest verify-all` and
   `attest export` would each become a first-level command — the most expensive place to add one,
   because `docs/reference/cli.md`, the `docs/reference/**` scope of `tests/cli_reference_parity.rs`
   and every adapter in a workflow all pay for it.

**A first-level verb is a sink.** It has no room for a sibling, so the second capability related to it
either steals the first level again or collides with its positional. A first-level noun has a free
verb slot beside it, permanently, and grows without touching the surface a user types first.

**Why not regroup everything now.** v1.0.0 is eight days old. `CONTRACT.md`'s additive rule governs
the machine surfaces and `tests/schema_compat.rs` pins the key set of nine of them; the command tree is
not one of those nine, but the argument is the same one level up. `cutver bump` is spelled in CI
workflows, in `docs/reference/cli.md` and in every script that already exists. Moving it under
`cutver release bump` breaks all of that and adds no capability. That is churn, not design.

## Decision

Three rules.

1. **First level is a noun; second level is a verb.** The noun names the domain acted on (`gate`,
   `release`, `changelog`, `plugin`), the verb the action (`attest`, `verify`, `list`). A new verb at
   first level is refused. This rule does not impose a shape on the project: `changelog latest|show|
   open` and `plugin …` already comply, and the rule only names what they do and extends it to the
   surfaces added from here.

2. **Adopt the target taxonomy now, as a table; execute it in a major version.** A table is a
   decision. A rename impulse on a Tuesday is not.

   | Command today | Target | When |
   | :--- | :--- | :--- |
   | `attest <GATE>` | `gate attest <GATE>` | next minor, as a deprecated alias |
   | `gate add\|remove\|list` | unchanged | — |
   | `changelog latest\|show\|open` | unchanged | — |
   | `plugin …` | unchanged | — |
   | `bump <level>` | `release bump <level>` | v2 |
   | `plan` | `release plan` | v2 |
   | `publish` | `release publish` | v2 |
   | `init` | `config init` | v2 |
   | `open` | `repo open` | v2 |
   | `doctor` | undecided — see below | v2 at the earliest |

   `doctor` is the one slot this record declines to place. It is as much an idiom as a verb —
   `brew doctor`, `flutter doctor` — and `cutver doctor` reads configuration *and* reports manifest
   drift, so `config doctor` narrows a name that is already wider than the group it would join.
   Deciding it badly is worse than leaving it open, and the table records that it is open.

3. **Only the gate surface moves now.** `cutver gate attest <GATE>` and `cutver gate verify <GATE>`
   are added to the group that already exists, which breaks nothing: `gate` is a group today.
   `cutver attest <GATE>` survives as a visible deprecated alias for one major cycle, both spellings
   covered by `tests/cli_reference_parity.rs`, and the migration declared in
   `tests/breaking_change_declaration.rs`. The shim is argv normalization — clap aliases rename one
   token, and this move inserts one — so it belongs before clap parses; the crate already carries
   `src/cli/args/normalize.rs` for that position, and reading it in full is the implementation's first
   step rather than this record's.

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| **Null case** — keep the flat tree, add `cutver verify` at first level | Nothing to migrate | **rejected** — one more sink, and `verify` at first level is a bare verb with no domain, so the next verification (`manifests? changelog?`) has to invent a second word |
| Regroup everything in this cycle | One consistent tree, immediately | **rejected** — breaks every workflow and script eight days after v1.0.0 and adds no capability |
| Make `attest` a group with a default subcommand, keeping `<GATE>` positional | The most familiar spelling survives | **rejected** — clap cannot separate a positional gate name from a subcommand name, so `cutver attest verify` flips meaning silently, which is the exact failure this record exists to prevent |
| One `release` group for everything, verbs beneath | The rule taken to its limit | **rejected** — `gate`, `changelog` and `plugin` are not phases of a release; nesting them under one would claim a lifecycle that does not exist |
| **This record**: noun rule, migration table, gate surface only | Two spellings of `attest` for one cycle | **accepted** |

## Consequences

- **Easier**: a new verb beside an existing noun costs no first-level entry, no `docs/reference/cli.md`
  section of its own and no new adapter surface.
- **Easier**: the collision disappears at the root. `cutver attest verify` stops being a problem
  because it was never the destination; `cutver gate verify` has a verb where a verb belongs.
- **Harder**: two spellings of one command for a cycle, and the deprecated one must be documented,
  parity-tested and eventually removed rather than forgotten.
- **Harder**: the migration table is a promise to v2. A table nobody executes is the same wish with a
  citation that `CONTRACT.md` already warns about, so v2 either executes it or this record is revised
  with the reason it did not.
- **Downside**: the tree stays inconsistent until v2 — half noun-grouped, half verb-first. That is
  visible, and it is cheaper than breaking every caller to hide it.
- **Kept honestly**: this record adds no capability. It is a rule plus a table, and its only
  deliverable in this cycle is two verbs inside a group that already exists.

## Residual

- Not verified: whether a published adapter invokes `cutver attest` under a name that the alias would
  not cover. The search is part of the implementation, not of this record.
- Not decided: `doctor`'s slot, for the reason rule 2 gives.
- Not verified: what `src/cli/args/normalize.rs` does today, and therefore whether the shim extends it
  or replaces it. Its existence is a fact; its contents are read before it is edited.
- Not measured: the documentation cost of one extra level per command. `docs/reference/cli.md` is
  edited and the ceiling is checked by the suite, not estimated here.

## Reopen condition

Reopens with evidence that the alias costs more than the migration saves — an adapter that cannot be
covered by the shim, or a reference page that cannot state one command in two spellings — or with a
maintainer decision that the v2 regrouping is not worth doing. It does not reopen on the observation
that the tree is currently inconsistent, which is recorded above and is the price this record chose to
pay.

## Traceability

- Raised by: ADR-0009, whose verbs have no slot under `attest`.
- Boundary: [`CONTRACT.md`](../../CONTRACT.md) — the additive-growth rule for machine surfaces, applied
  one level up to the command tree.
- Evidence: `src/cli/args/commands.rs` (the tree and the positional), `src/cli/args/gate.rs` (gate
  names and `wants_json`), `tests/cli_reference_parity.rs` (the `docs/reference/**` scope),
  `tests/schema_compat.rs` (nine pinned surfaces), `tests/breaking_change_declaration.rs`.
- Related: ADR-0006 rule 2 — `cutver gate add|remove|list`, the group this record extends.
