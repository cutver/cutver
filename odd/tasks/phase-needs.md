# Declared per-phase needs — gap 8 of #326, phase 6

Issue #346 block 3 has one open half left in this repository: #326 phase 6 gap 8, *"No declaration of what a phase
needs"* (`.git/issue-ci-native.md:89-95`, quoted in `odd/tasks/phase5-debt-payment.md:197`). It is a **decision** before
it is a mechanism, so the decision is written here first, in the words the maintainer approved:

> **Forma en `cutver.toml`** — tipada por clase de necesidad: `[needs.publish] env = ["CARGO_REGISTRY_TOKEN"]`,
> `[needs.push] env = ["CUTVER_PUSH_TOKEN"] path = ["~/.cargo/credentials.toml"]`. **Fases cerradas** donde el tool ya
> tiene un límite real: `bump`, `push`, `publish`. **Qué se comprueba y qué no**: `env` y `path` son decidibles
> localmente; **`network` queda fuera a propósito** — una declaración que nada verifica es la mentira que este
> repositorio rechaza. **Dónde se ve**: `doctor` (humano y `--json`), `plan --json`, y el guard antes del primer paso
> irreversible. Sin declaración, el comportamiento es byte por byte el de hoy.

The rejected alternatives, so a reviewer knows what was weighed: a universal guard requiring every variable before
*any* command (makes `cutver init` a hostage of a publishing credential); a string grammar `"env:CARGO_REGISTRY_TOKEN"`
(another mini-language to parse, where the repository already declares by typed keys in
`[plugins.<name>.permissions]`); validating only in `publish` (leaves `bump` and `push` discovering the lack after the
tag, which is the defect the issue names).

## Specs

**S1 — the table.** `cutver.toml` accepts `[needs.<phase>]` for the closed phase set `bump`, `push`, `publish`. Each
table accepts exactly two keys: `env` (a list of variable names) and `path` (a list of paths). A phase outside the set,
or a key outside the two, is a configuration error that names it — never an ignored table, because a declaration nothing
reads is worse than none.

**S2 — `env`.** A need is met when the variable is present **and non-empty**: a CI secret nobody populated arrives as an
empty string, and treating that as present would send the release into `cargo publish` with nothing to authenticate.
Resolution goes through an injectable lookup (`from_env_lookup(|k| std::env::var(k).ok())`, the shape
`plugin/cache.rs:44` and `src/cli/ci.rs:103` already use) so tests never touch ambient state.

**S3 — `path`.** A leading `~` expands to the home directory; a relative path resolves against `Config::root_dir`, the
rule every declared path already follows. A need is met when the path exists and is readable.

**S4 — visibility.** `cutver doctor` reports every declared need with `applied` / `unmet` on the human dashboard and in
`doctor --json` under a `needs` key. The doctor object's key set is pinned by exact equality in
`tests/doctor_inert_keys.rs:38`, so that pin and the page that documents it move together.

**S5 — `plan --json`.** The plan advertises the declared needs, so CI can preflight them without running a phase. The key
is additive and omitted when nothing is declared, so an undeclared project's object stays byte-identical
(`bump/plan.rs:88-93` is the precedent).

**S6 — the guard.** Before a declared phase's first irreversible step, an unmet need refuses in one serializable
verdict — `crates/cutver-core/src/policy.rs`'s `PolicyVerdict`, with a new `Policy` variant — naming the phase, the
need, the file that declared it and the remedy. `policy::checked` debug-asserts that the prose equals the verdict, and
`tests/policy_verdict.rs` tripwires each variant's shape.

**S7 — the boundaries.** `bump`: before the commit (`bump/exec/pipeline.rs:179`, the first irreversible step — the
rewrites before it are rolled back by `MutationTransaction`). `push`: before `push_branch` / `push_release_tag`
(`bump/exec/publish.rs:284`, `:303`), for both the inline and the deferred path, since `finalize` has two callers.
`publish`: before `create_tag` (`bump/exec/publish.rs:246`); a dry run tags nothing and stays unaffected.

**S8 — nothing declared, nothing changes.** Every command keeps its current output, refusal and exit code byte for
byte, including the case where a phase is declared but no need is unmet.

**S9 — no network check, and the docs say so.** A network probe needs an HTTP client, which the issue's non-goals
forbid in the lean build; declaring `network = true` would be a promise nothing verifies. The reference page states the
absence and its reason instead of accepting a key it cannot honour.

**S10 — documentation.** `docs/reference/configuration-tables.md` (164 lines) gains `[needs.<phase>]`,
`docs/reference/configuration.md` (173) learns the new root key in its unknown-key prose, `docs/internals/pipeline.md`
(174) names the guard in the transaction, and the `doctor --json` / `plan --json` keys go where those surfaces are
documented — `docs/internals/machine-contract-surfaces.md` is at the 200-line ceiling (Pillar IV.5), so it is trimmed or
the key is documented on the page that owns it, never left undocumented.

## Tasks

| ID | Specs | Route | Commit |
| :--- | :--- | :--- | :--- |
| T1 — the `[needs]` table, its validation, `doctor` and `plan --json` reporting, docs | S1-S5, S9, S10 | worker (`gentle-ai-worker`) | see Log |
| T2 — the guard at the three boundaries through `PolicyVerdict` | S6-S8 | worker (`gentle-ai-worker`) | see Log |
| T3 — differential check over the config loader and the three phase commands, then the gate | S8 | inline + `gentle-ai-verify` | see Log |

Two pull requests: T1 is the declaration and its visibility (read-only, no command changes what it does); T2 changes
what `bump`, `publish` and a push refuse, which a reviewer reads on its own.

Risk: item 3 — the loader (`config/validation`) and the policy verdict are shared by every command, and the doctor
object's key set is pinned by exact equality. Hence T3's differential check and independent verification.

## Log

**L1 — the maintainer's request, verbatim.** «mergea y vamos con el gap 8 con tu recomendación», answered with a
recommendation and one question about scope; the answer was «Completo como lo recomiendo (env + path, 3 fases, doctor y
plan)».

**L2 — the decision precedes the code, because the handoff said so.** `odd/tasks/v1-issue-346-remaining.md` records gap 8
as "still a decision … so code written before that answer exists is the wrong order". The decision is the block quoted
above; this document is its record, and it is what the worker reads instead of a paraphrase.

**L3 — the map this rests on.** An explorer pass measured the surfaces: the config table's registration path
(`config/validation/keys.rs:7` `ROOT_KEYS`, `validation.rs:145-158` the dispatch with its `unreachable!` guard, `:243`
the array-of-tables helper), `doctor`'s report types (`src/cli/doctor.rs:28`) and the exact-equality pin at
`tests/doctor_inert_keys.rs:38`, `plan`'s `ReleasePlan` (`bump/plan.rs:77`), the three phase boundaries, and
`policy.rs`'s `PolicyVerdict` with `tests/policy_verdict.rs` as its tripwire. No credential read exists anywhere in the
tree today, so S2's lookup is a new path, not a second one that could drift.
