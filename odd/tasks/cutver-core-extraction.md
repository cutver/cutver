# Feature: engine surface, then the `cutver-core` packaging fork (#438)

Turns `cutver` from a CLI that happens to ship a library into a release engine that a CLI drives. The physical `crates/cutver-core` package is gated on an ADR (S9); the engine API is not. Source: the Antigravity audit of v0.22.1 (2026-12-03), re-verified against `main` = `39d6428` before any work.

## Specs

S1. The machine contract (`SCHEMA_VERSION`, `Versioned`) lives outside `src/cli/`, in `src/contract.rs`, and every surface reads it there. No `crate::cli::json` path survives.
S2. `docs/internals/machine-contract.md` names `src/contract.rs` as the authority, and no other current doc contradicts it. Historical task docs keep their original citations: they record what was true on their commit.
S3. `plan --json` stays byte-identical: first key `schemaVersion`, value `1`.
S4. No file outside `src/cli/` and `src/main.rs` imports `clap`. Enforced by `tests/engine_surface.rs` with an empty allowlist — the count is zero today and the list may only shrink.
S5. The domain layer's `crate::cli` edges are pinned by `tests/engine_surface.rs` and may only shrink. T1 cut the audit's four down to one — `src/warnings.rs` — because `config/gates/store.rs`, `init/scaffold/runner.rs` and `changelog/context/release.rs` now read `crate::contract`. Comments that *name* the CLI layer are not edges and are not counted.
S6. `bump::plan`'s types are `pub` and the result structs derive `Serialize`, so an out-of-tree consumer reads a plan without parsing stdout.
S7. `warnings` takes a per-call sink instead of `static EMITTED`; nothing that bans ambient state regresses.
S8. `init` returns `InitOutcome` instead of printing to stdout from inside the domain layer.
S9. `crates/cutver-core` is published like `cutver-pdk`: its own version, its own publication schedule, outside this repository's lockstep bump. Decided 2026-12-03 in ADR-0007 and recorded there with the two rejected shapes (`docs/adr/0007-publish-the-engine-as-cutver-core.md`). The crate directory is created only by the task that moves code into it, never as an empty scaffold.
S10. The root manifest declares `cutver-core` with both `path` and `version`, and a test fails when either is missing: a `path`-only declaration compiles locally and fails `cargo publish` after the tag has landed.

S11. One slice, one pull request. A slice is at most ~400 authored lines, has its own branch, and a chained slice bases its pull request on the previous slice's branch — never on a branch that already merged. A slice that lands does not absorb the next one, and the slice map below is the authority for what ships together.
S12. The result structs `Summary`, `BumpRationale`, `NotesDrift`, `UnreferencedBreaking` and `PublishSummary` derive `Serialize`, so a consumer reads a `bump`, a `publish` or a `doctor` result as data. Each derive needs its field type to be `Serialize` too — `preflight::Step`, `semver_bump::Bump`, `exec::command::PublishCommand` — which is why T3 delivered the plan surface alone and this stays its own task with its own review.
S13. A document the loader rejects writes the error and no deprecation line: `config::deprecations::report` answers what it found, and the warning is reported once a document loads. The machine-contract page states the rule, and `tests/config_deprecations.rs` already held it for one rejection reason (`an_unknown_key_still_fails_closed_and_never_warns`); T4 made it hold for every one.
S14. The line ratchet in `tests/source_line_budget.rs` measures `src/**` and the `src/**` of every crate that declares a `Cargo.toml`, so no file escapes the 400-line ceiling by moving into `crates/`. The list of crates is read from the manifests, not from the walk, so it cannot agree with a broken walk by construction. This has to land before T7b for exactly that reason: a move into an unwalked `crates/` would leave the ceiling behind.


## Tasks

