# Retire the lean release artifact

Stop publishing `cutver-<version>-<slug>` archives; the release page carries only
`cutver-plugins-<version>-<slug>`. The `plugins` cargo feature, the lean build job,
its smoke and its dependency-shape guard all stay — what disappears is the download.
Feature owner: maintainer. Branch: `chore/retire-lean-artifact`.

## Specs

- **S1 (decision).** The lean archive stops being published. Exact user words:
  «Discontinuar el artefacto lean (3)» — "Dejar de publicar el artefacto sin runtime;
  alcanza a Scoop, winget, tap, setup y skills" — after the choice «Reabrir la decisión
  ahora». Every other variant stays as it is today.
- **S2 (what stays).** The `plugins` feature, Pillar VI.4 (`CONTRACT.md:285-286`) and
  `tests/lean_dependency_graph.rs` stay: a lean graph with neither `extism` nor `wasmtime` is
  still required, and still enforced by `scripts/check.sh:141-156` and `ci.yml:60-66`. What
  leaves the *release workflow* is the lean `build` job and its `smoke` — jobs across eight
  targets that would produce nothing the release carries. `cargo install cutver` still builds
  the lean core, so the invariant keeps a real user.
- **S3 (release shape).** `release.yml` keeps one chain: `build-plugins` → `smoke-plugins` →
  `attest` → `publish`. `publish` downloads `asset-plugins-*`, `SHA256SUMS` lists only
  `cutver-plugins-*`, and `attest` runs the plugin-enabled linux artifact its own smoke
  exercised. No release step may assume a `cutver-<version>-<slug>` file exists, and the
  size report follows the one archive set that ships.
