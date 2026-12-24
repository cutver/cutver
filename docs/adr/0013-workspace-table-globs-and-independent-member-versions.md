# ADR-0013: Add `[workspace]` versioning mode, `[[manifest]] glob`, and Cargo workspace inheritance

**Status**: accepted
**Date**: 2026-12-23
**Owner**: repository maintainer
**Implementation**: complete
**Supersedes**: none (extends [ADR-0002](0002-shared-version-with-path-filtered-changelogs.md))

## Context

Multi-crate Cargo workspaces and polyglot monorepos hit three friction points under lockstep-only configuration:

1. `CargoEditor` read and wrote only `[package].version`, rejecting virtual workspaces using `[workspace.package].version` and members using `version.workspace = true`.
2. Every `[[manifest]]` entry had to be enumerated by literal `path`, even when dozens of homogeneous members share one layout.
3. Repositories such as `cutver` itself hold sibling workspace members (`cutver`, `cutver-core`, `cutver-pdk`) that move on separate version numbers, yet declaring them under `[[manifest]]` forced `doctor` to flag drift and `bump` to overwrite their versions.

Independent per-package *releases* (`--package`, namespaced tags, per-package rollback and dependency cascade) remain deferred under [ADR-0002](0002-shared-version-with-path-filtered-changelogs.md).

## Decision

Add three focused, additive capabilities in `cutver-core` without changing the single-release-unit transaction boundary or `schemaVersion`:

1. **Cargo workspace version inheritance** (`crates/cutver-core/src/manifest/cargo_toml.rs`):
   - `CargoEditor` reads and surgically writes `[workspace.package].version` for virtual and hybrid workspace roots.
   - Members declaring `version.workspace = true` (including inline table and `[package.version]` forms) resolve their effective version from the nearest enclosing `Cargo.toml` inside `root_dir`, fail closed when none exists, are checked for drift by `doctor`, and are never overwritten during `bump`.
   - `cutver config init` reuses `inspect_cargo_manifest` to discover versioned virtual workspace roots while skipping unversioned roots and inheriting members.
2. **Manifest glob expansion** (`crates/cutver-core/src/config/workspace.rs`):
   - `[[manifest]]` accepts `glob` as an alternative to `path`, reusing `crate::config::glob::expand` with workspace confinement and deterministic sorted ordering.
   - Explicit `path` entries take precedence over matching globs so a member can carry `primary = true`, `package = "..."`, or a `versioning` override.
   - Overlapping globs for unclaimed paths fail with `DuplicateManifestPath`; empty matches, escapes, `primary = true`, `package`, and `kind = "template"` on a glob fail closed.
3. **Member versioning modes** (`[workspace] versioning` and `[[manifest]] versioning`):
   - `VersioningMode::Lockstep` (default) preserves existing behavior identically.
   - `VersioningMode::Independent` lets a member keep its own version inside the workspace: `doctor` and `bump` validate that it parses (and resolves inheritance if applicable), exclude it from drift and mutation, and leave its file untouched byte-for-byte.
   - The primary version source and `kind = "template"` sinks always follow `Lockstep`; setting `versioning = "independent"` explicitly on either is rejected.

## Consequences

- Existing `cutver.toml` files without `[workspace]`, `glob`, or `versioning` behave identically and keep `schemaVersion = 1` with `packages` omitted from `plan --json`.
- Workspaces like `cutver` can track independent members in `cutver.toml` for validation and `package = "..."` changelog grouping without version-drift false positives.
- Independent release cadence (`--package`, `<pkg>-v<version>` tags, and internal dependency cascade) remains outside this ADR and requires reopening ADR-0002.

## Traceability

- Related decision: [ADR-0002](0002-shared-version-with-path-filtered-changelogs.md)
- Roadmap: [Evolution Roadmap](../internals/design.md#evolution-roadmap)
- Configuration tables: [cutver.toml Configuration Tables](../reference/configuration-tables.md)