| ID | Specs | Route | Commit |
| :--- | :--- | :--- | :--- |
| T1 | S1, S2, S3 | inline | `refactor(contract): …` |
| T2 | S4, S5 | inline | `test(engine): …` |
| T3 | S6 | worker (`gentle-ai-worker`) | `a7fb087` |
| T8 | S12 | worker (`gentle-ai-worker`) | `668a2d6` |
| T4 | S7, S5 | worker (`gentle-ai-worker`) | this slice |
| T5 | S8 | worker (`gentle-ai-worker`, died on a network error; verified by the parent) | `908b515` |
| T6 | S9 | inline (docs) | `docs(adr): …` |
| T7 | S10 | umbrella: three slices, listed below | — |
| T7a | S14 | inline | `test(engine): …` |
| T7b | S9 | inline (parent) | `refactor(engine): …` |
| T7c | S10 | inline | the declaration guard and the first publication |

## Slices

| Slice | Tasks | Branch | Lines | Pull request |
| :--- | :--- | :--- | :--- | :--- |
| 1 | T1, T2 | `refactor/engine-boundary-438` | 403 | the contract move and the two ratchets |
| 2 | T6 | `refactor/engine-surface-438` (stacked on slice 1) | 119 | ADR-0007 plus this document |
| 3 | T3 | `refactor/plan-surface-438` | 286 | the plan as a `pub` surface, with the outside-consumer test |
| 4 | T4 | `refactor/warning-sink-438` | see below | the `WarningSink`, plus the ratchet shrinking to zero edges |
| 5 | T5 | `refactor/init-outcome-438` | 1372 | `InitOutcome`, the renderer and nine-case byte-identity |
| 6 | T8 | `refactor/result-surface-438` | 368 | the five derives plus three field types, and the `Bump` wire form |
| 7 | T7a | `refactor/source-budget-crates-438` | 63 | the ratchet reaches every crate before any code moves |
| 8 | T7b | `refactor/cutver-core-move-438` | 667/368, 153 renames | the crate, the move, and the 214 doc citations |
| 9 | T7c | pending | — | `path` + `version`, CI legs, first publication |

Slice 2 is stacked rather than merged into slice 1 because 522 authored lines is past the target, and the seam is real: a decision record reads on its own, and a reviewer of the move does not need to review prose about where the crate will be published.

## Log

L1. "Guarda todo esto en memoria y organiza el orden en el cual vamos a atacar esto porque me parece buena su auditoría." — the audit is adopted as the source, and the order is the one recorded in Engram observation #238.

L2. Phase 0 chosen: "Abrir el issue de fase 0 y empezar la extracción" — issue #438.

L3. Discovery on opening the issue, which changes phase 0's shape: a `crates/cutver-core` that the published binary depends on breaks `cargo publish`, because the crate must exist in the registry first. `cutver.toml` declares exactly one `[[manifest]]` and `cutver-pdk` is outside this pipeline on purpose; a second lockstep-bumped package is rejected by `ConfigError::MultiplePrimaryManifests`. So the audit's "Bajo (3-5 días)" understates phase 0: the API work is cheap, the packaging is a publication decision. Split recorded in S9 and issue #438 half B.

L4. Measured while landing T2: the audit's "4 puntos de acoplamiento a `crate::cli`" is now **one**, because T1 repointed three of them at `src/contract.rs`. The ratchet records `("src/warnings.rs", 1)`. The remaining edges are prose in `src/plugin/diag.rs`, `src/plugin/manager/core.rs` and `src/changelog/render/body.rs`, and the test ignores comments on purpose: counting an explanation as coupling pushes the next author to delete it. S5 rewritten to the measured number.

L5. Packaging decided by the maintainer on 2026-12-03: option A, `crates/cutver-core` published like `cutver-pdk` with its own version and schedule. Recorded in ADR-0007 (S9), which also keeps S10's declaration guard: `path` plus `version`, or `cargo publish` fails after the tag exists.

L6. "Tenemos que trabajar con PR por slice." — recorded as S11: every slice gets its own branch and its own pull request, chained on the previous slice's branch, and the slice map above is what ships together. Applied immediately: the two commits on the first branch became slice 1 (the move, 403 lines) and slice 2 (the decision record, 119 lines), instead of one 522-line pull request.

L7. A correction made before the first pull request, from this repository's own rule: `src/cli/json.rs` was deleted in the first draft, which removes a public path (`cutver::cli::json::{SCHEMA_VERSION, Versioned}`) from a published crate — the break Pillar IV.2 forbids. It is now a `#[deprecated]` forward to `crate::contract`, and the test asserts it forwards instead of asserting it stays gone. One authority, one number, no break.

