# attestations-travel-with-release

The gate verdicts a release enforced do not travel with the release: they live only in the CI run's
`attestations` artifact and in a gitignored `.cutver/`. A reader who downloads the release can verify the bytes
and cannot see that the smoke matrix passed for that commit — the thing `publish` refused to proceed without.
`odd/tasks/gate-attestation-gaps.md` holds the analysis and the three candidate improvements; this document is
the specification of the first and third.

Spec: this document (read to `## Log`). Status: delivered (PR #427).

## Specs

- **S1.** The release carries the verdicts it enforced. The publish path attaches the gate attestations of the
  release commit to the GitHub release, next to the archives and `SHA256SUMS`, so a reader of the release page
  sees them without opening a CI run. The files are already in the workspace when `publish` runs.
- **S2.** The attached verdict says what it is worth: a sentence on the release page and in the docs states
  that an attestation is an unsigned record a workflow wrote, that anyone can forge one, and that its trust
  equals the trust in the machine and repository that produced it. A reader who trusts it without that
  sentence trusts the wrong thing.
- **S3.** The word "attestation" is disambiguated where the gates are documented: cutver's gate verdict is data
  with no signature and no key; sigstore's attestation/signature is the cryptographic record in
  `SHA256SUMS.bundle`. Two different guarantees, one word today, nothing written down.
- **S4.** The version field's one-directional promise stays as decided in #409/#412 and is not changed by this
  work: the reader is total, so an unknown `schemaVersion` still reads as the current shape rather than
  disabling a gate that passed. This document records that decision instead of re-opening it.
- **S5.** Signing the verdicts is out of scope here and stays recorded as the third candidate in
  `odd/tasks/gate-attestation-gaps.md`; S2's sentence is a prerequisite of it, not a substitute.

## Tasks

- **T1** — S1: attach the attestations to the release. `.github/workflows/release.yml`'s publish path,
  `tests/release_pipeline_contract.rs` pinning what is attached and in which order, and the docs that list the
  release assets. Commit: `feat(release): publish the gate verdicts with the release`
- **T2** — S2-S3: the two prose fixes, in the release-tail page and the reference row that documents `attest`,
  plus the sentence the template/guide repeats. Commit: `docs: say what an unsigned verdict is worth`

## Log

- **L1** (user, verbatim): «Hay que terminar todo lo pendiente de una buena vez, la v0.22.0 stable no sale
  hasta estar todo lo que pueda afectar a un usuario, iremos incrementando el rc ameida que tengamos que sacar
  nuevas versiones».
- **L2** (evidence). `odd/tasks/gate-attestation-gaps.md` is the analysis, from release run `45926734505` and
  `main` at `135a34d`: the assets are the 16 archives plus `SHA256SUMS` and `SHA256SUMS.bundle`; `.cutver/` is
  gitignored (`.gitignore:11`); the files are in the workspace at the point `publish` runs, so attaching them
  needs no new build step. Item 2 of that analysis (`schemaVersion` ignored by the reader) is a decision, not a
  defect, and S4 keeps it.
- **L3** (scope). Signing stays out: it is `cosign attest` on the keyless flow the checksums already use, a
  larger change than attaching, and S2's sentence is what a signature would otherwise be read as a substitute
  for.
