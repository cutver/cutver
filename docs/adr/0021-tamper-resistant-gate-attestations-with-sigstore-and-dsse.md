# ADR-0021: Tamper-resistant gate attestations with Sigstore bundles and DSSE

**Status**: accepted
**Date**: 2026-12-30
**Updated**: 2026-12-31
**Owner**: repository maintainer
**Review date**: 2027-06-30
**Issue**: #561
**Supersedes**: [ADR-0009](0009-sign-an-attestation-over-a-frozen-projection.md)

**Implementation**: offline DSSE + Ed25519 (`--features attest-verify`), `[gates.trust]`, and `gate verify` merged in #568; keyless Sigstore OIDC (`--features attest-sigstore`) remains optional follow-up.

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
  unsigned to the GitHub Release, outside `SHA256SUMS`.

[ADR-0009](0009-sign-an-attestation-over-a-frozen-projection.md) stalled on 2026-12-09 because it
evaluated only monolithic `sigstore` (`sigstore/sigstore-rs` 0.15.1, now 0.16.0), which requires
`native-tls` (OpenSSL) or `rustls-tls` (`aws-lc-rs`, requiring C/cmake/NASM) and offers no plain-key
signing path. Two facts changed in December 2026:

1. **`sigstore/sigstore-rust` v0.18.0** allows `sigstore-verify` with `default-features = false`
   (zero `aws-lc-rs`, OpenSSL, `tuf`, or `tokio`) and exposes a pluggable `CryptoProvider` trait
   (`install_default_provider`) enabling a pure-Rust backend (`ed25519-dalek`, `p256`, `p384`,
   `sha2`) across all eight release targets.
2. Cutver's release workflows emit SLSA Build Provenance through `actions/attest@v4`, making
   **in-toto Statement v1 + DSSE + Sigstore Bundle v0.3** the pipeline standard, and the updated
   Platform Contract (`CONTRACT.md` Pillars I.4, VI.4, VII.1) allows opt-in pure-Rust Cargo features
   (including crypto and network) directly inside `cutver-core`.

## Threat model

| Threat | Mitigation |
| :--- | :--- |
| File or transit tampering (hand-editing `.cutver/attestations/<gate>.json` or altering assets) | DSSE + in-toto Statement v1 signature verified fail-closed before tagging and on inspection |
| Static secret theft or same-runner forgery (`publish` forging a `smoke` verdict) | Keyless OIDC + Fulcio + Rekor + reusable-workflow privilege separation (`job_workflow_ref`) |
| Smoke-to-publish TOCTOU artifact swap | Bind `artifacts` SHA-256 digests alongside `gitCommit` inside in-toto `subject` |
| Trust-root downgrade in configuration | Declarative `[gates.trust]` in `cutver.toml`, protected by `CODEOWNERS` and branch rulesets |
| Replay, backdating, or stale verdict reuse | RFC 3339 `timestamp`, `max_age`, Rekor/RFC 3161 TSA timestamp, and `commit`/`package` binding |
| Secret leakage or unsafe C crypto bindings | `#![forbid(unsafe_code)]`, `zeroize` for offline keys, zero C/OpenSSL/`aws-lc-rs` deps |

## Decision

Seven rules.

1. **Standard in-toto Statement v1 + DSSE envelope (`predicateType = "https://cutver.dev/attestations/gate/v1"`).**
   Bind both `gitCommit` and `artifacts` SHA-256 digests in `subject` alongside `predicate` fields
   `gate`, `commit`, `conclusion`, `timestamp` (RFC 3339 UTC), `run`, and `package`. Existing v1
   fields (`timestamp`, `artifacts`, `signature { scheme, value }`) in `store.rs` stay intact and
   unsigned records remain readable when no `[gates.trust]` policy is configured.

2. **Hexagonal ports inside `cutver-core` (`AttestationVerifier`, `AttestationSigner`, `TrustRootProvider`).**
   Mirroring `GitPort` ([ADR-0022](0022-hybrid-gix-git-adapter.md)), define three traits inside
   `cutver-core` so both `guard::verify_gates` and downstream library embedders receive native
   verification and signing:
   - `AttestationVerifier`: verifies DSSE envelopes, signatures, certificates, and policy offline.
   - `AttestationSigner`: signs payloads via built-in offline `ed25519`, keyless OIDC, or pluggable
     external signers (AWS/GCP KMS, Vault Transit, HSM/YubiKey) without modifying `cutver-core`.
   - `TrustRootProvider`: supplies a compiled-in Sigstore snapshot by default, optional cached/TUF
     refresh under `attest-sigstore`, and explicit overrides for private Fulcio/Rekor instances.

3. **Two composable pure-Rust Cargo features (`attest-verify` and `attest-sigstore`).**
   Gate all attestation dependencies behind explicit Cargo features in `crates/cutver-core/Cargo.toml`
   forwarded to `cutver` CLI, keeping `default = []` lean and zero-crypto (`CONTRACT.md` Pillar VI.4):
   - **`attest-verify`** (100% offline, zero HTTP/TLS): `sigstore-verify 0.18.0`
     (`default-features = false`), `ed25519-dalek`, `p256`, `p384`, and `sha2`. Covers Integrity,
     Compliance, and offline `ed25519` signing and verification.
   - **`attest-sigstore`** (enables `attest-verify`): adds pure-Rust HTTP/`rustls` transport for
     OIDC token exchange, Fulcio, Rekor, RFC 3161 TSA, online Freshness, and TUF root refresh.

