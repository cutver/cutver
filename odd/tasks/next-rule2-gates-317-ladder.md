# Next session: rule 2's mutators, the gates guide, #317, and the ladder

Handoff from the session that closed ADR-0006's rule 1 and the first two items of its rule 4 (`main` at
`9bf7ccd`). **Superseded / completed:** rule 2 mutators and #317 measurement landed in PR #426, gate
attestations on releases in PR #427, and the `v0.22.0` / `v0.22.1` ladder shipped. Kept as historical
record.

The three landings of that session, in order: `ba72fe7` (#419, `init --dry-run`), `9386063` (#420, the
two inert keys marked) and `9bf7ccd` (#421, the minimal scaffold).

## State today

| ADR-0006 rule | State |
| :--- | :--- |
| 1 — smaller scaffold, `--dry-run`, `--json` | **Done.** `cutver init` writes the detected `[[manifest]]` entries, `[changelog]`, `[git]`'s release guards, and `[hooks] post_bump = "cargo check --workspace"` for Rust only (PR #421). `--dry-run` and `--json` landed in #419. |
| 2 — `cutver gate add\|remove\|list` in core | **Not started.** No `Gate` variant in `src/cli/args/commands.rs`; `src/bump/exec/guard.rs` only reads `[gates] require`. |
| 3 — `doctor` reads no CI files | Satisfied trivially: no `src/**` reference to a workflow. The adapter half is unbuilt. |
| 4 — honesty before disclosure | **Two of three.** `[project].name` and `[version] strategy`'s two dead values warn as accepted-and-inert (#420). `[plugins.<name>.config]` still waits on #317. |

Also on `main`: `v0.22.0-beta.1` published; `rc.1` and the stable promotion remain.

## What is specified and waiting

### 1. Rule 2's mutators — `cutver gate add`, `remove`, `list`

`src/config/gates` owns the reader; there is no writer. The ADR fixes the shape: surgical edits to
`[gates] require` that preserve comments, key order and formatting (`CONTRACT.md:72` is the standard
this repository already applies to manifest edits), and a **channel-neutral** next-steps block — which
command goes where, in what order, and what the tool will not do for you. The GitHub-shaped YAML is not
this command's business: external dispatch already resolves `cutver-<subcmd>`
(`src/cli/runner/external.rs:8,41`), so `cutver-gh` is where a workflow is written or checked.

Two facts the next-steps block has to state, both learned the hard way and both in the tree:

- `actions/upload-artifact` **skips hidden paths**, so a `[gates] dir = ".cutver/attestations"` needs
  `include-hidden-files: true` on the upload step or the artifact is empty and the job fails
  (`.github/workflows/release.yml:685-690`, and the comment there says why).
- This repository's own workflow pins the publish job's exact `needs:` line
  (`tests/release_pipeline_contract.rs:824-835`, assertion at `:832`, the list at `:31`), so adding a
  job to a workflow **fails `cargo test`** until the pin names it. A guide that hands someone a job and
  not this sentence produces a red preflight and no release.

The guide itself does not exist: `.github/releases/v0.22.0-beta.1.md` names the gap under its
documentation section. It belongs next to the gate channel documentation, and its subject is the wiring,
not the keys.

### 2. The gates guide

Same work as above, stated separately because it can land alone: a page that takes a project from
`[gates] require = ["smoke"]` to a green release, naming the two traps above and the order
`attest` → `publish --require-gate`. The reference pages that describe the keys already exist.

### 3. #317 — the decision, not the task

`[plugins.<name>.config]` is parsed and never delivered: the envelope carries four fields
(`crates/cutver-pdk/src/invocation.rs:15-24`) and the accessor's three callers only test presence. Three
routes, each with its measured cost, are written in `odd/tasks/next-317-and-adr-0006.md`; the one thing
that changed since is that the **inert route is now expressible**: `DeprecationKind::Ignored { reason }`
exists (`src/config/deprecations.rs`), so marking the table costs one row plus a `doctor` sentence, with
no new machinery.

The contradiction that must be settled first is still open and still needs a repository that is not this
one: whether the published `github-publish` reads `cutver.toml` through its `filesystem = ["."]` grant.
The guide and a contract test say `config.draft` is effective; the reference and `cutver.toml` say the
host never delivers the table. Both cannot hold.

### 4. The ladder

`v0.22.0-alpha.1` → `v0.22.0-beta.1` are published. What remains is `rc.1` and the promotion:
`cutver bump --channel rc` then `--channel stable` on the rc, with release notes per rung
(`.github/releases/<tag>.md`, the two-register convention). `odd/tasks/gate-attestation-gaps.md` holds
three improvements in their order: attach `smoke.json`/`smoke-plugins.json` to the release, then say what
an unsigned verdict means, then consider signing — attaching without the sentence teaches a reader to
trust the wrong thing.

## Settled — do not re-litigate

- **`examples/cutver.toml` does not track the scaffold.** It is the hand-written worked example of the
  full surface (three manifests, artifacts, gates, `[publish] commands`) and `tests/example_config.rs`
  loads it. The generated shape has its own page, `docs/reference/configuration.md`.
- **`[publish] push` keeps its `false` default.** A scaffold that pushes is a network side effect nobody
  asked for, and flipping a loader default would change every existing project.
- **A scaffolded project adds by hand** what it wants past a first release: `[preflight]` steps,
  `[publish] push = true` and its commands, `[[artifact]]`, `[gates]`, `[git] floating_major_tag`.
- **The two inert keys are marked, not removed and not made effective**, and the reason is recorded in
  `docs/reference/configuration.md` § Deprecated Keys.
- **The Rust `post_bump` hook is part of rule 1**, not an exception to it: `Cargo.lock` records the
  package version and `require_clean_tree` refuses the next release over the lockfile the last one left.
  Removing it again re-creates a self-contradicting scaffold.

## Rails

- **Source ceiling 400** with a ratchet that may only shrink (`tests/source_line_budget.rs:24,28-42`).
  `src/init/scaffold/tests.rs` is at 397: any test added there needs a line freed elsewhere first.
- **Documentation ceiling 200**, mirrored in `ci.yml`: `docs/reference/plugins.md`,
  `docs/internals/machine-contract-surfaces.md` and `docs/guides/getting-started.md` all sit at 199, so
  any edit to them is net-zero or a shrink (`tests/ci_workflow_contract.rs`).
- **`src/cli/args/tests.rs` is allowlisted at 738 and may not grow**; a new flag is pinned through the
  binary in an integration suite instead.
- **Invisible on a Windows host**: `tests/e2e_init.rs`, `tests/e2e_bump.rs`, `tests/e2e_doctor.rs`,
  `tests/e2e_lifecycle.rs` and the plugin suites are `#![cfg(unix)]`. The cross-platform carriers for
  `init` are `tests/init_scaffold_minimal.rs`, `tests/attest_init_json.rs` and
  `src/init/scaffold/tests.rs`; "0 tests executed" is unverified, never green.
- **`sh scripts/check.sh` cannot run one step here**: `clippy (x86_64-unknown-linux-gnu, plugins
  feature)` needs `x86_64-linux-gnu-gcc` for `zstd-sys`. It is reported as not run; CI runs it.

## Log

**L1** (user, verbatim): «CUANDO TERMINE, COMMITS, PUSH Y pr Y SI PASA VERDE MERGEA. lUEGO, DEJA TODO
READY PARA SEGUIR EN OTRA SESSION CON LO QUE FALTA»

**L2** (the decisions this session took that shape what is left): `[project] name` and `[version]
strategy`'s dead values are **marked inert** rather than removed or made effective («Marcarlas inertes
(la ruta barata)»); the scaffold is **minimal with one Rust-only exception**, the `post_bump` hook,
because the guard it ships demands a clean tree (`DALE` authorized rule 1).

**L3** (how the state was produced): every `path:line` above was read on 2026-11-29 from `main` at
`9bf7ccd`, the squash commit of PR #421; the workflow facts were re-verified in the same pass, not
carried over.
