# ADR-0017: Reopen ADR-0002 — workspace dependency graph, cascade, and independent per-package releases

**Status**: proposed
**Date**: 2026-12-24
**Owner**: repository maintainer
**Reopens**: [ADR-0002](0002-shared-version-with-path-filtered-changelogs.md) (option (a), independent per-package releases)
**Depends on**: ADR-0013 (`[workspace]` versioning, manifest globs, and Cargo workspace inheritance, pending PR #522)

## Context

[ADR-0002](0002-shared-version-with-path-filtered-changelogs.md) kept one shared version per
repository and deferred independent per-package releases under an explicit reopen condition:

> The rejection of (a) is revisited **only** if a real user with a real dependency graph asks to
> release one package without the others. If that happens, the work **starts from the dependency
> cascade, never from the tags**.

That condition is now met by this repository itself. `cutver` ships a multi-crate Cargo workspace
(`cutver` -> `cutver-core` -> `cutver-pdk` in `Cargo.toml:19-21`) where `cutver-core`
(`0.7.0` -> `0.8.0`) and `cutver` (`2.2.0`) evolve on separate version cadences, and ADR-0013
(pending PR #522) introduces `[workspace]` versioning modes (`lockstep` vs `independent`) so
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

### Phase 1 — Workspace Dependency Graph & Deterministic Guards (read-only)

- Add a pure workspace model (starting with Cargo under `crates/cutver-core/src/workspace/`) that
  expands `[workspace].members`, reads `[workspace.package].version` and `[workspace.dependencies]`,
  and honors ADR-0013's `Lockstep` / `Independent` member modes.
- Check internal `path` + `version` dependency consistency (publishable `normal`, `build`, and
  `optional` deps must declare a matching `version` requirement against the target crate's own
  resolved version; `dev-dependencies` may omit `version`).
- Validate the internal dependency graph as a DAG: cycles across `Normal ∪ Build` edges fail as
  drift (exit code `2`), while cycles involving `Dev` edges surface as non-blocking diagnostics
  because Cargo permits them.
- Verify `Cargo.lock` agreement in pure Rust (source-less `[[package]]` entries matching declared
  member versions, supporting globs and `Independent` members), followed by `package-lock.json`
  v2/v3. Keep `scripts/lock-agreement.sh` as the pre-cargo CI bootstrap gate for this repository.
- Optionally extend `manifest.v1` in a later ADR/revision so non-Cargo plugins can contribute
  declared internal dependency edges to the same graph.

### Phase 2 — Atomic Internal Dependency Cascade

- Given a target package version bump, traverse reverse dependents in the validated Phase 1 DAG and
  compute surgical internal version-requirement updates in memory (preserving formatting, comments,
  and line endings per Pillar II.1).
- Apply all member and dependent edits inside one RAII `MutationTransaction` (Pillar I.2) so any
  write, preflight, or hook failure rolls every touched file back byte-for-byte.
- Do not introduce namespaced tags or `--package` releases until Phase 2 passes full end-to-end
  tests across Cargo workspaces including `Independent` members and `dev-dependency` cycles.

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
- Related pending decision: ADR-0013 (PR #522, `[workspace]` versioning, globs, and Cargo inheritance)
- Related remediation proposal: [ADR-0018](0018-transactional-doctor-fix-remediation.md)
- Guide: [Monorepo Release Strategies Guide](../guides/monorepos.md)
