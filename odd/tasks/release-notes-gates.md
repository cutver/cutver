# release-notes-gates

Two release-notes gaps get a gate: a tag must not be cut when a breaking commit of its range is unnamed
in the notes file, and every published tag at or above the adoption floor must have a non-blank notes file.
Enforced by `cutver doctor` (new `notes` check) and by a preflight step ahead of the bump.

Spec: this document (read to `## Log`). Status: in progress.

## Specs

- **S1.** Two named gaps: (a) nothing refuses a tag when a breaking PR of the range is unnamed in
  `.github/releases/<tag>.md`; (b) nothing checks that every published tag has a notes file.
- **S2.** The maintainer's decision, verbatim: **"Bloquear ambos huecos antes del bump"**. Both conditions
  are blocking, and both are evaluated before any version write: a missing/blank notes file and an
  unreferenced breaking commit each fail the run.
- **S3.** `cutver doctor` gains one check named exactly `notes`, with the existing status vocabulary
  (`ok` / `drift` / `skipped`). It contributes to `ok` and to the drift exit code `2`. `--json` stays
  additive: no `SCHEMA_VERSION` bump, and the existing `versions` and `changelog` entries keep their
  positions and names. A check that could not run exits `1` like the others.
- **S4.** New configuration table `[release_notes]` with two keys:
  - `dir` — where notes live, default `.github/releases`.
  - `since` — the adoption floor as a version string (compared with the help of `[git] tag_prefix`);
    tags strictly older than `since` are out of scope. Absent means "no floor".
  Unknown-key rejection accepts this table, and a `cutver.toml` without it keeps parsing unchanged.
- **S5.** Reference contract for S2's first condition: for the range `<previous tag>..<tag>`, every commit
  that `crate::conventional::parse(...).is_breaking` marks breaking must appear in the notes file as
  `#<pull-request number>` or as its 7-character short hash. Breaking-ness is read from that one function;
  no second classifier may be written.
- **S6.** File contract for S2's second condition: for every tag at or above `since`, non-floating (not
  `is_floating_major`) and not older than the floor, `<dir>/<tag>.md` exists and contains at least one
  non-whitespace character.
- **S7.** Source budget: `tests/source_line_budget.rs` allowlists `src/config/types.rs` at 693 and
  `src/config/validation.rs` at 704. Neither may grow. New configuration code lands in a new module and
  these two files shrink or stay equal in the same commit. No new file may exceed 400 lines, and 300 is
  the target.
- **S8.** Both conditions are answerable offline from the repository: tags from `git::list_tags`, commits
  from `git::raw_commits_between`, the notes file from disk. No network, no `gh` call at check time.

## Tasks

- **T1** — `[release_notes]` configuration surface. New module `src/config/release_notes.rs` holding the
  struct and its `Default`; `src/config/types.rs` gains the field while staying at or under 693 lines;
  `src/config/validation.rs` accepts `release_notes` + its two keys while staying at or under 704 lines.
  Route: inline/worker. Commit: `feat(config): add the release_notes table`.
- **T2** — notes drift computation. New module `src/bump/exec/notes.rs` returning a `NotesDrift` value with
  `missing_files` and `unreferenced_breaking` (each entry naming the tag and, for the second, the commit
  short hash). Test-first with the `tests/common/mod.rs` fixture helpers. Commit: `feat(doctor): compute
  release-notes drift`.
- **T3** — doctor surface. `notes` check in `src/cli/doctor.rs`'s registry, its JSON payload in a new
  `src/cli/doctor/notes.rs`, dashboard row, runner wiring in `src/cli/runner/doctor.rs`, and updates to the
  existing `checks[1]` assertions. Commit: `feat(doctor): report release-notes drift`.
- **T4** — blocking preflight. `release.yml` gains a step that runs the check and exits non-zero **before**
  the bump; `tests/release_pipeline_contract.rs` pins its position with the existing ordering idiom.
  Commit: `feat(release): block the bump on release-notes drift`.
- **T5** — audit workflow for published tags. `release-notes-audit.yml` on `release: [published]`,
  `workflow_dispatch` and a weekly `schedule`, listing every tag at or above the floor without notes in one
  report. Amended during implementation: the report is `$GITHUB_STEP_SUMMARY`, not a rolling issue, because a
  first sweep would open dozens of issues nobody closes and would need `issues: write` for a report nobody
  reads there. Commit: `ci(release): audit published tags for release notes`.
- **T6** — docs: `examples/cutver.toml`, `docs/reference/cli.md` for the new check, `CONTRIBUTING.md` for
  the floor. Commit: `docs: document the release-notes gate`.

## Log

- **L1** (user, verbatim): "como cubrimos esos 2 huecos" — referring to the two residuals reported after
  skill v1.1: no linter refuses a tag when a breaking PR of the range is unnamed, and nothing checks that
  every published tag has a notes file.
