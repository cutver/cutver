# Shipping cutver's own prereleases — the channel in this repository's pipeline

Status: **delivered through `v0.22.1` (cleanup on `chore/0.22-cleanup`).** T1-T8, T10 (`alpha.1` ->
`beta.1` -> `rc.1` -> `rc.2` -> `0.22.0` -> `0.22.1`), T11 (answered in L20), T12 (winget live in
`microsoft/winget-pkgs#493285`), T13 (publish-guide citations + notes-preflight probe retired), and T14
(`cutver-plugins` shims retired) are done. Only optional live observations remain (T9 duplicate-publish
refusal and a counter-only prerelease increment); #326 gaps 8 and 9 closed in phase 6 on 2026-12-05 (#464, #465), so
nothing in that sequencing is open.

## Specs

- **S1.** «Para cuando vayamos a simplificar el workflow de este repo como lo dejamos guardado también
  implementaremos los nuevos canales para ahora sí poder lanzar versiones alpha, betas, rc y cuando esté
  todo pulido, las stables» — one workstream, not two: the workflow simplification and the real channels
  are the same move, because a channel is only proven when this repository's own pipeline uses it.
- **S2.** «hasta la v0.21.0 que lanzamos hace unos días todas son stables» — verified: `Cargo.toml:3` is
  `0.21.0`, `CHANGELOG.md:6` is `v0.21.0`, and no prerelease exists anywhere in the history. The first
  alpha is therefore the first exercise of every downstream consumer at once, which is why S3's ordering
  matters more than the version numbers.
- **S3.** «cuando esté todo pulido, las stables» — the ladder ends in a promotion, not a new verb:
  `cutver bump --channel stable` on `0.22.0-rc.1` yields `0.22.0` (ADR-0005, phase 5's S1). No task here
  invents a `promote` command, a state machine, or a channel that outlives the version it produced.
- **S4.** The recorded plan is issue #326, «feat(ci): make the release pipeline an artifact instead of a
  workflow», and its own disclaimer is binding on how "simplify" may be read — `.git/issue-ci-native.md:98`
  (untracked local copy of the body): «**Making this repository's workflow short.** The workflow stays the
  reference consumer; shortening it is evidence that the phases landed, not a deliverable in itself.»
  So the workflow may shrink only where a landed phase took over a step, never to reach a line count.
- **S5.** The size of the thing being simplified, measured instead of remembered:
  `.github/workflows/release.yml` is **1490 lines with 74 `- name:` steps** at `2d32732` on
  `feat/winget-package` — issue #326 measured 1041/64 and the file has grown since — and the pipeline
  facts it encodes (artifact matrix, `needs:` gate order, promotion, channel tags, retry) are exactly what
  #326 wants inside the tool. The gap list moved: **2 and 5 are implemented** (artifacts declared by glob
  and verified before the tag, `src/config/artifact.rs:12-45` + `src/bump/exec/publish/validate.rs:25-40`;
  the versioned `--json` contract, `SCHEMA_VERSION: 1`, `src/cli/json.rs:16-40`), while **8 and 9 are
  still absent** (`[publish]` accepts `push`, `commands` and `default_timeout` only,
  `src/config/validation/keys.rs:66`; no `--root`, so the root stays ambient). L7 recorded that
  correction and this line now carries it: no task below may assume 8 or 9, and none may re-open 2 or 5.

- **S8.** «Otra cosa, de los gestores de paquete, scoop, homebrew y winget que tenemos que planificar el
  lanzamiento de cutver allá, creo que hace más sentido solo tener la versión con plugins habilitado» — and
  the follow-up answer «`cutver` = plugins, con shim deprecado una release». One build per package manager
  (the plugins one), under the name `cutver`; `cutver-plugins` stays one release as a deprecated shim and
  then goes; the lean build keeps shipping as a release asset and keeps its smoke; winget is a new surface
  and inherits the same rule.

## Tasks

Order is deliberate: the decisions gate the code, the tool-level rules come before the workflow consumes
them, and the first real prerelease is observed before anything downstream is simplified.

- **T1 — Correct #326's status table before planning from it.** (S5) Gaps 6 and 7 are shipped as of
  `cec818e` (`--channel` + promotion: `src/cli/args/commands.rs:35-47` is where the flag now lives; resume:
  `src/bump/exec/publish/resume.rs`), and phase 5 is the chain #391-#396 plus #397. Rewrite the table rows
  for 6 and 7 with that evidence, keep the reversal as the record (the body already does this for ADR-0004
  → ADR-0005), and leave gaps 2, 5, 8 and 9 marked unverified. Ask before editing the issue; the corrected
  text is what makes the rest of this document plannable by someone who only reads #326.
- **T2 — Decision batch, before any code.** (S3, S6) Four answers, each with a recommendation in
  `## Decisions`. If the maintainer accepts all four, T3 onward runs without another question.
- **T3 — `channel` reaches the bump step.** *(done, L9)* (S1) `release.yml:4-20` declares only `bump` and `dry_run`;
  the call is hardcoded at `release.yml:146` with `args` built at `:141-145` (only `--defer-publish` /
  `--dry-run`). Add a `channel` choice input (empty = current behaviour, then `alpha|beta|rc|stable`) and
  append `--channel "$CHANNEL"` only when it is set, so an untouched dispatch is byte-identical to today.
  The contract tests pin the old shape literally and must move with it:
  `tests/release_pipeline_contract.rs:184,387` (the exact `cutver bump "${{ inputs.bump || 'auto' }}"`),
  `:381-395` (requires `args=(--defer-publish)` verbatim and `"${args[@]}"` on the call line), `:249-255`
  (`inputs.dry_run` guard), `:331-372` (the `released=` grep and its byte-exact error text). Test-first:
  a new assertion that a dispatch with `channel: alpha` produces `--channel alpha`, and one that an empty
  channel produces the current argv unchanged.