L8. T3 ran through a worker, which escalated instead of widening its own surfaces: five `Serialize` derives needed field types outside the slice (`preflight::Step`, `semver_bump::Bump`, `exec::command::PublishCommand`). The escalation offered three routes and the decision was **B — narrow T3 to the plan surface**, because S6's purpose is a consumer reading a *plan*, and a derive that drags three more files in belongs to its own review. The remainder is S12/T8, recorded rather than lost. The worker's own proof is kept in the commit message: RED from four distinct compile errors, a differential against `93aba65` showing byte-identical `plan --json`, and `sh scripts/check.sh` PASS.

L9. T4's worker escalated with three routes and the decision was **A**: delete the stale `("src/cli/runner/changelog.rs", 696)` entry from `tests/source_line_budget.rs` — the file fell to 393 because the decomposition was forced by the 400-line ceiling, and that test's own message requires the entry to go in the same change — and accept the recorded delta. B (undo the three decompositions) would re-plan budgets for no review gain; C (thread the sink into `config/discovery.rs`) needs that file decomposed first and belongs to its own slice, not this one.

L10. The delta, stated rather than buried: a document rejected *after* the deprecation scan no longer prints its `warning:` line before the error (exit code unchanged). That is the consequence of the sink owning the dedupe and the engine returning instead of printing. Recorded as S13 with the rule written into `docs/internals/machine-contract-surfaces.md`, because a behaviour change nobody documents is the kind of silent drift the machine contract exists to prevent.

L11. Slice 4's raw diff is large and mostly *moved*: 17 tracked files plus 5 new, but 563 of the new lines are three decompositions the line ratchet forced (`changelog/tests.rs` 339, `loading.rs` 158, `init/scaffold/tests/templates.rs` 66), and the originals shrank by 502. Authored behaviour is the sink plus the threading, and the threading is not separable: the engine's loader cannot take a parameter, so the CLI owns the one sink and every load site must pass it or `cutver open` and `changelog latest --path` quietly stop warning. Stated in the pull request's slice-boundary paragraph rather than pretended away.

L12. T5's delegated run **died on a network error** before reporting, leaving a partial tree. It was measured rather than relaunched blindly: `cargo test --test init_outcome` already passed 7/7 and the gate already read PASS, so the remaining work was verification, not implementation. The parent ran the differential it had asked for.

L13. The first differential attempt reported four differences and **all four were the harness**: it ran each side in its own directory, and `cutver init` prints the absolute path it initialised, so three stdout diffs were the fixture's own name and the `--update` "failure" happened on both sides because the fixture had no `cutver.toml`. Take 2 ran both binaries in the same path rebuilt between sides: identical in seven cases. Take 3 added `--force` and `--update` over a configuration with a deprecated spelling: identical in both, and the deprecated case still prints its warning, which is S7's sink working through the new renderer. Nine cases total, no behavioural difference.

L14. Slice 5 is 1372 authored lines and, like slice 4, is not separable: `run_init`'s signature changes, so the engine and its only caller move together or the tree does not compile. The diff is 168 additions and 369 deletions in the engine (`runner.rs` 389 → 237), plus three new files — the renderer (249), its tests (279) and the external proof (307). Stated in the pull request rather than trimmed by shipping a weaker test.

L15. T8 landed inside the target (368 lines), derives only, with one deliberate decision: `Bump`'s derived wire form is `"Patch" | "Minor" | "Major"` by default, while every JSON surface spells a level `"patch"`. The worker left that as a parent decision instead of inventing the shape, which was right; the answer is `#[serde(rename_all = "lowercase")]`, because two spellings of one concept is the drift #267 exists to prevent and the form becomes a promise once `cutver-core` is published. Nothing existing consumes it, so the wire did not move. Recorded as a follow-up that is *not* S12: `src/cli/doctor/notes.rs` still projects `NotesDrift` by hand into `NotesDriftJson`/`BreakingJson`, now redundant with the derive but shape-identical — cleanup for the slice that owns the doctor projection.

