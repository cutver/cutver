# The winget manifest stops needing a release to be fixed

Status: **T1-T5 implemented, awaiting verification.** Branch: `fix/winget-manifest-without-a-release`. Base: `main` after v0.22.1. Follows
`odd/tasks/winget-package.md`, whose two real defeats were both found by winget's own pipeline.

## Specs

- **S1.** «falló de nuevo la pr, mira la guía a la que hacen referencia para que dejes de estar cortando release
  por winget sin cambios en la tool» — the manifest is a **derived artifact**, not code. Correcting it must not
  require a version bump, and no release may be cut whose only content is a manifest repair.
- **S2.** One generator, two callers. The release job and a manual dispatch must run the same script, so a
  manifest fixed by hand cannot diverge from the one the next release writes.
- **S3.** What the guide prescribes stays human. `Validation-Executable-Error` means the validation environment
  could not run the executable; the remedy is a pull-request comment naming the executable and its argument,
  and `Any remaining ... requires administrator review; community moderators cannot resolve or waive it`
  (`doc/ValidationFailureGuide.md`). Nothing here tries to encode that as code or as a manifest field.
- **S4.** The pins move with the code. Every field `tests/release_pipeline_contract.rs` pins today must still
  be pinned after the generation leaves the workflow, and the workflow must still prove it calls the script.
- **S5.** The live pull request keeps working. Whatever this changes, the next dispatch must be able to repair
  an already-open version without opening a second one for the same identifier.

## Tasks

- **T1 — The generator becomes a script.** *(written, L3)* (S1, S2) `scripts/winget-manifest.sh <tag> <dist-dir> <out-dir>`
  writes the three files the pipeline requires, with the schema headers, the pinned raw license URL, and both
  installer nodes, reading the sums from `<dist-dir>/SHA256SUMS`. The release step calls it.
- **T2 — The submission becomes a script.** *(written, L3)* (S1, S2, S5) `scripts/winget-submit.sh <version> <manifests-dir>`
  forks, branches, puts the files, and opens the pull request, or refreshes the branch when one is already open.
  The release step calls it, and the manual workflow calls both.
- **T3 — A manual dispatch repairs a version.** *(written, L3)* (S1, S5) `.github/workflows/winget-resubmit.yml`, dispatch-only,
  takes a tag, downloads that release's assets, regenerates the manifests with the same script and submits
  them. No version bump, no release, no changelog.
- **T4 — The pins follow the code.** *(written, L3)* (S4) The contract test reads the scripts instead of the workflow heredocs,
  keeps every assertion it has, and adds one that the workflow step runs the script rather than reimplementing
  it.
- **T5 — Record what the two defeats taught.** *(written, L3)* (S3) `odd/tasks/winget-package.md` gains the entry that says
  neither defeat was a code defect in cutver and neither was fixable by a release.

## Log

**L1.** «falló de nuevo la pr, mira la guía a la que hacen referencia para que dejes de estar cortando release
por winget sin cambios en la tool»

**L2.** Diagnosis from the guide and from measurement: `#493180` carried `Validation-Executable-Error`;
`cutver.exe` with no arguments exits **2** and `cutver.exe --version` exits **0**, which is the guide's named
cause for a command-line tool. The remedy is a pull-request comment naming the executable and argument for a
Windows Package Manager administrator — not a manifest field, not a new version. Commented on `#493285` with
the three measured exit codes and closed `#493180` as superseded.

**L3.** T1-T5 written: `scripts/winget-manifest.sh`, `scripts/winget-submit.sh`,
`.github/workflows/winget-resubmit.yml`, the release step reduced to two call sites, and the pins moved to the
scripts with two new ones (the step calls the scripts instead of reimplementing them, and the dispatch repairs a
released version without a release). Contract suite 49 passed. Six mutations each fail the pin they belong to:
the two `WIN_*` values swapped, one schema header dropped, `LicenseUrl` back at `/blob/main/`, the pull-request
count back inside `$( … )`, `content="$(base64 …)"` restored, and the step regrown with a manifest field.