- **T4 — The tool reports the channel it produced.** (S6) `cutver bump` writes exactly
  `released, deferred, version, tag, commit` (`src/cli/ci/fields.rs:17-25`; `plan` at `:28-34`) and no
  `channel` key, so every downstream job would have to re-parse the semver suffix. Add `channel` to the two
  field lists and to the contract's expected set at `tests/release_pipeline_contract.rs:408`
  (`WRITTEN: [released, deferred, version, tag, commit]`), which is the test that keeps the workflow from
  reading a key the tool never writes. No `--json` change beyond an additive key (phase 5's D3 stays
  intact: `plan --json` keeps `touched[]` as the transition's authority).
- **T5 — A prerelease is never Latest, and the promotion says so itself.** (S6) *(done, L14)* The plan first claimed that
  "a published alpha would become Latest". **That premise is false, measured on 2026-11-25**, and T5 survives
  in a better shape. GitHub guarantees the property at the API: "The latest release is the most recent
  non-prerelease, non-draft release" and "Drafts and prereleases cannot be set as latest"
  (`docs.github.com/en/rest/releases/releases`). And the plugin already marks the draft from the version:
  `plugins/github-publish/src/post_release.rs:78-80` reads
  `config.prerelease.unwrap_or_else(\|\| is_prerelease(&payload.version))`, pinned by the plugin's own
  `automatically_marks_prerelease` test at `:322-339`. What remains is a **coupling**, not a certainty: the
  property holds only while nobody sets `prerelease = false` under `[plugins.github-publish.config]` in
  `cutver.toml` and while the plugin keeps deriving the flag. T5 makes the guarantee independent of both —
  the promotion step passes the channel explicitly (`--draft=false --prerelease=false --latest=true` for
  stable, `--draft=false --prerelease --latest=false` otherwise), the contract test pins that exact line and
  the branch that chooses it, and a test asserts that `cutver.toml` declares no `prerelease` key, with the
  reason in the failure message. Constraints to respect: exactly two `GH_TOKEN:` and two `TAG:` lines, and
  the existing `assert_eq!` on the promotion string.

- **T6 — The floating major tag does not follow a prerelease.** (S6) `cutver.toml:22` sets
  `floating_major_tag = true`, `src/bump/plan.rs:301` decides it with no channel condition, and
  `src/bump/plan/resolve.rs:54-56` force-moves `v0`. On `0.22.0-alpha.1` that re-points `v0` at a version
  nobody should get by default. Make the floating major a **stable-only** effect for a prerelease target,
  report the skip in the plan tree the way the no-op is reported (phase 5's `No-op` section is the
  precedent), and pin it: `plan minor --channel alpha` on `0.21.0` must not print a floating tag line and
  must not move `v0`. This is a behaviour change to a shipped flag → ADR-0005 gains one bullet, or a new
  ADR if the maintainer prefers; do not decide it in a commit message.
- **T7 — Container tags stop lying about `latest`.** (S6) `container.yml:4-5` triggers on
  `release: published` with no prerelease filter and the rules at `:303-308` emit `{{version}}`,
  `{{major}}.{{minor}}`, `{{major}}` and `type=raw,value=latest` for any release (the plugins image opts
  out of `latest` at `:328-331`). A prerelease must publish `{{version}}` only. Gate the rules on the
  release's prerelease flag, and pin it in whatever contract test covers `container.yml` (check
  `tests/ci_workflow_contract.rs:24-25` before assuming there is one — it currently pins the three CI legs,
  not the container tags).
- **T8 — Homebrew and Scoop wait for stable, and publish one package.** (S6, S8) `release.yml:802-808` builds formula URLs from
  `${TAG#v}` and `:957` does the same for Scoop, both gated only on a token being present. An alpha would
  be published as the tap/bucket version. Gate both on the channel, and resolve the unknown first: how the
  tap derives `version` from `cutver-0.22.0-alpha.1-macos-arm64.tar.gz` (not observable from this repo;
  `odd/tasks/cutver-homebrew-tap-automation.md:19-21` records the steps as tag-driven). Then, per D8 and S8:
  the plain `cutver` formula and the Scoop manifest install the **plugins** asset, `cutver-plugins` becomes a
  deprecated shim for exactly one release and is removed in the next, and the four pages that describe the
  two builds (`docs/guides/installation.md` and the three others that name `cutver-plugins`) say one name
  and how to get the lean binary if that is what you want.