L16. T7 was one row and three jobs, which S11 forbids: "crate creation plus the `path` + `version` guard" cannot be one review at ~400 authored lines, and the ratchet extension has to land **before** anything moves, or the move leaves the ceiling behind in an unwalked `crates/`. Split into T7a (S14, the ratchet), T7b (S9, the move) and T7c (S10, the declaration guard and publication). T7a landed first and alone: `source_files()` now seeds `src` plus every `crates/*/src`, and `every_declared_crate_is_measured` reads `crates/*/Cargo.toml` rather than reusing the walk, so the coverage check cannot agree with a broken walk by construction. Evidence, in order: RED naming `["crates/cutver-pdk"]` before the seed existed; GREEN 4/4 after; then a mutation probe, a 401-line file under `crates/cutver-pdk/src/` that the ratchet named and refused, removed again for green. The claim moved with the code: `CONTRACT.md:180` now says `crates/*/src/**/*.rs` and both pages that describe the ratchet (`docs/internals/local-gate.md`, whose table of situations gained the new one, and `docs/internals/references.md`) say so. T7b is expected to be a *move*, so its slice boundary gets stated the way L11 and L14 did rather than trimmed.

L17. The move. `crates/cutver-core` exists with the engine's fourteen modules; `src/lib.rs` in the root is one `pub use` per module, so `cutver::bump` and `cutver_core::bump` are the same code and no published path disappeared. 216 files changed: 153 renames, 4 additions (`crates/cutver-core/src/lib.rs`, `Cargo.toml`, `templates/RELEASE.md`, `src/cli/tests_support.rs`), 59 modified. The implementation was mechanical, and everything that was not mechanical is the interesting part:

- **`pub(crate)` stops being a permission.** Six items the CLI read became public because a crate boundary is a promise: `ReleasePlan::{warnings, floating_tag_skipped}`, `ReleasePlan::{summary, no_op}`, and `git::{range_args, run_log_checked}` plus the `pub(crate) use` in `git/log.rs` that hid them. This is the audit's "visibility blocks library use" finding arriving from the other side: the CLI is now a consumer of the engine's public API, and anything it reads must be in that API.
- **The test fixture could not cross the boundary.** `init_test_repo` lived behind `#[cfg(test)]` in the engine, so fifteen CLI call sites lost it. It is duplicated into `src/cli/tests_support.rs` rather than published: a fixture builder in the public API of a crate meant for consumers is a cost with no buyer.
- **A compile-time input cannot live outside the crate.** `include_str!("../../../.github/templates/cutver/RELEASE.md")` was the shape S9 did not anticipate: `cargo package` ships only what is under the package directory, so the crate would have compiled here and published as a crate that cannot build. The template moved to `crates/cutver-core/templates/RELEASE.md`; this repository's own copy, which `cutver.toml` and the release workflow render, is now read at run time and compared byte for byte, because the first attempt at that pin compared the embedded copy with itself and passed for the wrong reason.
- **Ratchets that stopped at `src/` would have gone quiet.** `engine_surface`, `no_env_mutation` and `container_build_inputs` each gained the crate roots; `lean_dependency_graph` now reads the engine's manifest for `optional = true` and asserts the root still forwards the single `plugins` switch instead of growing a second one; `scripts/check.sh`'s `cargo tree` step gained `--workspace`, because a tree of the root alone would have measured the CLI and never looked at the crate that owns the optional runtime.
- **The citations moved, the snapshots did not.** 214 `src/<module>` citations across docs, tests and `CONTRACT.md` were rewritten to `crates/cutver-core/src/<module>`; `CHANGELOG.md` and `.github/releases/*.md` were reverted, because they record what shipped and a release note that edits itself is not a record. Known cosmetic cost, stated rather than hidden: 81 rewritten documentation lines now exceed 130 characters, and no check enforces width, so they were not rewrapped by machine.
- **The publication ordering is real, not theoretical.** `cargo publish -p cutver --dry-run` fails with `no matching package named 'cutver-core' found` the moment the dependency declares a `version`, and CI's `Publish dry-run` job is in `CI gate`'s `needs`. Authorized by the maintainer: `cutver-core 0.1.0` is published before this slice's pull request seeks a green gate. T7c keeps the declaration guard (S10) and the release-order documentation.
