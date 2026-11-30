# adr-0006-closure

Close ADR-0006's four rules so `0.22.0` can ship stable: the last honesty item (`[plugins.<name>.config]`),
rule 2's mutators (`cutver gate add|remove|list`), rule 3's adapter half as a readable template plus the steps
the mutator prints, and the citation/status sweep the ADR accumulated while it waited.

Spec: this document (read to `## Log`). Status: in progress.

## Specs

- **S1.** `[plugins.<name>.config]` is documented for what it is, measured on 2026-11-30: the host does **not**
  deliver the table in the invocation envelope (four fields, `crates/cutver-pdk/src/invocation.rs`), and the
  published `github-publish` plugin reads `cutver.toml` itself through its `filesystem` grant
  (`cutver/plugins:plugins/github-publish/src/config.rs`, `load_config(root_dir, …)`). So the table is neither
  inert nor host-delivered: it is a plugin-read convention. The reference page, `cutver.toml`'s comment and
  `docs/reference/plugins.md` say that, and nothing calls it dead. No code changes.
- **S2.** `cutver gate add <NAME>`, `cutver gate remove <NAME>`, `cutver gate list` edit only
  `[gates] require` in `cutver.toml`. They preserve every comment, key order, blank line and formatting the
  file already has (the `CONTRACT.md` standard the manifest editors already meet), and they create the
  `[gates]` table only when `add` needs it. `add` of a gate already present, and `remove` of one absent, are
  refusals with a named exit code, not silent no-ops. `list` reports the declared gates and, when a `[gates]
  dir` is declared, whether each has an attestation for a given commit.
- **S3.** Each mutator ships `--json` and an enveloped failure (`schemaVersion` first, `error` object with
  `code`, `exitCode`, `message`), the rule 4 requirement: a primitive nobody can read is not composable.
  `--dry-run` on `add`/`remove` prints the exact bytes it would write and writes nothing.
- **S4.** `add` and `remove` print a channel-neutral next-steps block: which command goes where, in what order
  (`attest` → `publish --require-gate`), what the tool will not do, and the two traps measured in this
  repository — `actions/upload-artifact` skips hidden paths, so a `[gates] dir` under `.cutver/` needs
  `include-hidden-files: true`; and a workflow that pins a job list fails its own contract test until the pin
  names the new job. Channel-neutral means no vendor file format is emitted: the core prints steps and a path
  to a template, never YAML.
- **S5.** A readable GitHub Actions template lives in the tree and is the adapter half of rule 3:
  `examples/github-actions-gates.yml`, one file a user copies, carrying the gate steps in the order the block
  names and the two traps as comments. It is versioned with the release and named from the next-steps block
  the mutators print. The core reads no workflow file (rule 3's first half stays true).
- **S6.** A guide takes a project from `[gates] require = ["smoke"]` to a green release: the order
  `attest` → `publish --require-gate`, the template, the two traps, and what an attestation is not (an
  unsigned record anyone can forge).
- **S7.** The sweep: the ADR's stale statements are corrected (`:50-52` says `publish`/`attest`/`init` reject
  `--json`, false since #404; `:73-74` "neither exists today"; `:31-34` cites
  `tests/release_pipeline_contract.rs:20-32` where the pin now lives elsewhere), its status note records the
  four rules' real state, and `odd/tasks/machine-surface-release-tail.md:5` stops saying ADR-0006 blocks it.
  `Status: proposed` and the review date are the maintainer's to change and are left untouched.
- **S8.** Rails: source ceiling 400 with a ratchet that may only shrink; `src/cli/args/tests.rs` is allowlisted
  and may not grow, so a new flag is pinned through the binary in an integration suite; documentation ceiling
  200, and `docs/reference/plugins.md`, `docs/internals/machine-contract-surfaces.md` and
  `docs/guides/getting-started.md` sit at 199, so edits there are net-zero or shrink.

## Tasks

- **T1** — S1: the plugin-config truth, in `docs/reference/configuration-tables.md`,
  `docs/reference/plugins.md`, `cutver.toml` and the ADR's status note. Route: inline. Commit:
  `docs: describe [plugins.<name>.config] as the plugin's own`
- **T2** — S2-S4: the mutators. `src/cli/args/` (the `gate` subcommand), a new `src/config/gates/edit.rs` over
  `toml_edit`, the runner and its JSON, `docs/reference/cli.md`, and `tests/gate_mutators.rs`. Test-first on
  the edits that preserve formatting. Commit: `feat(gate): add, remove and list [gates] require`
- **T3** — S5-S6: the template and the guide. Commit: `docs: guide a project through the gate channel`
- **T4** — S7: the sweep. Commit: `docs: correct what the ADR and its neighbours still claim`

