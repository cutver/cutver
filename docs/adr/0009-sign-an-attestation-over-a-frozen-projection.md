# ADR-0009: Sign an attestation over a frozen projection, with two trust roots

**Status**: superseded by [ADR-0021](0021-tamper-resistant-gate-attestations-with-sigstore-and-dsse.md)
**Date**: 2026-12-08
**Owner**: repository maintainer
**Review date**: 2027-12-08

> **Status note, 2026-12-09**: rule 4 as written cannot be implemented. A spike against `sigstore` 0.15.1
> found no plain-key signing path, and a verification policy that requires a certificate (the evidence is
> under rule 4). The record is deferred, not withdrawn: the projection and the reason not to sign the file
> survive, and both are decided with the verifier present. It did not ship in `2.0.0`, which went out with
> the taxonomy alone; what reopens it is a consumer outside the machine that writes the record, or a
> decision that `[gates] require` must stop being self-attestation.

**Superseded by**: [ADR-0021](0021-tamper-resistant-gate-attestations-with-sigstore-and-dsse.md) (tracked in #561).

## Context

**The shape is already reserved and already inert.** `Attestation`
(`crates/cutver-core/src/config/gates/store.rs`) carries `gate`, `commit`, `conclusion`, `verified_at`
and three fields reserved ahead of the v1.0.0 freeze (#449 S2): `timestamp`, `artifacts` and
`signature { scheme, value }`. Nothing writes them. `tests/attestation_reserved_fields.rs` proves it
from stored bytes rather than from intent: the fixtures under `tests/fixtures/attestations/` were
written by a released binary, they parse, they re-serialize byte-identically, and every reserved field
reads as `None`. It also states the boundary this record crosses: *"no scheme, no key, no
verification, and no new line in `tests/lean_dependency_graph.rs`"*.

**v1.0.0 is released, so the shape is a contract.** `CONTRACT.md` allows a surface to grow and forbids
an existing key from being renamed or re-typed; `tests/schema_compat.rs` enforces the half a machine
can read (`emitted ⊇ pinned`). `signature` is singular and stays singular.

**What must be signed is not the file.** Signing the document as written means the next optional key
invalidates every historical signature, and key order, whitespace and Unicode escaping become part of
what was signed without anyone deciding it. It also makes "the file minus its signature" a rule instead
of a format.

**The binding that matters is `commit` + `gate` + `conclusion`, and the file's position cannot carry
it.** The attestation directory is exempt from the clean-tree check so that a record can be written
after the commit it covers. That is the point of it, and it also means a record can be rewritten
afterwards. Only a signature over those three values makes the record answer for the commit instead of
sitting next to it.

**The heavy scheme cannot live in the engine.** `sigstore` (Rust) is 0.15.1 and its README says it
*"will not be considered stable until the 1.0 release"*. It has **no pure-Rust crypto backend**:
`src/crypto/backend/mod.rs` raises a `compile_error!` unless `native-tls` (**OpenSSL**) or
`rustls-tls` (**aws-lc-rs**, which needs cmake, NASM and a C compiler) is selected. It does carry the
shape wanted here — bundle media types v0.1/v0.2/v0.3, `src/bundle/intoto.rs` parses DSSE envelopes
carrying in-toto Statement v1, `bundle::verify::VerificationPolicy` constrains the OIDC issuer and the
SAN identity, and its own tests verify a pinned `trusted_root.json` with no network.

`ed25519-dalek` is 3.0.0 (2026-07-06), edition 2024, MSRV 1.85, and deterministic per RFC 8032: the
same key over the same bytes yields the same signature, which is what makes a golden test possible.

**Two standards already agree with the choice, which is why it is not invented here.** JCS is RFC 8785,
and `sigstore` itself depends on `serde_json_canonicalizer`. DSSE v1.0.2 defines
`SIGNATURE = Sign(PAE(UTF8(PAYLOAD_TYPE), SERIALIZED_BODY))` and requires the payload type to be
authenticated, so a verifier can never be handed a payload under a type it did not sign.

`CONTRACT.md` requires an architectural justification for any new external crate. This record is that
justification.

## Decision

Five rules.

1. **The signed bytes are a frozen projection, canonicalized and identified by a version.**

   ```
   covers  = application/vnd.cutver.attestation.v1+json
   payload = JCS({ schemaVersion, gate, commit, conclusion,
                   verified_at, timestamp, run, artifacts })
   bytes   = PAE(covers, payload)
   ```

   `covers` versions the **meaning**, not the file. Only the enumerated set is signed, so a key added
   later is outside every existing signature instead of breaking it. The projection is frozen field by
   field — name, type, and the rule that `artifacts` sorts by `path`. No float appears in it, so JCS is
   arithmetic over strings and integers rather than a float-formatting argument.

2. **The record stores the digest of those bytes, and verification compares it before the
   cryptography.** A serialization drift then fails with its own name
   (`attestation-no-longer-canonicalizes`) instead of arriving as an opaque "invalid signature". Storing
   the digest rather than the payload keeps the file from holding two copies of itself.

3. **`signature` is not re-typed, and two signatures are not assumed to be a case.** A second scheme
   joins through `scheme`, which is already the discriminator: `ed25519` and `sigstore-bundle-v0.3` are
   values of one string field. If a record ever needs two signatures, they arrive as a new optional key
   that v1 readers ignore — `crate::config::gates::store` reads totally on purpose, so an unknown key is
   already harmless. A gate has one verdict, so the default assumption is two identities produce two
   records, not two signatures on one.

4. **One scheme signs; a second may only verify. A trust root decides who you accept, never whether the
   payload is valid — and that is the line `sigstore` cannot walk, because its policy reads the signer out
   of the certificate.** `sigstore` 0.15.1 cannot sign arbitrary bytes with a plain
   key: a `SigningContext` holds Fulcio, Rekor and a CTFE keyring, `signer` takes an OIDC identity token,
   and the artifact carries the issued certificate, so offline signing has no path. Its shipped policy is
   `Identity { issuer, subject }` read from that certificate, so a key-signed bundle does not verify with
   it either.
   - `ed25519` — the only scheme that signs: `ed25519-dalek`, offline, deterministic. `keyid` is the
     SHA-256 fingerprint of the public key. The private key never enters the repository or the attestation
     directory, and that is the whole gain: it moves the key off the machine that writes the record.
   - `sigstore-bundle-v0.3` — **verification only**, over a bundle something else produced, which here
     means `cosign sign-blob` over `SHA256SUMS` in `.github/workflows/release.yml`. Identity is the OIDC
     `issuer` plus the SAN `subject`, and that policy is the validity decision, not a root swapped under
     one payload.
   - Placement: the signing scheme stays out of `cutver-core`, whose job is the projection, and is one
     scheme, so it needs no new crate yet. Anything linking `sigstore` requires OpenSSL or aws-lc-rs
     (`src/crypto/backend/mod.rs:31-33`), so it cannot enter the default build of a binary shipped for
     eight targets; if it ever enters, it is a non-default feature of a separate crate.
   - Verification must build and run **without a network stack**: the signing scheme verifies offline, and
     a `sigstore` verifier pins its own `trusted_root.json`, with the expiry that carries.

5. **Verification is fail-closed and reports three verdicts that never merge.** Integrity (known
   `covers`, digest matches, signature valid against a configured root) runs always and offline.
   Compliance (the commit is the release, `conclusion` is `success`, the signer is trusted, the record is
   inside `max-age`) needs `timestamp`, because `verified_at` is a day and a policy cannot be built on a
   day. Freshness (certificate validity at signing time, Rekor inclusion) is opt-in behind an explicit
   flag: it needs the network and is not deterministic. Unknown `scheme`, unknown `covers`, mismatched
   digest and untrusted signer are refusals, never best effort.

## Open decisions

Two, and they are why this record is deferred rather than implemented. Neither is an implementation
detail.

1. **Who verifies.** Today writer and reader are one principal: `.cutver/` is gitignored as
   "machine-written verdicts, never sources" (`.gitignore:9-11`), and `cutver.toml:52-57` has the release
   workflow write the verdicts that `cutver publish` reads in the same run, on the same ephemeral runner.
   A signature there authenticates nobody. The narrower question is real: `publish` reads a file it cannot
   vouch for, so an attestation can be written by hand and the smoke matrix skipped. If that must stop,
   `ed25519` with the private key in the release workflow's secret and the public key committed is the
   whole feature.
2. **Where the trust root lives.** Rule 5 says "against a configured root" and no surface configures one:
   no `[gates]` key, no flag, no canonical directory. That is a contract decision, and the verifier's verb
   belongs to ADR-0008 — `gate verify` is a reserved, unimplemented slot.

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| **Null case** — an attestation is only as trustworthy as the machine that wrote it | No crypto, no dependency | **rejected** — already true today, and it is the reason a rewritten record is indistinguishable from an original |
| Sign the file as written, minus `signature` | Simplest to implement | **rejected** — the next optional key invalidates every historical signature, and key order becomes a contract nobody wrote |
| Nest the record under a `statement` object, DSSE-shaped, in the file itself | One envelope, familiar | **rejected** — re-structures a released document; the projection isolates the same surface without moving a key |
| Make the whole file a DSSE envelope | Standards-complete on day one | **rejected for now** — same restructuring cost. Rules 1 and 4 keep the DSSE half that matters (`covers` + PAE), so wrapping in a real DSSE envelope later is additive: the signed bytes do not change |
| `sigstore` for both schemes, using its key interface | One crate, one bundle format | **rejected** — drags OpenSSL or aws-lc-rs into a local signature that needs neither, and makes the local path unbuildable without a C toolchain |
| `ed25519` only | No supply risk at all | **rejected** — makes the CI identity whoever holds a static key, which is the compromise sigstore exists to remove |
| **This record**: projection + JCS + PAE, one signing scheme, a verifier that may join later | One golden-vector set now, and a second the day a verifier appears | **accepted, deferred** |

## Consequences

- **Easier**: a new scheme is a new `scheme` value, a new trust root and a new implementation of one
  trait. No existing record is touched, re-signed or migrated.
- **Easier**: a semantic change is a new `covers`. Old records keep verifying under the code that read
  them, with no compatibility branch.
- **Harder**: one golden-vector set, for `ed25519`, and it must hold forever. It is the only thing
  standing between a serialization refactor and silently invalidating history.
- **Harder**: a pinned `trusted_root.json` is a datum with an expiry all its own, and a stale pin makes
  verification fail closed on a valid bundle.
- **Downside**: `sha2` becomes a non-optional dependency of the engine, and a `sigstore` build carries
  two `sha2` majors (0.10 in core, 0.11 through `sigstore`). Audible in `cargo tree`, harmless at runtime.
- **Kept honestly**: a sigstore signature is not reproducible — the certificate is short-lived and the
  nonce is random. The record promises **validity**, never byte equality, and no test may assert the
  latter.

## Residual

- **Answered, 2026-12-09**: `sigstore` 0.15.1 offers no plain-key bundle. `src/bundle/sign.rs:267-348`
  requires Fulcio, Rekor and an OIDC identity token, and `src/bundle/verify/policy.rs:249-276` reads the
  signer identity out of the certificate, so a key-signed bundle neither exists nor verifies. If sigstore
  enters at all, it is as a verifier of what `cosign` emitted — see rule 4.
- Not verified: which `trusted_root.json` a `cutver` record should pin, and how the pin is refreshed.
- Not decided here: the verbs that sign and verify. ADR-0008 owns the command surface.
- Not measured: the build-time and artifact-size cost of the `sigstore` feature.

## Reopen condition

Reopens when a consumer verifies an attestation outside the machine that wrote it, or when the maintainer
rules that `[gates] require` must stop being self-attestation; then the open decisions above are answered
first and one scheme is implemented, not two. It also reopens when `sigstore` reaches 1.0 with a
pure-Rust backend, which would make a verifier buildable without a C toolchain. It does not reopen on the
observation that two schemes are more work than one — that is recorded above as measured, not as taste.

## Traceability

- Reservation: #449 S2 — `timestamp`, `artifacts` and `signature` reserved inert ahead of the freeze.
- Boundary: [`CONTRACT.md`](../../CONTRACT.md) — additive growth and the architectural justification for
  external crates.
- Evidence: `crates/cutver-core/src/config/gates/store.rs`, `tests/attestation_reserved_fields.rs`,
  `tests/lean_dependency_graph.rs`, `tests/schema_compat.rs`.
- Standards: RFC 8785 (JCS), DSSE v1.0.2 (PAE), sigstore bundle v0.3.
- Related: ADR-0007 (the engine published separately), ADR-0008 (where the verbs live).
