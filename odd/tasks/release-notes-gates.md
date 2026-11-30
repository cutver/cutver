# release-notes-gates

Two release-notes gaps get a gate: a tag must not be cut when a breaking commit of its range is unnamed
in the notes file, and every published tag at or above the adoption floor must have a non-blank notes file.
Enforced by `cutver doctor` (new `notes` check) and by a preflight step ahead of the bump.

Spec: this document (read to `## Log`). Status: done — T7-T9 shipped as #424.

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
- **S9.** The tag a bump is about to cut is gated too, which is what L10 left open. When `cutver.toml`
  declares `[release_notes]`, `cutver bump` refuses **before anything runs or is written** — ahead of the
  `[preflight]` commands, the plugin `on_pre_bump` hook and the `pre_bump` hook — unless
  `<dir>/<next tag>.md` exists and is non-blank, and every breaking commit of
  `<previous existing tag>..HEAD` that S5/L8 puts in scope is named in it. The two rules are the same code
  the `notes` check runs, not a second classifier. A pending version below `since` is out of scope, like
  any other tag. A configuration with no `[release_notes]` table keeps bumping exactly as before.
- **S10.** Declaring the table is what opts a project into S9; a defaulted `ReleaseNotes` must gate nothing,
  because `Config::default()` is what every fixture and every existing caller already holds. The presence
  bit lives in `src/config/release_notes.rs` and is set by that table's own `Deserialize`, since
  `src/config/types.rs` sits at its 661-line ceiling (`tests/source_line_budget.rs`) and may not grow.