## Log

- **L1** (user, verbatim): «Hay que terminar todo lo pendiente de una buena vez, la v0.22.0 stable no sale
  hasta estar todo lo que pueda afectar a un usuario, iremos incrementando el rc ameida que tengamos que sacar
  nuevas versiones».
- **L2** (user, decisions, this session): `[plugins.<name>.config]` — "Qué conviene más?" after the evidence,
  answered by the parent as S1's documentation route; the adapter — "Plantilla legible + pasos que imprime
  `gate add`"; the rc cadence — "Un rc.2 al cerrar el lote completo". Verbatim option chosen for the adapter:
  "Plantilla legible + pasos que imprime `gate add`".
- **L3** (evidence). `toml_edit = "0.23"` is already a dependency (`Cargo.toml:25`) and `src/manifest/` edits
  through it, so S2's formatting preservation has a proven tool. `docs/reference/configuration-tables.md:126-137`
  and `cutver.toml:76-78` carry the false claim; `docs/guides/plugin-github-publish.md:60-62` and
  `tests/release_pipeline_contract.rs:448-460` carry the true one; the deciding read is
  `cutver/plugins:plugins/github-publish/src/config.rs` (2026-11-30).
- **L4** (decisions, parent, technical — these are settled, do not re-litigate). **The surface widened by
  `src/cli/machine.rs`, and only for the `wants_machine` arm**: `Commands::Gate` makes that exhaustive match
  non-exhaustive, and it is the only place that decides whether an invocation asked for machine output, so
  `--json` cannot select the enveloped failure channel without it. **A gate refusal carries
  `error.code = "config"`**, reusing `FailureCode::Config`: an undeclared or already-declared gate is a
  `cutver.toml` problem, and the machine contract's code list is a value set every consumer already handles —
  a new one buys nothing and costs a documented surface everywhere it is enumerated. **The template is
  `examples/github-actions-gates.yml`**, not a markdown under `.github/templates/cutver/`, which holds the
  changelog template a release renders; a workflow a user copies is a different artifact and sits next to
  `examples/cutver.toml`.
- **L5** (evidence, T2's RED). `tests/gate_mutators.rs` is in place before the implementation, 12 tests, all
  failing against `error: unknown subcommand 'gate'` (clap falls through to the external `cutver-gate` search).
  They pin exit code, stdout, stderr and the file's byte-identity for every refusal and every rehearsal —
  including the three legal spellings of a `require` array, so a no-op edit cannot reformat a file.
- **L6** (evidence, delivery). T1 `5ab3330` (the plugin-config truth), the mutator decisions `9843b55`,
  T2 `f4205ec`, T3 `104f88a`, and T4 in this record. Observed on the batch: `tests/gate_mutators.rs` 12/12
  (RED before the implementation: 12 failing on `unknown subcommand 'gate'`), `cargo test --locked
  --workspace` 987 passed, `cargo clippy --all-targets` clean, `cargo fmt --check` clean,
  `tests/release_pipeline_contract` 42/42, `source_line_budget` and `ci_workflow_contract` green, and
  `sh scripts/check.sh` PASS (9 passed, 0 failed, 1 not run here — `clippy` for
  `x86_64-unknown-linux-gnu` with plugins needs a cross gcc this host lacks; CI's ubuntu legs run it). One
  transient failure on a first gate run: four `plugin::driver::process::tests::bounds` timeouts under host
  load; the module alone passed 6/6 and the full gate passed on the next run, so it is recorded as a flake,
  not a defect.
- **L7** (residuals, open). `docs/reference/cli.md` is at exactly 200 lines and
  `src/cli/args/commands.rs` at 399: the next edit to either needs room made first. `cutver gate list
  --commit` does not validate the value it is given — a short sha or a tag reports "no attestation" and is
  echoed back, because the brief makes `list` never refuse. The template's freshness is nobody's check: rule
  3's re-render idea went with the `cutver-gh` binary this delivery replaced, and the guide says so.
- **L8** (incident, the rc.2 dispatch). The first `v0.22.0-rc.2` dispatch was refused in `Check & Version` by
  the #307 guard: `the minor release over 'v0.22.0-rc.1..HEAD' declares no compatibility decision`. The range
  was additive — a new subcommand family, extra release assets and a documentation correction — and nobody
  had declared that, because the declaration requirement reads the range being released, not the notes. The
  declaration is a git trailer, so it has to reach `main` inside the commit that lands: with a squashed pull
  request that means the merge message itself. `v0.22.0-rc.1` did not hit this because its range began at a
  tag whose commits carried their own declarations; a range with none is refused, which is the rule working.
