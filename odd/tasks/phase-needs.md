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

**S2 — `env`.** A need is met when the variable is present **and non-blank**: a CI secret nobody populated arrives as an
empty string, a value that is only whitespace is the same nothing, and treating either as present would send the release
into `cargo publish` with nothing to authenticate. Resolution goes through an injectable lookup
(`from_env_lookup(|k| std::env::var(k).ok())`, the shape `plugin/cache.rs:44` and `src/cli/ci.rs:103` already use) so
tests never touch ambient state.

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

**S8 — nothing declared, nothing changes but the report.** A document with no `[needs]` table changes no
release command: `bump`, `publish` and every push they make print the output, take the refusals and return
the exit code they did before, while `plan --json` carries no `needs` key at all and `doctor` carries an
empty array and prints no row. A phase declared and met changes no release command either, and the two
reporting surfaces report it as `applied`: naming what the document asked about is the point of S4 and
S5, not a difference in what a release does.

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
| T1 — the `[needs]` table, its validation, `doctor` and `plan --json` reporting, docs | S1-S5, S9, S10 | worker (`gentle-ai-worker`) | `07bf03c` |
| T2 — the guard at the three boundaries through `PolicyVerdict` | S6-S8 | worker (`gentle-ai-worker`) | `00a9822` |
| T3 — differential check over the config loader and the three phase commands, then the gate | S8 | inline + `gentle-ai-verify` | see Log |

One pull request with two reviewable commits, not the two the first draft planned: T1 is the declaration and its
visibility (read-only, no command changes what it does) and T2 is the enforcement, so a reviewer reads `07bf03c` and
then `00a9822` and can stop between them. Splitting them into a chain would have meant a stacked branch carrying a
recovered branch's fixes, and the recovery cost more than the review split saved — the commit boundary is the seam,
and the pull request says where it is.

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

**L4 — the independent verification, the incident it caused, and the four findings.** Before any pull request, a
`gentle-ai-verify` pass over `39d2133..00a9822` judged every spec and found four defects — and, first, contaminated
this working tree: its probe script's `mktemp` failed, `cd` failed, the script carried on **in the repository root**,
overwrote `CHANGELOG.md` (894 → 3 lines) and `cutver.toml` (91 → 14), added a `package.json`, created three `init`
commits and wrote four keys into the local Git config. Nothing was pushed and nothing was lost: the real content was
intact in `00a9822`, the branch had never left the host, and `git reset --soft` + `git restore` from that commit put
both files back byte for byte, removed the junk, and unset the four config keys. The gate that ran during the
contamination is not evidence and was re-run.

The findings, all fixed in the third commit: **F1 (blocker)** — an inline phase table (`[needs]
publish = { network
= true }`) skipped the schema pass entirely, so `network` was accepted and unverified, which is the exact lie S9
forbids; the pass now reads a phase's name first and both spellings share one key source, and a phase value that is
not a table is refused naming the phase. **F2** — the `push` refusal chose its "what was left undone" clause from the
phase, but a phase refuses at two sites: `prepare()` before the commit and `push_branch` after it, so a `bump` refusal
claimed a commit and tag that did not exist; the refusal now carries the stage (`Unwritten`/`Committed`/`Tagged`).
**F3** — the reference said every command stays byte for byte with met declarations, which is false for `doctor` and
`plan --json` (that is S4/S5's point); the sentence and S8 now say what is true. **F4** — a whitespace-only variable is
`unmet` while S2 said "non-empty"; the better behaviour stayed and the rule is now "present and non-blank" in S2, the
reference and `docs/internals/pipeline.md`.

Both behavioural findings were observed RED first, and the probe is in the suites: `an_inline_phase_table_refuses_an
_unknown_key`, `a_phase_value_that_is_not_a_table_is_refused_naming_the_phase`, and
`a_bump_refusal_of_an_unmet_push_need_claims_no_commit_or_tag`.

**L5 — merged, with the engine published first, and one rule measured twice.** #465 squash-merged to `main` as
`adc6efb`. `Publish dry-run` went red twice for the same ordering rule in different clothes: first with
`E0432: unresolved import crate::config::Need`, because `cargo publish` strips the `path` and resolved the published
0.2.0 (fixed by cutting `cutver-core 0.3.0` and publishing it, ADR-0007's consequence recorded in
`CONTRIBUTING.md`), and then with `failed to select a version for the requirement cutver-core = "^0.3.0"; candidate
versions found which didn't match: 0.2.0, 0.1.0`, because the job ran a minute after publication and the sparse index
had not propagated (fixed by re-running the job once `https://index.crates.io/cu/tv/cutver-core` listed 0.3.0). No code
changed for either. All seven test legs, `Build Image On Pull Request`, `Publish dry-run`, `CI gate` and
`Exactly one type label` are green on the merged head.
