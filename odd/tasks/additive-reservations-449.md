# Feature: reserve the additive shapes before the v1.0.0 freeze (#449)

Three shapes the four product lines need do not exist yet. Freezing the contract (#346) without them locks a contract that cannot grow without breaking it, so all three land now — present, optional and inert — and every later addition stays additive. Parent issue: [#449](https://github.com/cutver/cutver/issues/449). Phase 0 (#438) closed with the engine in `crates/cutver-core 0.1.0`, published and re-exported by the binary.

## Specs

S1. `cutver plan --json` carries `packages` as an **optional** key: absent for a repository with a single manifest, so the bytes of every plan the tool writes today are unchanged and `schemaVersion` stays `1`. Issue #449, verbatim: "optional `packages` in `plan --json` without moving `schemaVersion`". The wire shape is decided: `Option<Vec<PackagePlan>>` with `skip_serializing_if = "Option::is_none"`. A present-but-empty array is **not** this spec, because it adds a key to every plan the tool writes today, and that is exactly the break the reservation exists to avoid.
S2. `Attestation` gains `timestamp`, `artifacts` and `signature`, each optional and each skipped when absent, and an attestation written by the binary as it stands today still parses and re-serializes **byte-identically**. Issue #449, verbatim: "optional `timestamp`/`artifacts`/`signature` on `Attestation` with `skip_serializing_if`, shape only, crypto stays out of the lean graph". The crypto half is a later phase: no verification, no key material, no new crate, and `tests/lean_dependency_graph.rs` does not grow a line.
S3. `cutver_core::policy` exists with a serializable `PolicyVerdict`, and the four guards — clean tree, `--require-gate`, `[gates] require`, `--resume --commit` — answer through it with **behaviour unchanged**. Issue #449, verbatim: "a `cutver_core::policy` skeleton with a serializable `PolicyVerdict` that the four scattered guards answer through, behaviour proven by differential". The evidence is a differential against the previous binary over the four surfaces, not a reading of the diff.
S4. No manifest gains a dependency and `Cargo.lock` gains no crate: `cargo tree --locked --workspace --no-default-features -e normal` is unchanged by all three tasks. The core's lean graph is part of what a published engine promises.
S5. The documentation moves with each field. `docs/internals/machine-contract.md` states the `packages` rule and the `schemaVersion` rule it defers to (`docs/internals/machine-contract-surfaces.md` owns that number), and the attestation pages named in #449 owe one sentence per reserved field, each saying it is reserved and inert.
S6. Issue #449, verbatim: "Each item ships as its own pull request, at most ~400 authored lines, per the slice rule #438 already followed". One branch per slice, from a fresh `origin/main`, never chained on a merged branch; `--admin` is not a way past a required check.

## Tasks

| ID | Specs | Route | Commit |
| :--- | :--- | :--- | :--- |
| T1 | S1, S5 | inline | `2416076` |
| T2 | S2, S5 | inline | `288a9d5` |
| T3 | S3, S4, S5 | worker (`gentle-ai-worker`) | `feat(policy): …` |

T1 first: smallest, self-contained, and it establishes the byte-identity test the other two reuse. T2 second: the fixture round-trip is the same technique as T1's byte comparison, applied to a record instead of a plan. T3 last: the only task that touches control flow across four call sites, and its evidence is a differential, so it wants the whole tree quiet.

T3 is the one routed to a worker: four call sites, a new module and a differential harness are more than a parent should type inline at the end of a long session. T1 and T2 are narrow enough that delegating would cost more than it saves.

## Slices

| Slice | Tasks | Branch | Pull request |
| :--- | :--- | :--- | :--- |
| 1 | T1 | `feat/449-optional-packages` | the optional `packages` key, with the byte-identity proof |
| 2 | T2 | `feat/449-optional-attestation-fields` | the three optional fields, with the fixture round-trip |
| 3 | T3 | `feat/449-policy-skeleton` | `PolicyVerdict` and the four guards, with the differential |

## Log

L1. "bien abre el issue para la fase 1" — the scope is issue [#449](https://github.com/cutver/cutver/issues/449), opened the same session through `.github/ISSUE_TEMPLATE/feature.yml` with the `enhancement` label and confirmed by read-back. The three items, their acceptance criteria and their constraints are quoted from that issue above rather than re-derived, because the issue is what the maintainer asked to open.

L2. "pero escribe el documento ahora y todo lo necesario a ahora para solo empezar cuando abra la otra session" — this document, the slice map and the Engram mirror were written at the end of the same session with **no source change**: no branch, no test, no `Cargo.toml` edit. The tree was `main` = `5df7ac1`, clean and in sync, when this file was added.

L3. Preparation notes that decided the shape of S1, recorded here so the next author does not relitigate them. `ReleasePlan` lives at `crates/cutver-core/src/bump/plan.rs`, and `warnings` and `floating_tag_skipped` there are already `pub` since T7b of #438. The attestation type's path was not verified while writing this document: find it with `grep -rn "struct Attestation" crates/cutver-core/src` before T2 and record it here. `crates/cutver-core/src/bump/plan/guards.rs` is one of the four guard sites; the other three are found by grepping `require-gate`, `gates.require` and `resume`. The wire-shape argument in S1 was written as a recommendation and is now a decision: see L4.

L4. The two open decisions were taken on 2026-12-04 with the recommendation that was already written into this document and Engram #242. **S1's wire shape**: absent over a present-but-empty array, `Option<Vec<PackagePlan>>` with `skip_serializing_if`, because the byte-identity requirement in S1 is what decides it — an empty array is a new key on every plan the tool writes today. **The Windows timing flake** in `crates/cutver-core/src/plugin/driver/process/tests/bounds.rs`: its own bug issue with the measurements, fixed in its own slice rather than folded into the freeze, because until it is fixed every pull request between here and the freeze risks a fifteen-minute red leg for a machine-speed difference.

L5. T1 shipped as `2416076` on `feat/449-optional-packages` (178 authored lines). `ReleasePlan` sat exactly at the 400-line ceiling, so the move was not optional: the document's helpers (`relative`, `serialize_version`, `serialize_preflight`) and the reserved entry went to `bump/plan/document.rs`, one module for the document's shape. Evidence. `tests/plan_surface.rs` names `PackagePlan` and asserts `plan.packages.is_none()` and the absent key — it **failed to compile** before the change, which is the only RED an additive shape can have; `tests/e2e_plan.rs` pins that the printed document carries no `"packages":` key, and passed *before* the change too, so it is a regression pin and not a claim of new behaviour. Differential against the `f4cfa89` binary, both over the **same** fixture path: `plan --json patch`, `plan --json minor`, `plan patch`, `bump --dry-run --json patch` and a blocked plan are byte-identical in stdout and stderr with identical exit codes. `sh scripts/check.sh`: 9 passed, 0 failed, 1 not run here (`clippy (x86_64-unknown-linux-gnu, plugins)` needs `x86_64-linux-gnu-gcc`). The first gate run failed on `cargo fmt --all --check`; the fix was formatting, not behaviour.

L6. S5 was discharged in `docs/internals/machine-contract.md` alone, in a new `## Keys held in reserve` section that states the absent-not-empty rule and defers the number to `docs/internals/machine-contract-surfaces.md` as S5 requires. That page was **not** touched: it sits at 199 of its 200-line ceiling, so the per-package bullet it deserves needs a separate slice that trims something first.

L7. T2 shipped as `288a9d5` on `feat/449-optional-attestation-fields` (156 authored lines). The type lives at `crates/cutver-core/src/config/gates/store.rs:28`, 180 lines before this change and there is room, so no module move was needed this time; `record` is the only construction site, so all three fields are set to `None` in one place and no caller changed. Reserved shapes: `timestamp` is a string in RFC 3339 (the day-granular `verified_at` stays untouched), `artifacts` is `Option<Vec<ArtifactDigest>>` with `{path, filename, size: u64, sha256}`, and `signature` is `Option<AttestationSignature>` with `{scheme, value}` — the scheme named so a verifier can refuse one it does not implement.

L8. T2's evidence, and one honest limit. The stored fixtures (`tests/fixtures/attestations/ci-with-run.json`, `security-without-run.json`) were written by the **base** binary through `cutver attest` in a scratch repository and copied verbatim; `tests/attestation_reserved_fields.rs` parses each, asserts the three fields are unset, and re-serializes to the exact stored bytes. The pin was run **green before** the change (same file, without the new names) and then failed to compile with `no field timestamp on type Attestation`, which is the RED an additive shape has. Differential against `f4cfa89` over the same fixture path: the attestation file, `attest --json` stdout and stderr, `gate list --json --commit` and `plan --json patch` with an attestation present are byte-identical. Gate: 9 passed, 0 failed, 1 not run here. `docs/reference/cli.md` was left alone because it sits at its 200-line ceiling; `docs/internals/machine-contract-release-tail.md` gained the three reserved keys in the section that enumerates the file's keys (175 → 183 lines).