- **T13 — Sweep the stale `release.yml` citations in the publish guide.** *(done, L21)* (S6) `docs/guides/plugin-github-publish.md`
  cites `release.yml` at `:625-637`, `:639-659`, `:661-684`, `:686-713`, `:103-110`, `:116-122`, `:133-146`
  and `:543-544`; measured on 2026-11-25, the step those first four describe is at `:728` and the file is
  **1172** lines. The drift predates this branch (it came with the publish job's growth), and T5 corrected
  only the promotion's own line because that is the surface T5 changed. Sweep the rest, and prefer a step
  name over a line number where the prose allows it — a citation that names `Promote the draft release`
  cannot rot the way `:686-713` did.

- **T12 — winget, from nothing.** *(done, L19 — planned and executed in `odd/tasks/winget-package.md`)* (S8) No file in this repository mentions winget: it is a new delivery
  surface, not a modification. Ship a single `cutver` package built from the plugins asset (portable zip),
  stable-only by D3, with the version, installer URL and SHA-256 taken from the same `SHA256SUMS` the tap
  reads. The manifest lives in `microsoft/winget-pkgs`, so the update is a pull request with its own
  validation pipeline and is **not** synchronous with a release: decide and record whether it is a workflow
  job with a token (the same shape as the tap) or a documented per-release command, and pin the manifest
  fields with a test the way `tests/release_pipeline_contract.rs` pins the workflow.
- **T9 — crates.io: decide, then execute.** (S6) `cutver.toml:57` runs `cargo publish` inside
  `cutver publish`, so **every** prerelease run burns a version permanently. The two honest options are in
  D4. Whichever wins, `publish-crate.yml:38` needs no change (it seds any version string and lets the API
  refuse a duplicate), and the refusal path must be observed once so a re-run of a doomed alpha fails with
  a readable message rather than a mystery.
- **T10 — Cut `0.22.0-alpha.1` for real, then `beta.1`, then `rc.1`, then promote.** (S2, S3) Four
  dispatches: `dry_run=true` first to read the plan for `bump=minor channel=alpha`, then the real one, then
  a patch-level alpha, then `--channel beta`, then `--channel rc`, then `--channel stable` to promote
  `0.22.0-rc.N` to `0.22.0`. Record each run verbatim in `## Log`, the way phase 5's L11 recorded the
  promotion in a scratch repository — except this time on the real repository, and say plainly what each run
  published to crates.io, GitHub, GHCR and the tap.
- **T11 — Simplify only what a landed phase took over.** (S4) After T10, delete a job or a step only when
  the tool now owns it, and cite the phase that landed it in the commit message. Each deletion is its own
  commit and its own test update, because `tests/release_pipeline_contract.rs:20` (`JOBS`),
  `:22` (`VERIFIED_BEFORE_PUBLISHING`), `:571-585`, `:617-650` and `:710-846` pin the current shape
  literally. If nothing can be deleted honestly, this task reports "nothing yet" — that is a valid outcome
  and preferable to a shorter YAML that proves nothing.

## Decisions

Recommendations, not accepted decisions. T2 exists because four of them are genuinely the maintainer's.

- **D1 — Order.** Phase-5 debts first (`odd/tasks/phase5-debt-payment.md`, T1-T3 are cheap and independent),
  then this document from T1. T6 and T5 are the two that change shipped behaviour; they come before the
  workflow consumes the channel, because a workflow that passes `--channel` while `v0` still follows alphas
  would publish a broken default on the first run.
- **D2 — Version choice: `0.22.0`, prereleased as `alpha → beta → rc → stable`.** Not a patch on `0.21`;
  the pipeline change is a feature (`.github` surface plus a tool behaviour change), so `minor` is the
  honest level, and the ladder is what proves promotion. **Accepted 2026-11-25** (:«de ahora en adelante
  las versiones las lanzaremos con escaleras»).
- **D3 — The floating major tag, container `latest`, the Homebrew tap and the Scoop bucket are
  stable-only.** A prerelease publishes exactly its own version everywhere. This is the only rule that keeps
  `cutver/setup`'s `version: latest` default from installing an alpha, and it is why T5-T8 are one decision
  rather than four. **Accepted in full on 2026-11-25**: Scoop first («a scoop solo estables»), then all
  four surfaces — a prerelease publishes exactly its own version everywhere. See L8.
- **D4 — crates.io: publish the prereleases.** Recommended, for one reason: the crate is the surface under
  test, and a channel that skips it would leave `cargo publish` inside `cutver publish` unexercised exactly
  where `--resume`'s attestation logic lives. The cost is named in S6 — a broken alpha can be yanked, never
  deleted. The alternative (skip the crate step on prerelease, ship binaries only) is cheaper to undo and
  proves less; if the maintainer picks it, T9 becomes a gate in `cutver.toml` and D4 is rewritten.
  **Measured viable on 2026-11-25** — the evidence is L8 — and **accepted the same day**: T9 publishes
  `cargo publish` output on every channel, permanence cost included.
- **D5 — Simplification is evidence, never a line-count target.** S4 quotes #326's own words; T11 is
  therefore allowed to end with "nothing to delete yet". A workflow shrunk by guessing is how a release
  loses a gate.
- **D6 — The issue body is corrected before the plan is planned from.** T1 first: right now #326 says gaps
  6 and 7 are open, which is false, and a plan built on a false table is the defect phase 5 spent L3
  fixing once already.

## Unknowns to resolve before T5, T8 and T9

Each is one measured answer away, and none needs a decision:

1. **Does crates.io treat `0.22.0-alpha.1` as the crate's newest version?** Resolve by publishing a
   prerelease of a throwaway crate, or by reading the registry's documented semantics — do not assume.
2. **Does `github-publish-0.2.1.wasm` accept a prerelease/latest parameter?** Its source lives in
   `cutver/plugins`, outside this repository (`cutver.toml:66-94` pins the digest). Resolve by reading the
   plugin's manifest/PDK surface, not by guessing from this side.
3. **How does the tap derive `version` from a prerelease tarball name?** Not observable here; the answer
   decides whether T8 is a gate or a rename.

- **T13 — Retire the notes-preflight probe, one release late.** *(done, L21)* (S4) The step at
  `release.yml` now runs `cutver doctor --check-notes` unconditionally with no `--help` probe or warning
  branch, and `tests/release_pipeline_contract.rs` pins that the probe is gone.
- **T14 — Retire the `cutver-plugins` shims.** *(done, L21)* (S8) Window opened `2026-12-01` after
  `v0.22.0` and `v0.22.1` shipped; both shim steps (`Formula/cutver-plugins.rb` and
  `bucket/cutver-plugins.json`) left `release.yml`, `tests/release_pipeline_contract.rs` pins the two
  remaining tap/bucket clones and the retired markers, and the install docs/skill now name `cutver` only.

## Log

**L1.** «Para cuando vayamos a simplificar el workflow de este repo como lo dejamos guardado también
implementaremos los nuevos canales para ahora sí poder lanzar versiones alpha, betas, rc y cuando esté todo
pulido, las stables, porque hasta la v0.21.0 que lanzamos hace unos días todas son stables»

**L2. What "como lo dejamos guardado" resolves to.** Not a document in `odd/tasks/`, not an ADR, not a
memory entry: the recorded plan is **issue #326's own body**, «feat(ci): make the release pipeline an
artifact instead of a workflow», whose local copy is the untracked `.git/issue-ci-native.md`. Its `## What`
carries the measurement this document's S5 repeats (1041 lines, 64 steps) and its `## Sequencing` is the
phase list. `odd/tasks/cutver-issue-258-260-release-surface.md:41-43` records the opposite, older decision —
delete a second workflow rather than fold one into a reusable one — so nothing in the tree ever promised to
shrink `release.yml` by itself.

**L3. The tension this document had to resolve, and how.** #326 explicitly says the workflow "stays the
reference consumer" and that shortening it "is evidence that the phases landed, not a deliverable in
itself" (`.git/issue-ci-native.md:98`), while the maintainer's request names simplification as a goal. Both
are kept: the request sets the destination, #326's disclaimer constrains the method, and D5 makes T11
report "nothing yet" as a valid result. Nothing here deletes a gate to look tidy.

**L4. The nine measured blockers that separate `--channel` from a real alpha** (explorer sweep against
`cec818e`, each with the line that proves it): no `channel` dispatch input (`release.yml:4-20,141-146`); no
`channel` step output (`src/cli/ci/fields.rs:17-25`); the promotion step marks nothing as prerelease and
nothing as not-latest (`release.yml:787`, pinned by `tests/release_pipeline_contract.rs:679-697`); the
floating major follows any target (`cutver.toml:22`, `src/bump/plan.rs:301`, `src/bump/plan/resolve.rs:54-56`);
container rules emit `latest`/`major` for any release (`container.yml:4-5,303-308,328-331`); Homebrew and
Scoop are unconditional (`release.yml:802-808,957`); `cargo publish` runs on every publish (`cutver.toml:57`);
and two contract test files pin the workflow's current shape literally, so any change lands with them
(`tests/release_pipeline_contract.rs`, `tests/release_metadata_ownership.rs:50-77,114`).

**L5. What is already channel-agnostic, so no task wastes a line on it.** Changelog headings survive a
prerelease (`src/changelog/update.rs:97`, parser prefix-strip at `src/changelog/extract/parser.rs:136-153`,
`changelog latest` at `src/cli/runner/changelog.rs:80-90`); `doctor --check-changelog` is string-based
(`src/bump/exec/doctor.rs:139-152`); the notes path is tag-driven (`release.yml:184`, `.github/templates/`);
`scripts/check.sh` parses no version; `ci.yml` has no tag trigger; `publish-crate.yml` and `publish-pdk.yml`
need no change; `tests/source_line_budget.rs` governs `src/**`, not YAML.

**L6. What «continuemos» must be read as, for this document.** «continuemos» still means the phase-5 debts
first (`odd/tasks/phase5-debt-payment.md`). This document starts at T1 only when the maintainer says so
explicitly, or after the debts close — and T2's four answers are owed before T3 writes a line of workflow.

**L7.** T1 done on 2026-11-25, by maintainer authorization («crea el issue» → "Corregir la tabla de estado
del #326"), and it went further than the task asked because the evidence arrived with the phase-5 debt
branch (#398): the table now marks gaps **2 and 5 shipped** (they were "not verified in this pass"), **6 and
7 shipped in phase 5**, and **8 and 9 open**, with `path:line` evidence in each row; the three
`NOT RE-CHECKED` headings became `SHIPPED`/`OPEN`; gap 2 and gap 5 got a `Correction (2026-11-25)` block
like gap 6's; gap 7's correction records the finding that a `publish-<n>` attestation **authorizes** a repeat
rather than recording one, so a crate that already went out is finished by the upload and the promotion, not
by attesting a resume; and `## Sequencing` is a record with phases 1-5 done and phase 6 as the only open
work. The reversal ADR-0004 → ADR-0005 stays as the record. Nothing else in the body changed.

`gh issue view 326` is the state to plan from; T2 (the four decisions) is now the next step, and no code in
this document has been written.

**L8. D2 accepted, D3 accepted for Scoop, and unknown 1 measured: prereleases on crates.io are viable.**
Maintainer, verbatim: «Sí, de ahora en adelante las versiones las lanzaremos con escaleras, a scoop solo
estables y dime si es viable prereleases a crates.io?»

**Verified, not assumed (2026-11-25).**

- **Cargo never selects a prerelease unless the requirement asks for one.** The Cargo Book's pre-release
  section states both halves: a prerelease is not matched by a default requirement, and "`cargo install`
  will avoid pre-releases unless explicitly asked to install one"
  (`doc.rust-lang.org/cargo/reference/specifying-dependencies.html`); the resolver chapter repeats
  "Cargo doesn't automatically select pre-release versions"
  (`/cargo/reference/resolver.html#pre-releases`), and RFC 3493 states the rule as "always favours selecting
  stable versions over pre-release versions". The same page adds the property the ladder needs: "Cargo will
  also upgrade automatically to semver-compatible released versions from prereleases" — so `0.22.0`
  arriving lifts every `0.22.0-alpha.1` consumer on its next resolve.
- **crates.io already carries prereleases and distinguishes them.** Live API, `GET /api/v1/crates/<name>`:
  `leptos` returns `max_version = 0.9.0-rc1` with `max_stable_version = 0.8.23`; `dioxus`
  `0.8.0-alpha.3` / `0.7.10`; `rocket` `0.6.0-rc.1` / `0.5.4`. A consumer that wants stable reads the
  stable field; a consumer that wants the edge names the prerelease. Nothing about a prerelease hides the
  stable version from a default requirement.
- **docs.rs does not follow the prerelease.** `docs.rs/leptos/latest` renders **0.8.23** while `0.9.0-rc1`
  is the newest version; the prerelease keeps its own version path. So a `cutver-pdk` prerelease does not
  hijack the documented surface.
- **`cargo install cutver` is unaffected**, per the same Cargo Book sentence, so a published alpha does not
  become what `cargo install` gives a stranger.
- **The cost is permanence, and it is the one we already named.** A crates.io publish is permanent and the
  code cannot be deleted; `cargo yank` removes a version from resolution for new projects but leaves it
  downloadable (`doc.rust-lang.org/cargo/commands/cargo-yank.html`). Consequence for the ladder: a broken
  alpha costs a permanent artifact under a version number nobody will reuse — not a yank of anything a
  consumer already resolved, because no default requirement ever picked it.

**What this means for D4.** Viable, and the reason to do it stands on its own: the crate is the surface
under test, and skipping crates.io on a prerelease would leave `[publish].commands` — the `cargo publish`
that `--resume` must not repeat without a `publish-<n>` attestation — unexercised on exactly the channel
that is supposed to prove the ladder. One consequence to write into the guide when T9 lands: a
`cutver-pdk` prerelease is opt-in by exact requirement (`cutver-pdk = "= 0.3.0-alpha.1"`), because `"0.3"`
will not match it — which is the property that keeps plugin authors stable.

**D3 closed the same day, in full.** Asked which of the other three surfaces follow the same rule, the
maintainer chose all four, so the floating major tag, container `latest`, the Homebrew tap and the Scoop
bucket are stable-only and a prerelease publishes exactly its own version everywhere. That is the only
shape in which `uses: cutver/setup@v0` and its `version: latest` default cannot receive an alpha, which was
the hazard D3 existed for.

**D4 accepted too**, so all four decisions are answered and T2 is complete: per T2's own text, T3 onward
runs without another question. What that acceptance obliges is worth restating once, because it is
irreversible: the crate half now publishes on every channel, so the first alpha leaves a permanent
`0.22.0-alpha.1` on crates.io that can be yanked and never deleted. It is the price of exercising the
`publish-<n>` attestation path on the channel that is meant to prove the ladder.

- **D7 — The first real run is `0.22.0-alpha.1` and the ladder runs in full: `alpha.1 → beta.1 → rc.1 →
  0.22.0`.** Accepted 2026-11-25, superseding the short ladder decided the same day (L10 records both). The
  rungs are about the release *process*, and each is a **different transition** of the arithmetic phase 5
  shipped: `alpha → beta` and `beta → rc` are the restart-on-another-channel case (the counter starts at 1
  again), and `rc → 0.22.0` is promotion, which must not increment anything. Running the full ladder
  observes all three on the real pipeline; the short one left the two restarts unproven. What it still does
  **not** prove is the counter-only case (`alpha.1 → alpha.2`), which needs a second cut on the same
  channel — a rung re-run would prove it, and T10's record should say whether it happened. Cost, per D4:
  three permanent prerelease versions on crates.io, not two.

**L9. T3 merged into the branch, and the rung order decided.** Maintainer asked «Como todo está lo
suficientemente estable, podemos lanzarla en rc, que dices?» and, on the answer that the label is not what
makes a prerelease safe — the missing `--prerelease`/`--latest=false`, the floating tag, the container and
the two package managers are T5-T8, none of them written — chose **D7**: `0.22.0-alpha.1` as the rehearsal,
then `rc.1`, then `0.22.0`.

T3 is done in `be14e67` and verified by the parent: `release.yml` declares a `channel` `choice` input whose
first option is empty (so a dispatch nobody re-filled submits "no channel"), and the step appends
`--channel "<value>"` only under `if [ -n ... ]`, so an untouched dispatch runs the byte-identical argv it
ran before. `tests/release_pipeline_contract.rs` gained three tests plus a fail-closed argv reader that
executes the step's own shell constructs and panics on any construct it does not model. RED observed first —
`a_dispatch_channel_reaches_the_bump_arguments` failed with `left: ["bump", "minor", "--defer-publish"]`
against `right: [..., "--channel", "alpha"]`, and the input pin panicked with "the dispatch must declare a
`channel` input"; GREEN 31/31 with **zero deletions**, so no existing pin was edited or weakened. Two
mutations prove the new pins have teeth: removing the guard fails the empty-channel test, and moving the
channel branch after the call line fails the reach test. Parent re-ran the suite: 31 passed, 0 failed.

**Citation map, because T3 moved the numbers the rest of this document quotes.** In
`tests/release_pipeline_contract.rs` (now 1438 lines): the exact bump string `:184 → :384` and `:387 → :628`;
`args=(--defer-publish)` `:381 → :622`; the `inputs.dry_run` pins `:249 → :449`; the `released=` grep
`:332 → :573`; `WRITTEN` `:408 → :709`. In `release.yml` (now 1141 lines): the input map ends at `:32`, the
`channel` block is `:15-32`, the guard `:168-170`, the call `:171`. T3's own citation `:141-145` was right for
the `args` array but the call it qualifies is `:146`, outside that range. The plan's "1041 lines" for
`release.yml` was already stale at 1116 before this change.

**L10. `beta` comes back: the ladder runs in full.** Maintainer, verbatim: «mejor no saltemos beta, hagamos
la escalera completa, alpha, beta, rc y stable». This supersedes the short ladder accepted minutes earlier
(D7, L9), and it is the better call for a reason the short one got wrong: the rungs are not three samples of
the same behaviour, they are the three distinct transitions phase 5 claims to implement — restart on another
channel twice (`alpha → beta`, `beta → rc`) and promotion without an increment (`rc → 0.22.0`). Skipping
`beta` would have left the second restart, and promotion from a beta, unobserved on the real pipeline.

No task changes: T10 was written for the full ladder (`0.22.0-alpha.1 → beta → rc → stable`, observed
dispatch by dispatch). One thing to keep honest in T10's record: the **counter-only** case — two cuts on the
same channel, `alpha.1 → alpha.2` — is not part of a ladder that visits each channel once, so it stays
unproven on the real pipeline unless a rung is deliberately re-cut. The unit tests cover it; the pipeline
record should say so rather than imply four transitions were watched.

**L11. One build per package manager.** Maintainer: «de los gestores de paquete, scoop, homebrew y winget …
creo que hace más sentido solo tener la versión con plugins habilitado», and on the naming question chose the
deprecation shim over a hard switch. Measured state before the decision: the tap carries **two** formulas
(`Formula/cutver.rb` at `release.yml:827`, `Formula/cutver-plugins.rb` at `:904`) with Scoop mirroring them,
the release publishes both assets per target (`cutver-*` and `cutver-plugins-*` in `SHA256SUMS`), and
**nothing anywhere mentions winget** — `grep -rn winget` over `*.yml`, `*.toml` and `*.md` returns no match.

Why the single build is right: a package manager is the "just make it work" channel, and asking a user to
know what a WASM plugin is before choosing a formula is a support question we invented. The plugin build is
a functional superset; the lean build keeps shipping as a release asset for the people who need it, and its
smoke stays exactly as it is — Pillar VI.4 is about the build existing and staying small, not about what a
formula installs.

What the decision costs, named: a package-manager install grows by the WASM runtime (unmeasured here —
measure at T8, do not guess), a deprecated formula is one more file for one release, and winget is a new
review-gated surface whose manifests reach users a release behind, because `microsoft/winget-pkgs` validates
by pull request.

**L12. T4 done: the run reports its channel.** `ab2a44e`. `bump` writes `released, deferred, version,
channel, tag, commit` and `plan` writes `next_version, channel, tag, commit`, both with
`semver_bump::channel_of` applied to the version the run produced — **not** to the flag, so `1.3.0-rc.1`
reports `rc` whether or not `--channel rc` was the request, and a stable cut reports `stable`. No new field
on `Summary` or `ReleasePlan`: `src/bump/types.rs` is still 399 of 400, so T7's extraction is not on the path
after all. `--json` and `--report` are untouched because `fields.rs` feeds only the CI channel (two call
sites, `src/cli/ci.rs:182,196`), which is phase 5's D3 intact.

RED at both ends before the fix: the unit failed with the five-key rendering
(`version=1.3.0\ntag=v1.3.0` where `channel=stable` belonged), and `ci_output` failed on three sink
assertions including the end-to-end `--channel alpha` case. Six exact comparisons were **widened, never
relaxed to `contains`**; both sinks (file and step summary) are pinned for `stable` and for `alpha`.
`docs/internals/machine-contract-surfaces.md` held its 200-line ceiling at 199 with no trim, because the
CI-output bullet re-wrapped inside its 8 lines — the estimate was checked by the ceiling test, not asserted.

Two judgment calls worth keeping:
- **The worker left `docs/integrations/migrating-from-the-release-action.md:67` alone on purpose**: it lists
  the `--report` keys, which are JSON and gain no `channel`, so the one-word "fix" there would have
  documented a key the report never writes. That is the difference between a doc that is stale and a doc
  that is wrong.
- **The parent had to finish the formatting**: the worker is not authorized to run `cargo fmt`, so its own
  test and T3's contract helper were not rustfmt-canonical. `cargo fmt --all` ran before the commit, so
  `ab2a44e` is fmt-clean; the deltas fell inside files T4 already owned.

My handoff carried a defect worth naming: the continue prompt contained two `## Allowed edit surfaces`
blocks, a stale 4-path copy trailing the 8-path replacement. The worker read the replacement (correctly) and
reported the ambiguity instead of guessing quietly. One list, one block, next time.

**L13. Unknown 2 resolved, and T5's premise with it.** Measured on 2026-11-25 against `cutver/plugins`
(`main`) through the API, without reading the sibling clone at `d:/development/workspaces/plugins`, which is
outside this project:

- **The plugin accepts the parameter, and defaults better than the plan assumed.**
  `plugins/github-publish/src/post_release.rs:78-80` sets `prerelease` from
  `config.prerelease.unwrap_or_else(|| is_prerelease(&payload.version))`, so the draft for
  `0.22.0-alpha.1` is created **already marked prerelease** from the payload's version, with no config and
  no workflow flag. Its own test `automatically_marks_prerelease` (`:322-339`) pins that. `config.rs:178`
  also lets `GITHUB_PUBLISH_DRAFT` override `draft`, an environment variable this repository does not set.
- **GitHub cannot make a prerelease Latest**, so the failure the plan feared cannot happen while the release
  is marked: "The latest release is the most recent non-prerelease, non-draft release, sorted by the
  created_at attribute" and "Drafts and prereleases cannot be set as latest"
  (`docs.github.com/en/rest/releases/releases`). The `cutver/setup` `version: latest` hazard is real only for
  a release that is *not* prereleased.
- **So T5 is not "stop the alpha becoming Latest"; it is "stop depending on two things nobody here pins"**:
  the plugin's auto-derivation, and the absence of `prerelease = false` in `cutver.toml`. The explicit
  `--prerelease`/`--latest` flags and the config pin cost three lines and remove both dependencies.
- Two pieces of the plan's own reasoning survive untouched: the `Where` citations for the promotion step and
  the two `GH_TOKEN:`/`TAG:` pins are still the constraints to respect, and `release.yml`'s line number has
  moved because T3 added the `channel` input — locate it by the `gh release edit "$TAG" --draft=false` string.

**L14. T5 done: the promotion states its own rule.** `.github/workflows/release.yml` + `tests/release_pipeline_contract.rs`,
33 pins green. The `version` job now exports `channel` the way it already exported `released`/`tag`/`commit`,
and `Promote the draft release` branches on it: `stable` → `gh release edit "$TAG" --draft=false
--prerelease=false --latest=true`; `alpha|beta|rc` → the same with `--prerelease --latest=false`; anything
else → `::error` and `exit 1`, so an empty channel is a refusal rather than a guess. `--prerelease=false` and
`--latest=false` are documented spellings for gh 2.105.0 (`gh release edit --help`), which is why the stable
arm can state "not a prerelease" instead of relying on the draft's prior state.

RED in three stages, all recorded by the worker: the prerelease arm asserted first failed against today's
single command (`left: ["gh release edit \"$TAG\" --draft=false"]`); after adding only the job output, the
step failed for not receiving `CHANNEL`; and the config pin was proven by adding `prerelease = true` to
`cutver.toml`, watching it redden with its reason, and reverting to a byte-identical file. A mutation
(`--latest=false` → `true` in the prerelease arm) fails the branch pin. No existing assertion was deleted:
the old single-line `assert_eq!` now pins the *pair* of commands, so a third promotion, a `--title` or a
body written from the workflow still fails.

**Two findings the parent had to handle, and they are the point of this entry.**
- **The guide described a promotion that no longer exists**, and it was outside the unit's surface:
  `docs/guides/plugin-github-publish.md:86` said `gh release edit "$TAG" --draft=false` promotes. Fixed in the
  same commit as T5, with both arms and the fail-closed default.
- **That page's other `release.yml` citations were already stale before this branch** — it cites `:625-637`
  for the step that is at `:728` today, an ~100-line drift that came with the publish job's growth, not with
  T3/T5. Only the promotion's line was corrected here, because only that line was this unit's surface. The
  sweep is **T13**, and its instruction is general: prefer a step name to a line number where the prose
  allows it, because a citation that names `Promote the draft release` cannot rot.
- Worth keeping: the worker disclosed that it ran two `gh release edit -R cutver/cutver` invocations with a
  nonexistent tag to compare flag parsing. Both were `release not found` reads; no release was touched.

**L15. T6 done: the floating major tag is stable-only, and the skip says so.** Both decision points and
both renderings, pinned on this host. `plan minor --channel alpha` on `0.21.0` prints

```
├── Stable-only
│   └── the floating major tag 'v0' is not moved: 0.22.0-alpha.1 is a prerelease, and that tag is stable-only (ADR-0005)
```

and `cutver publish --tag 1.3.0-alpha.1` prints the same section with `'v1'` — measured by running the
binary in two throwaway repositories, not asserted from reading code. A stable cut is unchanged in both
trees (`floating tag: v0` inside `Git`; `Floating tag` in `publish`), which the preserve pins assert
including the absence of the new section. The rule lives in `resolve::floating_tag`
(`src/bump/plan/resolve.rs:62`) and its second reader `handle_floating_tag`
(`src/bump/exec/publish.rs:356`), each explaining at the point of decision so the report cannot disagree
with it. Three REDs came first: the unit (`left: Some("v0") right: None`), the plan e2e (the tree dropped
the line instead of explaining it) and the publish e2e (`v1` local and remote both moved to the prerelease
commit). One real failure inside the bound: `publish.rs` grew to **406** and the ceiling caught it; prose
was trimmed to 397, not the assertion. Budgets after: `plan.rs` 394/400, `publish.rs` 397/400,
`tree.rs` 363, `runner/publish.rs` 178, `resolve.rs` 218. `plan --json` gained no key (the carrier is
`#[serde(skip)]`, phase 5's D3 intact). Four pages that promised the tag always follows were corrected in
one sentence each, and none needed a trim.

**Two residuals, recorded rather than papered over.**
- **The fact travels to the publish tree as a method, not a field**: `PublishSummary::floating_tag_skipped(&self,
  config)` re-derives the reason from the same config the decision used, because adding the field meant
  growing `src/bump/exec/publish.rs` past 400 — it is at **397**. The re-derivation is deterministic from
  identical inputs, so it cannot lie today, but it is the shape T4 paid a debt to remove. **When
  `publish.rs` is next extracted, the field becomes cheap: make it a field and give
  `src/cli/ci/tests.rs:174`'s exhaustive literal its one `floating_tag_skipped: None,` line.**
- **The bump and dry-run trees still drop the line silently.** `Summary` lives in `src/bump/types.rs` at
  **399/400** and has no carrier for the skip, so `cutver bump --dry-run --channel alpha` reports no
  floating tag and no reason. Same trigger: the `types.rs` split (T7's condition) makes the carrier a field
  and the line renderable.

**Process note that has now happened twice.** The worker reported two `## Allowed edit surfaces` blocks
again: a `subagent_continue` prompt adds its own block to the original task's block, and the worker has to
choose. Saying "replacement, not a union" is what kept both rounds correct; keep saying it, and read
whichever block is labelled.

**L16. T7 done: a prerelease image carries its own version and nothing else.** `.github/workflows/container.yml`
+ `tests/container_workflow_contract.rs`. Every rule in both promotions is gated on the event's own flag
(`enable=${{ !github.event.release.prerelease }}`), and `{{version}}` / `{{version}}-plugins` stay
unconditional, so a prerelease emits `0.22.0-alpha.1` (and `-plugins`) only. The trigger is untouched: the
prerelease image is wanted.

Three corrections the plan needed, all measured before any edit:
- **`container.yml` already had a contract file** — `tests/container_workflow_contract.rs`, with
  `container_tag_rules()` and the exact-rule-set `assert_eq!` convention. The plan pointed at
  `tests/ci_workflow_contract.rs`, which its own header scopes to the ruleset contexts and the docs ceiling.
  A pin belongs where the rules live.
- **The `latest` sentence was not in `pipeline.md`**: it was in `docs/integrations/containers.md:11,14` and
  `docs/guides/installation.md:62`. Both corrected in one clause each; neither page needed a trim
  (126 and 91 of 200).
- **The rule list was six, not four.** `type=sha` fires on every event, so gating only `major.minor`, `major`
  and `latest` would still have handed a prerelease a `sha-<short>` tag. The maintainer's D3 says "everywhere",
  so it is gated too; `type=ref,event.branch` stays untouched because a release event's ref is a tag and it
  emits nothing either way.

**The find worth keeping: operator precedence.** `latest` already had `(release event || main ref)`; adding
the gate naively as `|| … && !prerelease` re-enables `latest` on a prerelease, because `&&` binds tighter than
`||`. The rule is `(A || B) && gate`, pinned by a stable-tag test that has to model the parentheses explicitly
when it strips the gate to compare against the pre-T7 list. That test caught the bug it was written to prevent.

RED first (`left` the ungated six-rule list, `right` the gated one, 4 passed / 1 failed), GREEN 5/5, and a
mutation inverted the gate in all four places and failed **both** T7 tests and nothing else. The absent-payload
reasoning for `workflow_dispatch` and `main` pushes is written beside the rules, with its chain stated
(absent property → null → falsy → `!null` is true) rather than asserted: a dispatch cannot be run from here,
so that path is pinned in the contract and explained in a comment until T10 observes it.

**L17. T8 done: one package per manager, stable-only, with the shim.** 403 lines — at the slice boundary and
under it, so no split. The four package-manager steps now run only on `channel == 'stable'`, and a new
`Say the package-manager update was skipped` step announces the skip on `alpha|beta|rc` and on an empty
channel, because four bare "skipped" steps read as an oversight rather than a rule. `Formula/cutver.rb` and
`bucket/cutver.json` install the `cutver-plugins-*` archives with the plugin sums the step already computed,
keeping the binary name, `conflicts_with` and the version assertion; the plugin formula and the plugin
manifest keep their identity, gain `deprecate!` (Homebrew, `release.yml:984`) and a deprecation `notes`
(Scoop, `:1135`), and disappear in the next release. RED first in three pins, GREEN 36/36 with **zero
deletions**, and a mutation proved the shim pin has teeth (deleting `deprecate!` failed only that test; the
workflow was restored byte-identically).

**Unknown 3 is moot, and that is the interesting part**: the plan asked how the tap derives `version` from a
prerelease tarball name. A stable gate means a prerelease never reaches the tap or the bucket, so there is
nothing to derive. Recorded instead of researched.

**The README was the page nobody assigned.** It still taught `scoop install cutver-plugins` and
`brew install Row0902/tap/cutver-plugins` on the front page, and it was outside the unit's surfaces. Fixed by
the parent in the same commit: one package, the lean build described as a release asset, and one line saying
`cutver-plugins` resolves for one more release. `docs/reference/plugins.md` was at 200/200 and the rewrite
took it to 202, so three lines were trimmed in the same commit (a re-wrapped lead, a repeated image prefix,
and a redundant clause) — final 199/200.

**Three risks left standing, named rather than hidden.**
- Homebrew's `deprecate! date:, because:` with a free-text reason is unverified against the tap's Homebrew —
  no `brew` command was allowed. If it rejects that form the failure is an audit complaint, not a broken
  install, and the fallback is a reason symbol plus `replacement: "cutver"`.
- The deprecation date is hard-coded to `2026-12-01`; if the release slips past it the date reads as past
  rather than planned. One string.
- `bucket/cutver.json` is read and rewritten, never recreated, so a `description` or `notes` field the bucket
  holds survives — if it says "lean build" there, this repository cannot see or fix it from here.
- Still unmeasured, as L11 asked: the size a package-manager install grows by. The numbers live in a release
  run's job summary, so T10 is where they get read.

**L18. T9 done, and its answer is "nothing to change, and here is the pin that says so".** D4 accepted
publishing the crate on every channel, and `cutver.toml`'s `[publish].commands = ["cargo publish"]` already
does exactly that: the config runs it on every `cutver publish`, prerelease included. So T9's deliverable is
not code. It is:

- **A pin that makes a silent reversal loud.** `the_publish_commands_publish_the_crate_on_every_channel`
  reads the repository's own `cutver.toml` and fails if `cargo publish` is gone, with the reason in the
  message: a stable gate here would not protect the registry, it would reverse an accepted decision and leave
  the registry path unexercised on the channel the ladder exists to prove. Teeth proven by emptying the
  command — the test panicked with that exact sentence — and the file restored byte-identically
  (`git diff --stat cutver.toml` empty, 37/37 green after).
- **One clause in `docs/reference/cli.md`**, inside the `--channel` paragraph's own line, so the page stays at
  199 of 200: a prerelease publishes the crate, and no default requirement selects a prerelease, so a consumer
  opts in by naming the version.
- **One clause in `docs/guides/plugin-authoring.md`** beside `cutver-pdk = "0.2.0"`: a prerelease needs the
  exact version, because `"0.3"` never matches `0.3.0-alpha.1`.
- **The ADR's exception made explicit**: `docs/adr/0005`'s stable-only bullet now ends by naming the crate as
  the one surface that goes out on every channel, with the reason instead of the exception alone.

`publish-crate.yml` needs no change, as the plan predicted: it reads `version = "…"` from `Cargo.toml` and
confirms it, which a prerelease string satisfies as well as a stable one.

**The one thing T9 could not observe, and why that is fine.** The plan asked for the refusal path to be seen
once — publishing a version that already exists. That needs a real crates.io publish, which is the
maintainer's to run, not this branch's (D5). What protects the ladder until then is already tested: a resume
will not repeat `[publish].commands` without a `publish-<n>` attestation (T5's residual test), and a doomed
`cargo publish` inside a plain publish surfaces as `PublishAfterCommit`, which carries the tag and the commit
so the failure cannot read as "nothing landed".

**L19. T12 done, and it moved to its own document because the decision T12 deferred was the whole
shape.** `.github/workflows/release.yml`, `tests/release_pipeline_contract.rs`,
`docs/guides/installation.md`, `README.md`, `.agents/skills/cutver-install/SKILL.md`; the plan, the
specs and the evidence live in `odd/tasks/winget-package.md`. T12 asked for two things beyond the
manifest itself: a recorded decision between "a workflow job with a token" and "a documented
per-release command", and a pin the way `tests/release_pipeline_contract.rs` pins the workflow. The
maintainer chose the workflow job.

Two of T12's premises did not survive contact. "No file in this repository mentions winget" was true
when L11 measured it and is no longer: the alpha and beta release notes now say winget is not ready.
And "the same shape as the tap" is right in form and wrong in credential: a GitHub App installation
token cannot open the pull request, because `microsoft/winget-pkgs` requires `pull_requests=write` on
the base repository and `wingetcreate` forks under the token's user (winget-create #677, `403 Resource
not accessible by integration`). `secrets.WINGET_PKGS_TOKEN` is therefore a classic PAT with the
`public_repo` scope, and the step fails without it instead of skipping: a tap that missed a release is
corrected by the next one, while a winget version that was never submitted is invisible on a green run.

The identifier `cutver.cutver` is permanent — winget has no rename, only a second abandoned package —
so it was the maintainer's decision, not an assumption made here.

**The one thing this branch cannot observe, and why that is fine.** Whether the moderation pipeline
accepts the manifest. That needs a real submission with the real secret, which is the maintainer's to
run (D5's shape, one surface further out). What the submission will be judged on is pinned in the
contract test instead, including the ordering that matters: the step runs after `Promote the draft
release`, because winget's validation downloads `InstallerUrl` and a draft release's assets are not
downloadable yet.

**L20. The measurement, and why it says "almost nothing".** Asked to simplify `release.yml` with what
cutver already supports, the honest first step was measuring which steps are now redundant. Every step of
`version` and `publish` was classified and each candidate was checked for a remainder, and the answer is
that **no whole step can be deleted today without losing a behaviour**: `Restore the declared plugin
artifacts` is load-bearing because `restore_plugins` is reachable only from `cutver plugin restore`
(`src/cli/runner/plugin/restore.rs:50`); `Doctor` runs the changelog-vs-tags check that `bump` never
calls; `Render the release notes` holds the `.github/releases/<tag>.md` preference, the cross-tag glob
warning and the blank check, none of which `changelog latest` has; `Release (bump only)` holds the
`^released=(true|false)$` fail-closed grep; `Promote the draft release` has no counterpart in `src`;
and the checksum, signature, upload and attestation steps rest on gaps that are still open.

The single deletion that exists is a sub-step, not a step: the `cutver doctor --help` probe, and it is
early by one release (T13). The three changes that would let real blocks go are features, not cleanup —
checksums and expected asset names as configuration (the rest of gap 2), per-phase credentials (gap 8),
and a `--root` that makes the workspace explicit (gap 9) — which is exactly what S4 says about shortening
being evidence that a phase landed rather than a deliverable. Moving the four package-manager heredocs
into `scripts/` would shrink `release.yml` today and is worth doing for review size, but it must be called
relocation, not simplification: the shell survives, it changes address.

**L21. Post-`0.22.1` cleanup (`chore/0.22-cleanup`, 2026-12-01).** Retired the `cutver doctor --help`
probe in `Release notes preflight` (T13 #2), retired the two deprecated `cutver-plugins` shim steps in
`release.yml` (T14, deprecation date `2026-12-01`), swept `docs/guides/plugin-github-publish.md` to cite
step and test names plus the seven release jobs including `attest` (T13 #1), removed the one-release shim
notices from `README.md`, `docs/guides/installation.md`, and `.agents/skills/cutver-install/SKILL.md`,
and reconciled the stale `Status:` headers across `odd/tasks/`.