- **S11.** `cutver bump --dry-run` runs the S9 gate as well: the check spawns nothing and writes nothing,
  so a rehearsal that cannot fail for the reason the release would fail is a rehearsal that lies. The
  outcome is reported as a `bump::Error` variant carrying the project's message contract
  (what happened, `Where:`, `Fix:`).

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
- **T7** — the upcoming tag is gated (S9-S11). `src/config/release_notes.rs` gains the presence bit;
  `src/bump/exec/notes.rs` factors the per-tag rule so the existing check and a new `pending_notes` share
  it; `src/bump/exec/pipeline.rs` calls it ahead of the preflight and the hooks; `src/bump/types.rs` gains
  the refusal variant. Docs: `docs/reference/cli.md`, `docs/reference/configuration-tables.md`,
  `CONTRIBUTING.md`, `examples/cutver.toml`, `cutver.toml`, `docs/reference/cli-tools.md` (its "the tag about
  to be cut has no file and no tag yet" line stops being true) and `release.yml`'s step comment.
  Commit: `feat(bump): refuse a release whose own notes are missing`.
- **T8** — `release-notes-audit.yml` has no test (L10). A contract test pins its triggers, that it runs the
  `notes` check, and that it asks for no `issues: write`. Commit: `test(ci): pin the notes audit workflow`.
- **T9** — `tests/e2e_doctor.rs` is `#![cfg(unix)]`, so its `checks[1]` assertions never ran on this host
  (L10). Settled as a recorded reason instead of a lift (L14): the gate is the whole e2e suite's host
  policy, and CI runs those files on its Linux and macOS legs. No code change.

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
- **L12** (decision, parent, technical; supersedes L10's "next unit" shape). L10 proposed feeding the upcoming
  tag into the check from a `cutver bump --dry-run --json` step in `release.yml`. Rejected on evidence: that
  plan runs the version planner twice, loads the plugin manager twice, dispatches `on_pre_bump` before the
  real bump, and would parse the machine surface in shell (`tail -1 | jq -r .tag`) where a runner without
  `jq`, or any stdout above the JSON, silently yields an empty tag — the third outcome the existing probe
  comment forbids ("a drift that passes"). `cutver plan --json` was rejected too: `src/bump/plan.rs:157`
  refuses plugin-driven version/changelog/manifest, so the workflow would stop working in exactly the
  projects that delegate the version. Instead the gate lives in the bump pipeline, after
  `plan::ReleasePlan::prepare` (the tag is already computed there) and before `preflight::run`, the plugin
  pre-bump and the hook. One code path for CI and for a local `cutver bump`, no shell parsing, no second
  planner run. Consequence accepted: the gate holds for whoever cuts the release, so this repository needs
  `.github/releases/<tag>.md` committed before the next dispatch, which is the convention the audit workflow
  already assumes.
- **L13** (evidence, constraint). `tests/source_line_budget.rs` allowlists `src/config/types.rs` at 661 and the
  file is at exactly 661 lines, so the opt-in bit cannot be a field there; `src/config/release_notes.rs` is a
  small module with its own `Deserialize` and is the seam that can hold it. `src/bump/exec/notes.rs` is 147
  lines, `src/bump/types.rs` 399, `src/bump/exec/pipeline.rs` is already the one place a release's stages are
  ordered. `git::raw_commits_between(root, Some("v1.0.0"), "HEAD")` is the existing, tested shape
  (`src/git/tests.rs:1232`), so the pending range needs no new git surface.
- **L14** (evidence, T9 resolved as recorded). `#![cfg(unix)]` is not a property of `tests/e2e_doctor.rs`: ten
  e2e files carry it, including `e2e_bump.rs` and `e2e_artifacts.rs`, so it is the suite's host policy for
  tests that build a real repository and spawn commands. `.github/workflows/ci.yml:28-76` runs
  `cargo test --locked --workspace` on `ubuntu-latest`, `macos-latest` and `windows-latest`, so the
  `checks[1]` assertions do run on the Linux and macOS legs; what the note in L10 recorded is that they do not
  run on the Windows host this work happens on. Lifting the gate is a suite-wide decision nobody asked for, so
  T9 keeps the evidence and changes no code.
- **L15** (evidence, delivery). Four commits on `feat/notes-gate-ahead-of-bump`: `4a9e9b0` (T7: the gate, its
  tests and the two ceilings), `5b4bf26` (T8), `03610b1` (T7 docs, both workflow comments included), and this
  record. Observed: `cargo fmt --check` clean, `cargo clippy --all-targets` clean, `cargo test --locked
  --workspace` green, `source_line_budget` green with `src/bump/types.rs` at exactly 400 lines. Differential
  against `893a636`'s binary on one fixture, six commands (`doctor`, `doctor --json`, `doctor
  --check-notes`, `doctor --check-changelog`, `bump --dry-run --json`, `plan --json`): byte-identical stdout,
  stderr and exit code with no `[release_notes]` table, and the single intended difference with one —
  `bump --dry-run --json` goes from a release summary to `{"schemaVersion":1,"error":{…}}` and exit `1`.
  Dogfooded on this repository: `doctor --check-notes` exits `0` with the `Release notes  every tag in scope
  has notes` row, and `bump --channel rc --dry-run --json` refuses, naming
  `.github/releases/v0.22.0-rc.1.md`. Independent verification is **unavailable**, not passed: the
  `gentle-ai-verify` task ended with "assistant reported an error (unavailable)" after 56 tool calls and
  returned no verdict, and it was not retried. Two residuals, both open: the next release of this repository
  now needs its notes committed before the dispatch (rc and stable remain on the ladder), and `bump::Error`
  gained a variant, which breaks an exhaustive match downstream (Risk item 3) without an independent review.
- **L16** (evidence, delivery closed). Shipped as **#424**, squash-merged to `main` as `b832492`. CI: `CI gate`
  and `Exactly one type label` green, the three test legs of `ci.yml` green (ubuntu, macos with both
  configurations, windows, plus `Test with plugins feature` on ubuntu and windows) and `Publish dry-run`
  green. The local `scripts/check.sh` reported 9 passed, 0 failed and 1 not run here (clippy for
  `x86_64-unknown-linux-gnu` with plugins, which needs a cross gcc this host lacks); CI's ubuntu legs cover
  that step, so the "not run here" bucket is closed by the run, not by a claim. On the merged tree,
  `cutver bump --channel rc --dry-run` passes the notes gate and stops later, at the plugin's `on_pre_bump`
  repository check, which needs a real token: the refusal this document specified no longer fires for
  `v0.22.0-rc.1`, because `.github/releases/v0.22.0-rc.1.md` is committed with it.