4. **Memory-safety and pure-Rust supply-chain enforcement (`CONTRACT.md` Pillar I.4).**
   Enforce `#![forbid(unsafe_code)]` on the attestation crypto/adapter modules, zeroize offline
   `ed25519` private key material in memory (`zeroize`), and extend dependency-shape tests (sibling
   of `tests/lean_dependency_graph.rs`) so neither `attest-verify` nor `attest-sigstore` may pull in
   `aws-lc-rs`, `openssl-sys`, or `curl-sys`.

5. **Primary CI scheme (keyless Sigstore) and offline fallback (`ed25519` / KMS).**
   In CI (`attest-sigstore`), `cutver gate attest` uses OIDC + Fulcio + Rekor (with RFC 3161 TSA)
   to emit a Sigstore Bundle v0.3. Sensitive gates run in a dedicated reusable workflow so Fulcio
   stamps a distinct `job_workflow_ref` that `publish` cannot forge. Offline/air-gapped environments
   (`attest-verify`) sign the exact same DSSE/in-toto payload via `ed25519` or a custom
   `AttestationSigner` kept strictly off the publishing runner.

6. **Declarative `[gates.trust]`, `cutver gate verify`, and fail-closed feature refusal.**
   Per-gate trust policies live under `[gates.trust]` (`issuer`, `workflow_ref`, `public_keys`,
   `max_age`, and optional private trust-root override). Verification lives under `cutver gate verify`
   (slot reserved by [ADR-0008](0008-group-the-command-surface-by-noun.md)). If `cutver.toml`
   declares `[gates.trust]` on a binary compiled without `attest-verify` (or keyless `gate attest`
   runs without `attest-sigstore`), the engine **fails closed** naming the exact required Cargo
   feature (matching `cutver plugin schema` requiring `--features plugins`), never degrading to an
   unsigned pass.

7. **Three separate fail-closed verdicts.**
   Both `cutver gate verify` and `guard::verify_gates` report three unmerged verdicts:
   - **Integrity** (offline): valid DSSE/PAE signature, Fulcio chain or trusted key, Rekor/TSA proof.
   - **Compliance** (offline): `commit` matches target/HEAD, `conclusion == success`, `package`
     matches, `timestamp` within `max_age`, `artifacts` SHA-256 digests match disk, signer matches
     `[gates.trust]`.
   - **Freshness** (opt-in online via `attest-sigstore`): live Rekor inclusion and TUF root refresh.

   Unknown `scheme`, unknown `predicateType`, untrusted signer, digest mismatch, or missing
   signature under `[gates.trust]` are hard refusals.

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| Keep ADR-0009 custom JCS projection + `ed25519` only | Smaller code surface | **rejected**: static secret risk, non-standard format |
| Place verifier outside `cutver-core` (CLI-only) | Keeps engine untouched | **rejected**: obsolete under new Pillar VII.1; leaves library embedders without verification |
| Single monolithic `attest` feature with network | Fewer Cargo flags | **rejected**: forces HTTP/TLS on offline air-gapped verifiers |
| Monolithic `sigstore` 0.16.0 with `aws-lc-rs` | Single crate dependency | **rejected**: pulls C/cmake/NASM toolchains violating Pillar I.4 |
| Shell out to `gh attestation verify` or `cosign` | No Rust crypto crates | **rejected**: external runtime dependency; cannot enforce `[gates.trust]` offline |
| **This record**: core ports + `attest-verify` + `attest-sigstore` | Pure-Rust adapter + two Cargo features | **accepted** |

## Consequences

- **Easier**: gate verdicts share in-toto/DSSE/Sigstore v0.3 with SLSA Build Provenance, verifiable
  with `gh attestation verify` or `cosign`.
- **Easier**: library embedders of `cutver-core` get native verification, signing, and custom
  KMS/private-root injection through stable traits.
- **Easier**: `default = []` stays zero-crypto; `attest-verify` stays offline and zero-TLS; all
  eight targets stay free of C toolchains (`aws-lc-rs`, `openssl-sys`, `curl-sys`).
- **Harder**: requires implementing and testing the pure-Rust `CryptoProvider`, `zeroize` handling,
  and dependency-shape guards for both features.
- **Harder**: CI keyless enforcement requires isolating sensitive gates in a reusable workflow so
  `job_workflow_ref` differs from the publishing workflow.

## Traceability

- Implementation issue: #561 (slices S1-S5).
- Supersedes: [ADR-0009](0009-sign-an-attestation-over-a-frozen-projection.md).
- Related records: [ADR-0008](0008-group-the-command-surface-by-noun.md) (`gate verify` slot),
  [ADR-0022](0022-hybrid-gix-git-adapter.md) (sibling `GitPort` hexagonal pattern).
- Boundary: [`CONTRACT.md`](../../CONTRACT.md) Pillars I.1, I.4, VI.4, and VII.1.
- Evidence: `crates/cutver-core/src/config/gates.rs`, `store.rs`, `table.rs`,
  `crates/cutver-core/src/bump/exec/guard.rs`, `tests/lean_dependency_graph.rs`.
- Standards: in-toto Statement v1, DSSE v1.0.2, Sigstore Bundle v0.3, RFC 3161.
