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
  rolling issue. Commit: `ci(release): audit published tags for release notes`.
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
