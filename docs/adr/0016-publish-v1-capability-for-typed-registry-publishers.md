# ADR-0016: Add `publish.v1` capability for typed, resumable package registry publishers

**Status**: accepted (implemented in `cutver-pdk`, `cutver-core`, and `cutver-cli`)
**Date**: 2026-12-24
**Owner**: repository maintainer
**Depends on**: [Pillar VII.1](../../CONTRACT.md) (ADR-ratified capability contracts)

## Context

`cutver release publish` currently executes arbitrary shell entries listed in `[publish] commands`
(`crates/cutver-core/src/bump/exec/publish.rs:101-180,283`) and tracks progress with sequential
`publish-<n>` attestations so `publish --resume` can skip commands that already succeeded
(`crates/cutver-core/src/bump/exec/publish/resume.rs:34,46-189`).

That model works for single-command repos, yet it creates three operational gaps for multi-package
and polyglot releases:

1. **No structured dry-run or idempotency contract.** Shell commands differ per ecosystem (crates.io,
   npm, PyPI, OCI registries, Homebrew/Scoop). `cutver` cannot tell whether a command failed before
   uploading or after the artifact was already published.
2. **Opaque receipts.** Shell stdout carries no canonical receipt naming the registry, package,
   version, or artifact digest, so CI logs and `publish --json` cannot surface verified outcomes.
3. **Coarse retry granularity.** When one command in a multi-step release fails halfway through,
   `publish --resume` knows only its index `publish-<n>` and relies on the external script handling
   "already published" safely.

Adding registry SDKs or HTTP uploaders directly inside `cutver-core` would violate Pillar VII.1 of
[the engineering contract](../../CONTRACT.md). A typed `publish.v1` plugin slot solves these gaps
while keeping `cutver-core` offline and provider-neutral.

## Decision

Introduce a new versioned capability, `Capability::PublishV1` (`"publish.v1"`), in `cutver-pdk` and
`cutver-core` for typed, resumable package registry publishers running in the closing `publish`
phase.

### Proposed Wire Contract (`publish.v1`)

| Operation | Purpose | Mutates remote registry? |
| :--- | :--- | :--- |
| `verify` | Probe local artifacts, configuration, and required credentials before any upload begins | No |
| `dry_run` | Run registry-specific packaging or manifest validation locally | No |
| `publish` | Upload the artifact for `(package, version)` and return a typed receipt | Yes (idempotent where registry supports it) |

```text
Request  (publish): { root_dir, package, version, tag_name, commit_sha, dry_run, artifact_path? }
Response (publish): { registry, package, version, status, artifact_digest?, url? }
```

Where `status` is one of `"published" | "already_published" | "dry_run_ok"`.

### Lifecycle, Resume & Attestation Integration

- **Closing phase only.** `publish.v1` executes inside `cutver release publish` (never inside
  `bump`'s `MutationTransaction`), after the tag and commit match `HEAD` and required `[gates]`
  have passed (`crates/cutver-core/src/bump/exec/publish.rs:101-180`).
- **Typed resume ledger.** Each `publish.v1` target writes an attestation record in the existing
  store (`crates/cutver-core/src/config/gates/store.rs:27-51`) keyed by commit and publisher target.
  On `publish --resume`, targets already recorded as `published` or `already_published` are skipped
  deterministically; a plugin that encounters the exact `(package, version)` already live may return
  `already_published` instead of failing the resume run.
- **Explicit authority.** Each publisher plugin declares its allowed network hosts, readable
  artifact paths, and credential environment variables under `[plugins.<name>.permissions]`
  (Pillar VI.2). Secret values are never logged or written into attestations.
- **Backward compatibility.** Existing `[publish] commands` continue working unchanged and remain
  supported for repositories that do not install `publish.v1` plugins.

## Consequences

- Multi-registry releases gain deterministic `verify` and `dry_run` checks, structured receipts in
  `publish --json`, and safer `--resume` recovery when a network call fails mid-release.
- `cutver-core` keeps zero HTTP clients and zero registry SDKs (crates.io, npm, PyPI, or OCI).
- Implementing `publish.v1` requires a `cutver-pdk` minor bump, wire-contract fixtures
  (`tests/plugin_wire_contract.rs`), a `cutver-core` API snapshot update, and separate publisher
  plugins per registry.
- Registries that forbid re-uploading or do not expose read-before-write existence checks can only
  report `already_published` when their API returns a deterministic conflict status; that limit
  must be documented per plugin.

## Alternatives rejected

- **Embedding registry clients in `cutver-core`** — violates Pillar VII.1, inflates binary size and
  dependency footprint (Pillar IV.3 and VI.4), and couples core releases to registry API churn.
- **Keeping only untyped `[publish] commands`** — cannot distinguish "already published" from a
  broken release without ad-hoc wrapper scripts in every repository.
- **Overloading `lifecycle.v1` `on_post_release` for registry uploads** — mixes notification hooks
  with irreversible package publication and lacks `verify`, `dry_run`, and receipt semantics.

## Traceability

- Framework: [Pillar VII.1](../../CONTRACT.md)
- Existing publish phase: `crates/cutver-core/src/bump/exec/publish.rs` and
  `crates/cutver-core/src/bump/exec/publish/resume.rs`
- Existing attestation store: `crates/cutver-core/src/config/gates/store.rs`
