# winget — publishing cutver to microsoft/winget-pkgs

Status: **started.** Branch: `feat/winget-package`. Base: `main` at `ab3618f`. Executes T12 of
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

- **T1 — The manifest, generated from the sums the tap already reads.** (S2, S4) A step in the `publish`
  job writes the three files `microsoft/winget-pkgs` requires — version, `en-US` locale and installer —
  under `manifests/c/cutver/cutver/<version>/`, with `ManifestVersion: 1.28.0`, `InstallerType: zip`,
  `NestedInstallerType: portable`, one installer node per Windows architecture and
  `InstallerSha256` read from `dist/SHA256SUMS` exactly as the Scoop step reads it. It runs after
  `Promote the draft release` (`release.yml:932`), because winget's validation downloads the installer
  URL and a draft's assets are not downloadable yet.
- **T2 — The submission step, and the token it needs.** (S5, S7) A second step forks
  `microsoft/winget-pkgs` under the token's user, commits the three files on a `cutver-<version>`
  branch and opens the pull request, all through the REST API (`gh api`), so the job adds no `git clone`
  and the four-clone pin stays true. Gated on `channel == 'stable'`; a missing
  `secrets.WINGET_PKGS_TOKEN` fails the step with an `::error::` naming the classic `public_repo` PAT,
  because a GitHub App token cannot own a fork (winget-create #677).
- **T3 — The pins that move on purpose, and the ones that must not.** (S6) A contract test extracts the
  three heredocs from the workflow and asserts every field winget validates — identifier, version,
  schema, installer type, nested path, alias and the two sums — the way the formula and the bucket are
  already pinned. `PACKAGE_MANAGER_STEPS` keeps its four entries (winget clones nothing) and the skip
  notice learns to name winget.
- **T4 — Say it where a user looks.** (S1) `docs/guides/installation.md`, the README table and the
  `cutver-install` skill gain winget, with the honest caveat S7 forces: the pull request is validated and
  merged by winget's moderators, so a fresh release reaches winget a day or two behind the release page.
- **T5 — Close T12.** (S7) Mark T12 of `odd/tasks/release-channel-dogfooding.md` done, pointing here, and
  record what only a real submission can prove: that the moderation pipeline accepted the manifest.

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
