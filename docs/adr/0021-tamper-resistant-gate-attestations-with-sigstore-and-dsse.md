# ADR-0021: Tamper-resistant gate attestations with Sigstore bundles and DSSE

**Status**: accepted
**Date**: 2026-12-30
**Owner**: repository maintainer
**Review date**: 2027-06-30
**Issue**: #561
**Supersedes**: [ADR-0009](0009-sign-an-attestation-over-a-frozen-projection.md)

**Implementation**: tracked in #561 (not started).

## Context

Gate verdicts under `.cutver/attestations/<gate>.json` are currently **unsigned local JSON records**:

- `crates/cutver-core/src/config/gates.rs:19-23` states that attestations are data, not trust:
  `cutver` signs nothing, verifies no signature, and talks to no network.
- `crates/cutver-core/src/config/gates/store.rs:42-57,190-194` reserves `timestamp`, `artifacts`, and
  `signature { scheme, value }` ahead of the v1.0.0 freeze (#449 S2), always writing them as `None`.
- `crates/cutver-core/src/config/gates/table.rs:15-22` defines `[gates]` with only `dir` and
  `require`; no trust root configuration exists.
- `crates/cutver-core/src/bump/exec/guard.rs:82-92` checks only `covers(commit)` and
  `conclusion.passed()` during `cutver release publish`.
- `.github/workflows/release.yml:529,725-751` writes verdicts unsigned in `attest` and attaches them
  unsigned to the GitHub Release, outside `SHA256SUMS`. See
  [Wiring gates into a release](../guides/gates.md) for the current contract.

[ADR-0009](0009-sign-an-attestation-over-a-frozen-projection.md) was deferred on 2026-12-09 because
its spike evaluated only the monolithic `sigstore` crate (`sigstore/sigstore-rs` 0.15.1, now 0.16.0),
which raises `compile_error!` unless `native-tls` (OpenSSL) or `rustls-tls` (`aws-lc-rs`, requiring
C/cmake/NASM) is selected (`src/crypto/backend/mod.rs`), and provides no plain-key signing path. It
also defined a custom JCS projection that no external verifier understands.

Two facts changed in December 2026:

1. The official modular workspace **`sigstore/sigstore-rust` v0.18.0** (`sigstore-types`,
   `sigstore-crypto`, `sigstore-verify`, `sigstore-sign`, `sigstore-bundle`, `sigstore-trust-root`)
   allows `sigstore-verify` with `default-features = false` (no `aws-lc-rs`, no OpenSSL, no `tuf` or
   `tokio` networking) and exposes a pluggable `sigstore_crypto::CryptoProvider` trait
   (`install_default_provider`). That enables a pure-Rust verification backend (`ed25519-dalek`,
   `p256`, `p384`, `sha2`) with zero C toolchain across all eight release targets.
2. Cutver's release workflows now emit SLSA Build Provenance through `actions/attest@v4`, making
   **in-toto Statement v1 + DSSE + Sigstore Bundle v0.3** the native envelope of the entire release
   pipeline.

## Threat model

| Threat | Mitigation |
| :--- | :--- |
| File or transit tampering (hand-editing `.cutver/attestations/<gate>.json` or altering release assets) | DSSE + in-toto Statement v1 signature verified fail-closed before tagging and on inspection |
| Static secret theft or same-runner forgery (`publish` forging a `smoke` verdict) | Keyless OIDC + Fulcio + Rekor + reusable-workflow privilege separation (`job_workflow_ref`) |
| Smoke-to-publish TOCTOU artifact swap | Bind `artifacts` SHA-256 digests alongside `gitCommit` inside in-toto `subject` |
| Trust-root downgrade in configuration | Declarative `[gates.trust]` in `cutver.toml`, protected by `CODEOWNERS` and branch rulesets |
| Replay, backdating, or stale verdict reuse | RFC 3339 `timestamp`, `max_age`, Rekor/RFC 3161 TSA timestamp, and exact `commit`/`package` binding |

## Decision

Six rules.

1. **Standard in-toto Statement v1 + DSSE envelope, replacing ADR-0009's custom JCS projection.**
   Gate attestations use `predicateType = "https://cutver.dev/attestations/gate/v1"`.

   ```json
   {
     "_type": "https://in-toto.io/Statement/v1",
     "subject": [
       { "name": "git-commit", "digest": { "gitCommit": "<40-or-64-hex>" } },
       { "name": "<artifact-filename>", "digest": { "sha256": "<hex>" } }
     ],
     "predicateType": "https://cutver.dev/attestations/gate/v1",
     "predicate": {
       "gate": "<gate>",
       "commit": "<40-or-64-hex>",
       "conclusion": "success",
       "timestamp": "<RFC-3339-UTC>",
       "run": "<URL>",
       "package": null
     }
   }
   ```

   Existing v1 additive fields in `crates/cutver-core/src/config/gates/store.rs` (`timestamp`,
   `artifacts`, `signature { scheme, value }`) remain intact and are populated when signing;
   unsigned records stay readable for repositories that configure no `[gates.trust]` policy.

2. **Primary CI scheme: keyless Sigstore (`sigstore-bundle-v0.3`) with workflow isolation.**
   In CI, `cutver gate attest` mints an OIDC identity token, obtains a short-lived Fulcio
   certificate, logs the DSSE envelope to Rekor (with an RFC 3161 TSA timestamp), and emits a Sigstore
   Bundle v0.3. Sensitive gates run inside a dedicated reusable workflow so Fulcio stamps a distinct
   `job_workflow_ref` that `release.yml`'s `publish` job cannot forge.

3. **Secondary offline/air-gapped scheme: `ed25519` (or KMS/hardware-backed Ed25519).**
   Environments without OIDC sign the exact same DSSE/in-toto payload with `ed25519` (or an external
   KMS/hardware signer). Private keys must never reside on the runner executing `publish`.

4. **Pure-Rust verification outside `cutver-core`.**
   Signature verification uses `sigstore-verify 0.18.0` with `default-features = false` and a
   pure-Rust `sigstore-crypto::CryptoProvider` (`ed25519-dalek`, `p256`, `p384`, `sha2`) placed in a
   CLI/workspace module or separate crate outside `cutver-core`. The engine stays lean
   (`tests/lean_dependency_graph.rs`) and default builds across all eight release targets require no
   C compiler, cmake, or NASM.

5. **Declarative trust root (`[gates.trust]`) and `cutver gate verify` surface.**
   Per-gate trust policies live under `[gates.trust]` in `cutver.toml`:

   ```toml
   [gates.trust.smoke]
   issuer = "https://token.actions.githubusercontent.com"
   workflow_ref = "cutver/cutver/.github/workflows/gate-smoke.yml@refs/heads/main"
   max_age = "24h"
   # Offline alternative:
   # public_keys = ["ed25519:<hex-or-base64>"]
   ```

   Verification lives under `cutver gate verify` — the slot reserved by
   [ADR-0008](0008-group-the-command-surface-by-noun.md) — keeping the `gate` noun symmetric
   (`gate add|remove|list|attest|verify`) instead of introducing a top-level `attestation` noun.
   Third-party auditors without `cutver` can verify the standard Sigstore bundle directly with
   `gh attestation verify` or `cosign`.

6. **Fail-closed verification with three separate verdicts.**
   Both `cutver gate verify` and `guard::verify_gates` (during `cutver release publish` whenever
   `[gates.trust]` covers a required gate) report three verdicts that never merge:
   - **Integrity** (always offline): valid DSSE/PAE signature, Fulcio certificate chain or trusted
     public key, and offline Rekor/TSA proof.
   - **Compliance**: `commit` matches target/HEAD, `conclusion == success`, `package` matches (when
     independent), `timestamp` is within `max_age`, `artifacts` SHA-256 digests match files on disk
     when supplied, and signer identity matches `[gates.trust]`.
   - **Freshness** (opt-in online flag): live Rekor inclusion and TUF trusted-root refresh.

   Unknown `scheme`, unknown `predicateType`, untrusted signer, digest mismatch, or a missing
   signature on a gate covered by `[gates.trust]` are hard refusals.

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| Keep ADR-0009's custom JCS projection + `ed25519` only | Smaller code surface | **rejected** — static secret exposure risk and non-standard format no external verifier reads |
| Shell out to `gh attestation verify` or `cosign` | No crypto crates in Rust | **rejected** — forces external binaries at runtime and cannot enforce `[gates.trust]` policy offline |
| Monolithic `sigstore` (`sigstore-rs` 0.16.0) with `aws-lc-rs` | Single crate dependency | **rejected** — forces C/cmake/NASM toolchains into default builds for eight targets |
| Add a top-level `cutver attestation verify` noun | Mirrors `gh attestation verify` | **rejected** — violates [ADR-0008](0008-group-the-command-surface-by-noun.md) and splits `gate attest` from its verifier |
| **This record**: `sigstore-rust` v0.18.0 + in-toto/DSSE + `[gates.trust]` + `gate verify` | New verification crate and pure-Rust `CryptoProvider` adapter | **accepted** |

## Consequences

- **Easier**: gate verdicts share the same in-toto/DSSE/Sigstore v0.3 standard as Cutver's SLSA
  Build Provenance, making external audits possible with standard tools.
- **Easier**: keyless CI signing with reusable-workflow isolation removes long-lived signing keys
  and prevents the `publish` job from forging `smoke` verdicts.
- **Easier**: `cutver-core` keeps its lean dependency graph and all eight release targets stay
  buildable without a C toolchain.
- **Harder**: requires implementing and testing a pure-Rust `CryptoProvider` adapter and pinning a
  `trusted_root.json` with an expiry/refresh policy for offline verification.
- **Harder**: repositories adopting keyless CI enforcement must isolate sensitive gates in a
  reusable workflow so `job_workflow_ref` differs from the publishing workflow.

## Traceability

- Implementation issue: #561 (slices S1–S5).
- Supersedes: [ADR-0009](0009-sign-an-attestation-over-a-frozen-projection.md).
- Command surface: [ADR-0008](0008-group-the-command-surface-by-noun.md) (reserves `gate verify`).
- Boundary: [`CONTRACT.md`](../../CONTRACT.md) (additive growth and external crate justification).
- Evidence: `crates/cutver-core/src/config/gates.rs`, `crates/cutver-core/src/config/gates/store.rs`,
  `crates/cutver-core/src/config/gates/table.rs`, `crates/cutver-core/src/bump/exec/guard.rs`,
  `tests/lean_dependency_graph.rs`.
- Standards: in-toto Statement v1, DSSE v1.0.2, Sigstore Bundle v0.3, RFC 3161.
