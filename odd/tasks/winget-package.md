# winget — publishing cutver to microsoft/winget-pkgs

Status: **closed (PR #430, live in `microsoft/winget-pkgs#493285`).** Branch: `feat/winget-package`. Base: `main` at `ab3618f`. Executes T12 of
`odd/tasks/release-channel-dogfooding.md` (the last open task of that document) as a workflow job, the
shape the maintainer chose in L2.

## Specs

- **S1.** «una de las cosas pendientes que tenemos es hacer la herramienta disponible en winget» — winget
  becomes a delivery surface of this repository, not a document about one. The deliverable is an installable
  package, `winget install <PackageIdentifier>`, produced by the release pipeline.
- **S2.** One build per package manager, and it is the plugins build under the name `cutver`
  (`odd/tasks/release-channel-dogfooding.md:39-44`, S8 there). winget inherits that rule: no second
  `cutver-plugins` package, no lean-build manifest.
- **S3.** Stable-only, the same gate the Homebrew tap and the Scoop bucket already use
  (`odd/tasks/release-channel-dogfooding.md:162-167`, D3). A prerelease release publishes nothing to winget.
- **S4.** Version, installer URL and SHA-256 come from the same `dist/SHA256SUMS` the tap reads, so a
  manifest can never describe a file the release does not carry
  (`odd/tasks/release-channel-dogfooding.md:125-131`, T12).
- **S5.** The update is a workflow job with a token, «como el tap» (L2), not a documented manual command.
- **S6.** The manifest fields are pinned by a test, the way `tests/release_pipeline_contract.rs` pins the
  workflow (T12). A field that drifts from the workflow fails the suite instead of shipping.
- **S7.** The manifest lives in `microsoft/winget-pkgs`: the update is a pull request against a third-party
  repository with its own validation pipeline, so it is **not** synchronous with a release and its merge
  latency is not this pipeline's business (T12, `release-channel-dogfooding.md:345-361` L11).

## Tasks

Order is deliberate: the manifest is generated and pinned before anything opens a pull request against a
repository this project does not own, and the external surface is documented last, once the fields it
describes can no longer move.

- **T1 — The manifest, generated from the sums the tap already reads.** *(done, L7)* (S2, S4) A step in the `publish`
  job writes the three files `microsoft/winget-pkgs` requires — version, `en-US` locale and installer —
  under `manifests/c/cutver/cutver/<version>/`, with `ManifestVersion: 1.28.0`, `InstallerType: zip`,
  `NestedInstallerType: portable`, one installer node per Windows architecture and
  `InstallerSha256` read from `dist/SHA256SUMS` exactly as the Scoop step reads it. It runs after
  `Promote the draft release` (`release.yml:932`), because winget's validation downloads the installer
  URL and a draft's assets are not downloadable yet.
- **T2 — The submission step, and the token it needs.** *(done, L7)* (S5, S7) A second step forks
  `microsoft/winget-pkgs` under the token's user, commits the three files on a `cutver-<version>`
  branch and opens the pull request, all through the REST API (`gh api`), so the job adds no `git clone`
  and the four-clone pin stays true. Gated on `channel == 'stable'`; a missing
  `secrets.WINGET_PKGS_TOKEN` fails the step with an `::error::` naming the classic `public_repo` PAT,
  because a GitHub App token cannot own a fork (winget-create #677).
- **T3 — The pins that move on purpose, and the ones that must not.** *(done, L7)* (S6) A contract test extracts the
  three heredocs from the workflow and asserts every field winget validates — identifier, version,
  schema, installer type, nested path, alias and the two sums — the way the formula and the bucket are
  already pinned. `PACKAGE_MANAGER_STEPS` keeps its four entries (winget clones nothing) and the skip
  notice learns to name winget.
- **T4 — Say it where a user looks.** *(done, L7)* (S1) `docs/guides/installation.md`, the README table and the
  `cutver-install` skill gain winget, with the honest caveat S7 forces: the pull request is validated and
  merged by winget's moderators, so a fresh release reaches winget a day or two behind the release page.
- **T5 — Close T12.** *(done, L7)* (S7) Mark T12 of `odd/tasks/release-channel-dogfooding.md` done, pointing here, and
  record what only a real submission can prove: that the moderation pipeline accepted the manifest.

- **T6 — The submission, tested by running it.** (S6) Not started, and deliberately not folded into T1-T3:
  a Rust test that extracts this step's script, stubs `gh` and `base64`, and asserts the three outcomes
  end to end — a failed lookup fails the step, one open pull request opens exactly one PR, an existing one
  opens none. Today those three outcomes are pinned textually and were proven twice with stubs by hand; a
  committed harness is its own change, with its own risks on a repository whose gate runs on Linux and
  Windows, so it is a task rather than a line smuggled into a correction.

## Log

**L1.** «una de las cosas pendientes que tenemos es hacer la herramienta disponible en winget»

**L2.** Decision taken by the maintainer when asked how the manifest reaches `microsoft/winget-pkgs`:
option «Job del workflow con token, como el tap» — a workflow job that opens the PR, automating from the
first cut, accepting that the first submission to a third-party repository still needs explicit consent.

**L3.** Exploration evidence (read-only, `odd/tasks/release-channel-dogfooding.md` + `release.yml`): T12 is
the only open task of that document; no winget file, script or workflow exists in the tree; Scoop and
Homebrew manifests are heredocs inside `release.yml` pushed to `Row0902/scoop-bucket` and
`Row0902/homebrew-tap`; the Windows assets are `cutver-plugins-<ver>-windows-x86_64.zip` and
`cutver-plugins-<ver>-windows-arm64.zip`, each a directory holding `cutver.exe`; three pins in
`tests/release_pipeline_contract.rs` will have to move on purpose —
`:1283-1291` (four package-manager steps), `:1300-1306` (exactly four token clones) and `:1327-1338` (the
skip notice naming only Homebrew and Scoop).

**L4.** Identifier decision, taken by the maintainer when shown that winget has no rename: `cutver.cutver`,
`Publisher: Cutver`, matching the organization that owns the project (precedent: `charmbracelet.crush`).

**L5.** Research, external and read-only: winget-pkgs requires a **multi-file** manifest (singleton
prohibited) and recommends schema **1.28.0**; `InstallerType: zip` with `NestedInstallerType: portable`,
`NestedInstallerFiles[].RelativeFilePath` carrying the in-archive directory with a backslash, and
`InstallerSha256` mandatory and computed over the zip; x64 and arm64 coexist as two installer nodes under
one `PackageVersion` (merged example: `charmbracelet.crush` 0.30.3). `wingetcreate` forks under the token's
user and needs a **classic** PAT with `public_repo`; a GitHub App installation token cannot open the pull
request (winget-create #677). The L2 choice therefore holds in shape and not in credential.

**L6.** The generation block was executed against a synthetic `dist/SHA256SUMS` before being trusted, and
that caught one real defect: `ReleaseNotesUrl` pointed at `/releases/download/` instead of
`/releases/tag/`. After the fix the three files parse as YAML, declare `ManifestVersion: 1.28.0`, and pair
each architecture with its own archive and its own sum (`aaa111` for x64, `ccc333` for arm64 — not swapped).
The missing-token path was exercised the same way and exits 1 with the `::error::` naming `public_repo`.

**L7.** Independent verification of the first commit (`3915d03`) found two defects, both real, both
fixed in `dbec596`, plus three advisories. **B1:** the step read `gh pr list` inside
`[ "$( … )" != "0" ]`, where a failed lookup collapses into an empty string — `"" != "0"` is true — so a
rate limit or a 5xx printed "already open", exited 0 and opened nothing, which is the one outcome this
surface must never report as green. The count is now captured on its own line. **B2:** S6 was not met —
six mutants stayed green under the pin (the two `WIN_*` values swapped, the x64 node reading the arm64
archive's hash, `DIR` without the identifier, an unchecked `PackageVersion`, a changed locale, and
`ReleaseNotesUrl` back at `/releases/download/`, the very defect L6 caught by hand). Each is now pinned by
identity rather than by variable name, and a mutation check showed every new pin failing on its own
mutant. The first mutation attempt was itself invalid — it swapped whole lines, names included, so only
the line order moved — and the pin was re-checked with the values swapped and the names kept, which is
what S6 actually claims.

Advisories accepted without a correction: the fork-wait loop ends in a bare `gh api` failure rather than
an `::error::` naming the wait; the token is checked after the release is already public, so a missing
secret fails a published release (the L2 decision, and a preflight would block a release over one
surface); and a re-run deletes and recreates the branch, which can disturb an already-open pull request
(UNVERIFIED without the real API). The `sed` that stripped ten spaces was dead and is gone.

Gate after the correction: `scripts/check.sh` 9 passed, 0 failed, with `clippy` for the linux plugins
feature reported as not run here (no `x86_64-linux-gnu-gcc` on this machine), never as a pass.

**L8.** The second verification closed B1 and B2 and raised three advisories of the same class as B1, all
three of them a failed substitution swallowed by an otherwise successful command. Two are now fixed and
pinned: `base64` is captured on its own line, because a `base64` failure inside `-f content="$( … )"` was
swallowed by a successful PUT that committed an empty body; and both `SHA_WIN_*` captures end in
`|| true`, because under the runner's `-e` the assignment aborted the step before the `::error::` that
names the missing sum — the message was dead code. The third advisory is not a code defect but a limit of
any textual pin: `prs=$(gh pr list …) || true`, or a `shell:` override without `-e`, puts the original
green false failure back, so both shapes are now asserted absent.

Recorded as T6 rather than silently dropped: the end-to-end submission test. Its absence is a covered gap,
not an oversight — the three outcomes are pinned textually and were reproduced with stubs twice, but a
committed harness belongs to its own change.

**L9.** Closed on `feat/winget-package`: `3915d03` (the surface), `dbec596` (B1 and B2), `2d32732` (the three
advisories). Final gate on `2d32732`: 9 passed, 0 failed, `clippy` for the linux plugins feature **not run**
here because `x86_64-linux-gnu-gcc` is not on this machine — reported as unrun, never as a pass. Contract
suite: 46 tests, the six winget pins among them, each proven to fail on the mutant it was written for.

What is still open, and it is not this branch's to close: `secrets.WINGET_PKGS_TOKEN` does not exist yet
(L4's instructions stand), and no submission has been made, so nothing here proves that
`microsoft/winget-pkgs` accepts the manifest or how long a moderator takes. T6 (the end-to-end submission
test) is deliberately deferred. The first stable release after the secret exists is the one that answers
the first question; until then the in-repo deliverable is what is verified.

**L10.** The first dispatch of `v0.22.0` was refused before writing anything: «the minor release over
'v0.22.0-rc.2..HEAD' declares no compatibility decision». The declaration existed and was correct — the
squash merge of #431 concatenated the branch's three commit messages, so its `NO-BREAKING-CHANGE:` paragraph
stopped being the last block and a `Risk: none` line took its place. A squash merge does not preserve a
commit's footers as footers; the message that reaches `main` is the merge's own. This commit is the
declaration again, as the last paragraph, so the range carries one the classifier reads.

**L11.** The first real submission, `microsoft/winget-pkgs#493180`, failed `02. Manifest Validation` with
`SchemaHeaderNotFound` three times: each of the three files must open with
`# yaml-language-server: $schema=https://aka.ms/winget-manifest.<ManifestType>.1.28.0.schema.json`, and every
one of them opened with `PackageIdentifier:` instead. Found by winget's validation, not by anything in this
repository — the six pins covered the fields and the shape, and none covered the header, which is the one line
of a manifest that is a comment. Two things were fixed: the generator emits the header, escaped as `\$schema`
because these heredocs are unquoted and an unescaped `$schema` expands to nothing and quietly emits
`=https://…`; and a pin now reads the step's **raw** text, because `run_script` filters comment lines on
purpose and the header is exactly such a line. Both mutants — dropping the escape, dropping one header — fail
the pin.

**L12.** `microsoft/winget-pkgs#493285` was labelled `URL-Validation-Error` within two minutes of opening.
The URL was not the installer: `LicenseUrl` pointed at `https://github.com/cutver/cutver/blob/main/LICENSE`
and the validator got `503 ServiceUnavailable` for it. Three direct requests afterwards returned `200`, so the
503 was GitHub's, not the manifest's — but a validator that fetches every URL will meet it again, and the blob
page at `main` describes whatever the branch holds rather than the release the manifest describes. The
generator now emits `https://raw.githubusercontent.com/cutver/cutver/${TAG}/LICENSE`, a pin holds it, and the
live pull request was corrected by hand the same way. This is the second defect in a row that only winget's
own pipeline could find: the first was a missing schema header, this was a URL that answers 503 under load.

**L13.** Both defeats were found by winget's own pipeline, and neither was a defect in cutver's code: the
manifest is a derived artifact, not source. `#493180` was a missing schema header and `#493285` was a
license URL that answered 503 — one line of YAML each, in files this repository generates and does not own
once submitted. Neither needed a release either, and each got one anyway, because the generator and the
submission only existed inside a `publish` step that only a release could run.

That is what `odd/tasks/winget-manifest-without-a-release.md` changes (S1, S2): `scripts/winget-manifest.sh`
writes the three files and `scripts/winget-submit.sh` refreshes the branch and opens or reuses the pull
request, so the release job and the dispatch-only `.github/workflows/winget-resubmit.yml` run the same two
scripts. A third manifest defect is now repaired by a dispatch against the tag that already exists — no
version bump, no changelog, no release whose only content is a manifest repair — and a repair made by hand
cannot diverge from the manifest the next release writes, because there is only one writer.

**L14. Live in winget (2026-12-01).** `microsoft/winget-pkgs#493285` (`0.22.1`) was merged on
`2026-12-01T18:51:55Z` (`Moderator-Approved`, `Validation-Completed`, `Publish-Pipeline-Succeeded` at
`2026-12-01T20:49:12Z`) after the PR comment naming `cutver.exe` exit codes resolved
`Validation-Executable-Error`; `#493180` (`0.22.0`) was closed as superseded. Verified live on Windows:
`winget search cutver` returns `Cutver | cutver.cutver | 0.22.1 | winget`.