- **S4 (the repo's own install).** The install smoke (`release.yml:1180-1189`) installs
  through `cutver/setup` and must request the plugin-enabled build
  (`plugins: true`, documented at `docs/integrations/github-actions.md:18`); the default
  resolves the lean archive and would fail once it is gone.
- **S5 (pins move with the code).** Every test that counts or names the two-asset
  arrangement changes in the same pull request: `tests/lean_dependency_graph.rs:317`
  (`checked == 2`), `:198` (size report per build job),
  `tests/release_metadata_ownership.rs:82-116` (one packaging step per matrix),
  `tests/release_pipeline_contract.rs:19-25` (`JOBS`), `:827-836` (`publish.needs`),
  `:852-874`. Pins that already assert only `cutver-plugins-*` stay byte-identical.
- **S6 (no document promises a download that does not exist).** Every page that tells a
  reader to fetch the lean archive is rewritten in the same pull request:
  `README.md:117-119,129`, `docs/guides/installation.md:9-15`,
  `docs/guides/faq.md:51-63`, `docs/reference/plugins.md:7-9,40,47`,
  `docs/guides/plugin-overview.md:12`, `docs/reference/cli-tools.md:90`,
  `docs/integrations/github-actions.md:18`, `.agents/skills/cutver-install/SKILL.md:28`
  (a synced copy of `cutver/skills`, see S8), and the stale comment at
  `release.yml:998-1001`. `cargo install cutver` and `cargo install --features plugins`
  remain the documented developer routes.
- **S7 (announcement travels with the removal).** The release that stops publishing the
  archive says so in its own notes, names the replacement, and says that older releases
  keep their assets. `CONTRACT.md` has no clause naming release artifacts, so the
  two-release rename rule (Pillar VII.2, `CONTRACT.md:307-308`) does not apply; the
  judgement call is recorded in this document.
- **S8 (out of this repository).** `cutver/setup`'s default asset resolution, the Scoop
  bucket, the Homebrew tap and the winget manifests live elsewhere. Evidence says the
  three package managers already resolve `cutver-plugins-*` only, so they need no
  change; `cutver/setup` keeps its `plugins: true` path and its lean default until its
  own repository decides otherwise. Each of those repositories needs its own
  authorization.
- **S9 (non-goals, stated).** The container images keep the arrangement they have
  (`container.yml` has a lean job that owns `latest`; `Containerfile:11-13` takes
  `CUTVER_FEATURES`), and `cargo install cutver` keeps producing a lean binary. This change
  retires a *release asset*, not a build. The in-tree `.agents/skills/cutver-install/SKILL.md`
  is a synced copy of `cutver/skills` and it is corrected **here**. Reversed from the first
  decision ("correct it there, not locally"): a shipped catalog telling an agent to choose between
  two archives is a live defect for every session that reads it in this repository, and waiting on
  a sibling repository to remove it is waiting on nothing. Named risk: if a future sync runs
  sibling → local and `cutver/skills` has not received the same edit, this correction reverts
  silently, so `cutver/skills` is a required follow-up, not an optional one.

## Tasks

| ID | Task | Specs | Route | Commit |
| :- | :--- | :---- | :---- | :----- |
| T1 | `release.yml`: drop the lean asset upload, download only `asset-plugins-*`, install smoke asks for `plugins: true` | S3, S4 | inline | |
| T2 | Move the pins: upload count, packaging steps, `JOBS`, `publish.needs` | S5 | inline | |
| T3 | Rewrite every page that promises the lean download; retire the stale workflow comment | S6 | inline | |
| T4 | Release notes for the retiring release plus the external-repository note | S7, S8 | inline | |

## Release notes draft (paste into `.github/releases/<tag>.md` at release time)

> ### One archive per target
>
> The release page now carries only `cutver-plugins-<version>-<slug>` — the build with the
> WebAssembly runtime. The lean `cutver-<version>-<slug>` archive is no longer published; it was
> never what a package manager installed, and keeping two archives meant smoking and signing a
> binary nobody downloaded.
>
> Nothing you type changes: same commands, same JSON keys, same messages, same exit codes.
>
> If you install from source, `cargo install cutver` still builds the lean core and
> `cargo install cutver --features plugins` the plugin-enabled one. If your workflow downloads the
> lean archive, switch to the plugin-enabled one, or to `cutver/setup` with `plugins: true`.
> Releases cut before this one keep their assets.

The version stays the maintainer's call at bump time, so the file itself is written then as every
other notes file is; this section is the reviewed text it must carry.

## Log

- **L1** — «Bien, qué tenemos pendiente y lo que hablamos de deprecar la versión lean de
  cutver»
- **L2** — chose «Reabrir la decisión ahora» over reconstructing the earlier
  conversation from `odd/tasks/plugin-distribution-variants.md`.
- **L3** — chose «Discontinuar el artefacto lean (3)» over changing only the installer
  default, deprecating with a window, or removing the `plugins` feature.
- **L4 (evidence, exploration `mxb3xb4x-1-i799`).** Homebrew (`release.yml:1002-1005`),
  Scoop (`:1081-1082`) and winget (`scripts/winget-manifest.sh:38-46`) already consume
  only `cutver-plugins-*`; the lean asset's remaining consumers are direct downloaders
  and the `cutver/setup` default used by the install smoke. `release.yml:998-1001`
  claims in a comment that the lean build "keeps shipping as a release asset".
  `CONTRACT.md` never names a release artifact.
- **L5 (decision during T1).** The lean `build` and `smoke` jobs are deleted rather than kept as
  asset-less builders: eight cross builds and eight smokes of a binary nothing ships is cost with
  no output, and the 8-target cross-compile is already proven by the plugin matrix. `attest`
  switched to `asset-plugins-linux-x86_64`, so it still attests with the artifact its own smoke
  exercised, and the install smoke now passes `plugins: "true"`.
- **L6 (decision during T2).** `tests/release_pipeline_contract.rs` located the end of the
  `version` job by searching for `\n  build:\n`; it now anchors on `build-plugins`. The
  size-report test and the packaging-count pin were narrowed to the single archive set with
  their messages rewritten, so no assertion claims a matrix that no longer exists. Contract
  tests: `lean_dependency_graph` 7, `release_metadata_ownership` 2,
  `release_pipeline_contract` 51, all passing after the change.
- **L7 (defect T3 missed).** `docs/guides/plugin-github-publish.md:67-76` enumerates the release
  jobs and still said "Seven jobs" while naming `build` and `smoke` as jobs. Caught by a sweep for
  pages that list the pipeline, not by the doc walk — which only enforces line ceilings and links.
  Fixed in `docs(release): describe the five-job pipeline`: five jobs, one build, one smoke, and
  `publish` waits for four. Doc contract tests green (`ci_workflow_contract` 8,
  `documentation_examples` 2, `documentation_links` 2, `cli_reference_parity` 1).
- **L8 (verification unavailable, and what stood in for it).** The independent `gentle-ai-verify`
  run failed with `child exit unconfirmed after 1000ms; capacity quarantined` — an infrastructure
  failure, not a verdict. It was **not retried** (policy: report an unavailable verifier, never
  retry or swap executors), so **risk items 3 and 5 remain unverified by an independent reader** and
  this change must not be reported as independently verified. Inline checks done instead, recorded
  as the parent's own evidence rather than as verification:
  - the only `nullglob`/`GITHUB_STEP_SUMMARY` loop left is inside `build-plugins`
    (`release.yml:370-382`), and it measures a `dist/` its own packaging step filled;
  - `sha256sum cutver-plugins-*` (`:632`) matches the archives `build-plugins` uploads, and fails
    loudly rather than writing an empty file if they are absent;
  - `pattern: asset-*` (`:626`) still matches `asset-plugins-*`, and no step references `asset-<slug>`;
  - `attest` downloads `asset-plugins-linux-x86_64` (`:487`) produced by `smoke-plugins`, and its
    unpack glob is `extract/cutver-plugins-*/cutver` (`:456-458`) — no `extract/cutver-*/` remains;
  - no current document enumerates seven jobs or two artifacts; the remaining hits are
    `docs/adr/0006` (history, and "two artifacts" there means two binaries, not two archives) and
    `.github/releases/v0.22.*` (history).
- **L9 (the three debts the exploration left, paid).** `docs/internals/machine-contract-surfaces.md`
  carried a sample payload whose artifact declaration was described as "lean binaries"; it now says
  "release archives", which is what `dist/` holds. `.agents/skills/cutver-install/SKILL.md` no longer
  offers a choice between two archives (see the S9 reversal above). And
  `odd/tasks/plugin-distribution-variants.md` — the document that recorded Decision A and the tap and
  bucket plan — gained a supersession banner, because a future session reading it as a live plan would
  reinstate exactly what this change removes.
- **L10 (CI).** PR **#467** (`feat(release)!: stop publishing the lean archive`, branch
  `chore/retire-lean-artifact`, head `c5a0439`) is green on run **47594265361**: `CI gate`,
  `Exactly one type label`, `Publish dry-run`, and all five test legs, `mergeStateStatus: CLEAN`. The
  gate step this host cannot run (`clippy --target x86_64-unknown-linux-gnu --features plugins`) is
  exercised natively by the `Test with plugins feature (ubuntu-latest)` leg on that triple, and the PR
  body now says that instead of claiming `CI gate` runs the cross variant.
- **L11 (`cutver/skills`, authorized by the maintainer).** `skills/cutver-install/SKILL.md` in
  `D:/development/workspaces/skills` offered the lean archive as an install choice; committed as
  `0495b4c` with one published build and the lean core from source. **Not pushed** (publishing that
  repository is the maintainer's decision), and therefore `skills-lock.json`'s `computedHash` for
  `cutver-install` is stale: repinning runs through the external installer, never by hand, and the
  installer resolves `cutver/skills` from GitHub — so the repin waits for `0495b4c` to reach the
  remote.
