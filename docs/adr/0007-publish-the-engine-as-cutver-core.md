# ADR-0007: Publish the engine as `cutver-core`, with its own version and schedule

**Status**: accepted
**Date**: 2026-12-03
**Owner**: repository maintainer
**Review date**: 2027-06-03
**Decided in**: issue [#438](https://github.com/cutver/cutver/issues/438), from the architecture audit of
v0.22.1 that proposed extracting a `clap`-free engine crate.

## Context

`cutver` is already lib+bin: `src/lib.rs` exports fourteen modules next to `cli`. What blocks a sibling
binary from reusing it is not a missing crate boundary but three concrete things, all verified on
`39d6428`:

- `src/cli/json.rs` owned the machine contract (`SCHEMA_VERSION`, `Versioned`) from *inside* the CLI
  layer, and three domain files imported it from there. Moved by #438 to `crates/cutver-core/src/contract.rs`.
- `bump::plan`'s surface was `pub(crate)` (`crates/cutver-core/src/bump.rs:2`, `:10`), so an out-of-tree consumer could
  read a release plan only by parsing stdout.
- `warnings.rs` writes through `crate::cli::{ci, style}` and keeps a process-global `EMITTED` dedupe,
  which a long-lived server (an MCP process serving several repositories) cannot have.

None of those needs a second Cargo package. The packaging question is separate, and publication
decides it, because **a package that the published binary depends on must exist in the registry**:
`cargo publish` strips the `path` and resolves the declared version from crates.io. `cutver.toml`
declares exactly one `[[manifest]]` — the root — and `[publish].commands` is a single `cargo publish`.
A second lockstep-bumped package is rejected outright: `deduce_current_source` refuses a second
`primary` (`crates/cutver-core/src/config/validation.rs:17-19`, `ConfigError::MultiplePrimaryManifests`,
`crates/cutver-core/src/config/types.rs:55`).

The precedent is in the same workspace: `crates/cutver-pdk` carries its own version (0.2.0) and its
own publication schedule, and `cutver.toml`'s `[publish]` comment says why — "the root package only:
`cutver-pdk` carries its own version, and bumping the CLI is not evidence that its API changed".

## Decision

Extract `crates/cutver-core` and publish it **like `cutver-pdk`**: its own version, its own publication
schedule, outside this repository's lockstep bump. The binary keeps one version and one
`[[manifest]]`; the engine's version moves by hand, when its API changes.

The alternative shapes were considered and rejected for now:

- **One package, engine exposed as the existing lib target** — zero delivery risk, but every consumer
  (a `cutver-mcp` binary, a distribution-sink host) would compile `clap` and the whole CLI, which is
  exactly the coupling the extraction exists to remove.
- **Split the binary into `crates/cutver-cli`** — the mature shape, and the honest end state. It moves
  the binary, `include_str!` template paths, `Containerfile`, the installers and every CI leg, and it
  needs multi-manifest bump support the configuration rejects today. Revisit after the v1.x line, with
  ADR-0002's independent workspace mode as its prerequisite.

## Consequences

1. **`cutver-core` must be on crates.io before the first `cutver` release that depends on it.** The
   release order is: bump the engine's version, `cargo publish -p cutver-core`, then run the normal
   release. This is a manual step, like `cutver-pdk`'s, and is recorded as such rather than enforced.
2. **The dependency must declare both `path` and `version`.** A `path`-only declaration compiles
   locally and fails `cargo publish` at release time, after the tag and the branch push have already
   landed. Pinned by a test on the root manifest, not by prose.
3. **`cargo publish` failure lands late.** `[publish].commands` runs after the tag and push
   (`crates/cutver-core/src/bump/exec/publish.rs`), so a `cutver-core` missing from the registry fails after the tag
   exists. The recovery is the same one the release guards already document for a failed publish
   step: fix the registry state and resume, never re-tag.
4. **The engine may not grow the lean graph.** `cutver-core` stays reachable from the default build
   with no WebAssembly runtime, no network client and no crypto: `tests/lean_dependency_graph.rs` and
   the `cargo tree` step in `scripts/check.sh` keep governing the root build, and the new member is
   added to `[hooks] post_bump`'s `--workspace` check by construction.
5. **The `clap` ban becomes structural.** `tests/engine_surface.rs` refuses a `clap` import anywhere
   outside `src/cli/` and `src/main.rs`; once the crate boundary exists, that test proves what the
   packaging promises instead of only what convention held.
6. **A second published crate is a second support surface.** Its public API is a contract from its
   first release, so `bump::plan`'s types are promoted to `pub` deliberately and documented as stable
   only where the JSON schema already is.

## Implementation

Landed as slices of [#438](https://github.com/cutver/cutver/issues/438): T7a made the 400-line ratchet
measure every crate before anything moved (`tests/source_line_budget.rs`, S14), and the move itself
created `crates/cutver-core` with the engine's fourteen modules, `cutver` keeping one `pub use` per
module at its root so no published path disappeared.

What the four consequences cost, measured:

1. **Publication order.** `cargo publish -p cutver` stopped resolving the moment the path dependency
   had a `version` key, with `no matching package named 'cutver-core' found`. The engine is published
   before the first binary release that depends on it, and the CI `Publish dry-run` job is what says
   so out loud.
2. **`path` + `version`.** Declared together from the first commit that introduced the dependency,
   rather than as a follow-up fix after a failed release.
3. **The late failure is now early.** The dry run in CI turns "the registry does not have it yet" from
   a release-time surprise into a pull-request failure.
4. **The lean graph follows the code.** `scripts/check.sh`'s `cargo tree` step gained `--workspace`,
   because a tree of the root alone would have measured the CLI and never looked at the crate that
   owns the optional runtime, and `tests/lean_dependency_graph.rs` now reads the engine's manifest for
   the `optional = true` declaration while asserting the root still forwards the single `plugins`
   switch instead of growing a second one.
5. **The `clap` ban is structural.** `tests/engine_surface.rs` walks `src/**` and `crates/*/src/**`,
   so the engine importing the argument parser fails by name.
6. **One in-repo consequence the record did not anticipate.** `src/init/scaffold/templates.rs`
   embedded `.github/templates/cutver/RELEASE.md` through `include_str!("../../../…")`, and
   `cargo package` only ships what is under the package directory: a template reached from outside
   compiles here and publishes as a crate that cannot build. The template moved to
   `crates/cutver-core/templates/RELEASE.md`, and this repository's own copy — which `cutver.toml`
   and the release workflow render — is pinned byte for byte against the embedded one, so the two
   cannot drift.

## Not decided here

The engine's *contents* are not settled by this record: what becomes `pub`, which modules move, and in
what order is [#438](https://github.com/cutver/cutver/issues/438)'s task list. This record settles one
thing — that the crate, once extracted, is published on its own schedule rather than bumped in
lockstep with the binary.