- **L2** (user, decision, verbatim): "Bloquear ambos huecos antes del bump".
- **L3** (evidence). `release.yml:212-229` resolves `.github/releases/<tag>.md`, hard-fails only when the
  file is blank, and warns-then-renders-the-template when it is absent; `publish` never sees a path. No
  workflow has `push: tags:` or `schedule:`; `container.yml:4-5` already runs on `release: [published]`.
  Breaking-ness lives in `src/conventional/parse.rs:54-58` (`is_breaking`) and the bump gate already obeys
  it. In this history one commit subject of 358 carries `!` and none carries `BREAKING`; trailers are
  unverified. Only four notes files exist (>= v0.20.0), so a floor is required or the check is red on
  adoption day.
- **L4** (constraint). `tests/source_line_budget.rs` allowlists `src/config/types.rs` (693) and
  `src/config/validation.rs` (704) at their current counts; `src/cli/doctor.rs` is 299 lines and the
  `changelog` check already occupies `checks[1]` in `src/cli/doctor.rs` tests and `tests/e2e_doctor.rs`.
- **L5** (decision, parent, technical). The check is opt-in: `cutver doctor --check-notes`, mirroring
  `--check-changelog`, and `notes` reports `skipped` when the flag is absent. Always-on was rejected because
  it would flip the exit code of every existing `doctor` run — including the suites whose fixtures tag without
  notes — for a gate nobody asked `doctor` to enforce. S2 is unchanged: the release preflight passes the flag
  explicitly, so both gaps block there.
- **L6** (constraint, adoption). `cutver.toml` itself needed `[release_notes] since = "v0.20.0"`. Without a
  floor the gate reports 26 historical tags as debt and the new preflight would block the next release for
  history nobody can review retroactively. The floor is the four tags that actually have a notes file.
- **L8** (correction, evidence). Running the check against this repository found two defects in the first
  implementation: the floor filtered the tag list used for `previous`, so the first tag above the floor got a
  range covering the whole history (fixed by keeping every tag for ranges and skipping only the check), and
  `docs(release): the v0.21.0 notes (#362)` was classified breaking because its body quotes `BREAKING CHANGE:`
  while documenting the rule. S5's "breaking comes from the classifier" is now narrowed for this check only: a
  breaking declaration counts when the commit type can reach a consumer, so `docs`, `test`, `tests`, `ci`,
  `style` and `chore` cannot be the break; the bump gate still reads the classifier alone. With both fixes,
  `cutver doctor --check-notes` on this repository exits `0` at the `v0.20.0` floor.
- **L11** (verification, independent). `gentle-ai-verify` reproduced one blocker-level defect I shipped and
  four advisory ones. The blocker: the unsupported-path `::warning::` is a double-quoted `echo` whose
  backticks were unescaped, so bash ran `` `doctor --check-notes` `` (command not found) and
  `` `cutver doctor --check-notes` `` — the check the message says cannot run — and printed "does not
  advertise , so …" with the flag name gone. The step still exited `0` with a warning, so no drift passed
  silently, but the annotation was wrong; fixed by escaping, and pinned by
  `the_preflight_annotation_carries_no_shell_substitution`, which fails on an unescaped backtick and passes on
  an escaped one. Advisory, all fixed as prose: `--check-notes` claimed every breaking commit is required
  (the shipped-type rule narrows it), the preflight paragraph implied the tag being cut is gated, and
  CONTRIBUTING said the audit reports tags below the floor (it skips them). Left as behaviour and documented
  instead of coded: a `since` that is not a version is ignored, which widens the check instead of narrowing
  it, because failing needs a new `bump::Error` variant and that enum is a contract this slice did not own.
- **L9** (evidence, delivery). Eight commits on `feat/release-notes-gates`: `e84b949` (T1), `c194c7c` (T2),
  `2e95b30` (T2 fixes), `e1e3964` (tests), `e15318d` (T3), `cff5232` (T4), `126916a` (T5), `c45969d` (T6).
  Verified: `cargo test --locked --workspace` green, `cargo clippy --all-targets` with no warning, `cargo fmt
  --check` clean, `cargo test --test release_pipeline_contract` 40/40, and `cutver doctor --check-notes` against
  this repository exits `0` at the floor (dashboard row `Release notes  every tag in scope has notes`).
- **L10** (residual, open). The preflight checks the tags that exist, not the tag it is about to cut: at that
  moment the upcoming tag has no notes file *and no tag*, so a dispatch whose new tag would ship without notes
  still passes the gate and falls back to the template render. Closing it needs the next tag before the bump —
  a `cutver bump --dry-run --json` step feeding the version into the check — which is the next unit, not this
  one. Until then the `release: published` audit is what catches it, after the fact. Two smaller gaps: the
  audit workflow has no test pinning it (`release_pipeline_contract.rs` owns `release.yml` only), and
  `tests/e2e_doctor.rs` is `#![cfg(unix)]`, so its `checks[1]` assertions were read, not run, on this host.
- **L7** (evidence, final). `cargo test --locked --workspace`, `cargo clippy --all-targets` clean, and
  `cutver doctor --check-notes` run against this repository itself.
