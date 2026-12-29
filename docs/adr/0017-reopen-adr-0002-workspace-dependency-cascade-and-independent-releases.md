# ADR-0017: Reopen ADR-0002 — workspace dependency graph, cascade, and independent per-package releases

**Status**: accepted
**Date**: 2026-12-24
**Owner**: repository maintainer
**Reopens**: [ADR-0002](0002-shared-version-with-path-filtered-changelogs.md) (option (a), independent per-package releases)
**Depends on**: ADR-0013 (`[workspace]` versioning, manifest globs, and Cargo workspace inheritance, shipped in `v2.3.0`)

## Context

[ADR-0002](0002-shared-version-with-path-filtered-changelogs.md) kept one shared version per
repository and deferred independent per-package releases under an explicit reopen condition:

> The rejection of (a) is revisited **only** if a real user with a real dependency graph asks to
> release one package without the others. If that happens, the work **starts from the dependency
> cascade, never from the tags**.

That condition is now met by this repository itself. `cutver` ships a multi-crate Cargo workspace
(`cutver` -> `cutver-core` -> `cutver-pdk` in `Cargo.toml:19-21`) where `cutver-core`
(`0.7.0` -> `0.8.0` -> `0.9.0`) and `cutver` (`2.2.0` -> `2.3.0`) evolve on separate version cadences, and ADR-0013
(shipped in `v2.3.0`) introduces `[workspace]` versioning modes (`lockstep` vs `independent`) so
independent sibling versions stop triggering false drift in `doctor`.

Five load-bearing release-unit assumptions recorded in ADR-0002 still govern `cutver-core`:

1. One global tag stream and prefix (`crates/cutver-core/src/git/tags.rs:56,77-125`).
2. One staging and commit step per release (`crates/cutver-core/src/bump/exec/pipeline.rs:88,92`).
3. Rollback scoped to file backups in `MutationTransaction` (`crates/cutver-core/src/bump/exec/transaction.rs:5-10`).
4. One changelog path and non-pathspec `{tag}..HEAD` range (`crates/cutver-core/src/git/log.rs:11-20`).
5. One publish and lifecycle dispatch per tag (`crates/cutver-core/src/bump/exec/pipeline.rs:103-104`).

## Decision

Reopen option (a) of [ADR-0002](0002-shared-version-with-path-filtered-changelogs.md) as a
three-phase core roadmap in `cutver-core`, strictly ordered **graph and cascade before tags**.
Single-unit lockstep remains the default behavior so existing configurations stay byte-compatible.

### Phase 1 — Ecosystem-Agnostic Workspace Graph & Deterministic Guards (read-only)

- Define pure, ecosystem-agnostic domain models in `crates/cutver-core/src/workspace/`:
  - `WorkspacePackage { id, manifest_path, version, versioning }`
  - `InternalDependency { from, to, requirement, kind: Normal | Build | Dev, optional }`
  - `LockfileEntry { package, version, local }`
  The graph engine, DAG validator, consistency checker, and lockfile checker contain zero Cargo,
  npm, Python, Go, or other language-specific logic.
- Define one uniform adapter/plugin port from Phase 1 shared by both built-in `ManifestEditor`
  adapters and `manifest.v1` plugins (`read_dependencies`, `write_dependency_requirement`,
  `read_lockfile` as opt-in capabilities). Every ecosystem — Cargo, npm/pnpm/yarn, Python, Go,
  Maven, Gradle, Helm, or a custom WASM/process plugin — feeds the exact same typed projection into
  `cutver-core`.
- Evaluate generic invariants strictly over that projection:
  - Internal dependency version consistency (honoring `Lockstep` vs `Independent` member versions
    from ADR-0013 and ecosystem-declared `Dev` optionality).
  - DAG cycle validation: cycles across `Normal ∪ Build` edges fail as drift (exit code `2`), while
    cycles involving `Dev` edges surface as non-blocking diagnostics.
  - Deterministic lockfile agreement: local `LockfileEntry` values must match their declared
    `WorkspacePackage` versions. Keep `scripts/lock-agreement.sh` strictly as this repository's
    pre-cargo CI bootstrap gate.

### Phase 2 — Ecosystem-Agnostic Atomic Dependency Cascade

- Given a target package version bump, `cutver-core` traverses reverse dependents on the validated
  Phase 1 DAG, computes the required constraint updates purely in memory, and delegates surgical
  file rewrites back through the same `ManifestEditor` / `manifest.v1` port (preserving formatting,
  comments, and line endings per Pillar II.1).
- Apply all member and dependent edits inside one RAII `MutationTransaction` (Pillar I.2) so any
  write, preflight, or hook failure rolls every touched file back byte-for-byte.
- Do not introduce namespaced tags or `--package` releases until Phase 2 passes end-to-end tests
  across heterogeneous workspaces including `Independent` members and `Dev`-only cycles.

### Phase 3 — Independent Per-Package Release Units (`--package`)

- Add opt-in `[workspace] release_units = "independent"` (leaving single-unit lockstep as default)
  and `--package <NAME>` on planning, bump, and publish commands.
- Scope tag lookup and creation to per-package tag baselines (`<package>-v<version>` or a configured
  template), commit ranges to `<package-tag>..HEAD` with pathspecs, changelog routing to each
  package's section or file, and closing-phase publish/attestation records to `(package, commit)`.
- Keep rollback boundaries explicit (Pillar II.2): tags are created only after all file mutations
  and hooks succeed, never rewritten or force-pushed.

## Consequences

- `cutver` can safely graduate from lockstep-only workspaces to real monorepo dependency cascades
  and independent package releases without abandoning atomic rollback or offline determinism.
- Each phase ships as a standalone, reviewable slice (Pillar IV.4) that delivers value even before
  Phase 3 begins — Phase 1 catches broken `path` + `version` deps and lockfile drift immediately.
- Complexity moves explicitly into `cutver-core`; workspace graph, cascade, and release-unit
  invariants stay outside plugins under [Pillar VII.1](../../CONTRACT.md).
- Independent per-package releases remain a later milestone: no `--package` flag or namespaced tag
  syntax is promised until Phases 1 and 2 are complete.

## Alternatives rejected

- **Hardcoding a Cargo-only workspace graph in `cutver-core` and deferring other ecosystems** —
  violates the engine's ecosystem-agnostic microkernel boundary (Pillar VII.1) and forces a rewrite
  when npm, Python, Go, or custom `manifest.v1` workspaces adopt the same graph.
- **Implementing `--package` and namespaced tags before the dependency graph and cascade** —
  explicitly violates ADR-0002's reopen condition and ships releases that leave internal dependents
  pointing at incompatible version constraints.
- **Delegating dependency graphs or cascades to a plugin** — breaks the atomic transaction boundary
  and forces every ecosystem plugin to re-implement DAG cycle detection and rollback.
- **Treating separate repositories as the permanent answer** — fails to serve polyglot monorepos
  and this repository's own `cutver` / `cutver-core` / `cutver-pdk` workspace.

## Traceability

- Reopens: [ADR-0002](0002-shared-version-with-path-filtered-changelogs.md)
- Framework: [Pillar VII.1](../../CONTRACT.md)
- Related decision: ADR-0013 (`[workspace]` versioning, globs, and Cargo inheritance, shipped in `v2.3.0`)
- Related remediation proposal: [ADR-0018](0018-transactional-doctor-fix-remediation.md)
- Guide: [Monorepo Release Strategies Guide](../guides/monorepos.md)
