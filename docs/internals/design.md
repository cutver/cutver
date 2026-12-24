# cutver — Design Document

> Outcome first: `cutver` is a standalone Rust CLI that replaces per-project
> release scripts with one declarative, cross-language release tool driven by
> `cutver.toml`. This document describes the implemented design and the
> evolution roadmap; task plans live in `odd/tasks/`.
>
> **Status convention.** `[Implemented]` means this tree contains the code and
> the sentence cites its `path:line`; `[Partial]` means some of it ships;
> `[Planned]` means design intent only; `[Deferred]` means decided against for
> now, with a recorded reason and a reopen condition. A `[Planned]` item is never
> written as a key table, a configuration example, or present-tense capability
> language. `[External]` marks a capability delivered outside this repository.
> Unmarked prose describes structure or history, not a capability.

## Decision & Origin

The Angular/Rust academic-management project *Kairos* had a Bun/TypeScript
release script (`scripts/release.ts`) that hardcoded project paths, used
`execSync` with unchecked casts, synced only 3 of 5 version manifests, and
staged with a dangerous `git add .`. Rather than fixing it in place, the
decision was made to extract the concept — multi-manifest version lockstep +
preflight verification + changelog + tag — into a generic, reusable tool. This
section is history, not a capability claim.

**Name**: `cutver` ("cut a release" + "semver"). Verified available on both
crates.io and GitHub on the day of creation.

## Core Principles

1. **Zero project knowledge in the release pipeline.** [Implemented] Manifests
   are adapters and everything the pipeline needs lives in the repository's
   `cutver.toml`. Two deliberate exceptions carry ecosystem knowledge in the
   binary: `init`'s discovery knows the common manifests (`Cargo.toml`,
   `package.json`, `pyproject.toml` in `crates/cutver-core/src/init/discovery.rs:137-161`), and
   staging knows the standard lockfile names (`KNOWN_LOCKFILES` in
   `crates/cutver-core/src/bump/exec/command.rs:18`).
2. **Type-driven, panic-free Rust.** [Implemented] Edition 2024+, `thiserror`
   for the error hierarchy, the `semver` crate for version math. The
   "no `.unwrap()`/`.expect()` in production paths" rule is scoped to
   production paths: `#[cfg(test)]` modules and test-only constructors are
   exempt (for example the test-gated `GradleEditor::new`,
   `crates/cutver-core/src/manifest/gradle.rs:28-31`).
3. **Declarative, deterministic, organic.** [Implemented] *Declarative*:
   configuration lives in `cutver.toml` (`crates/cutver-core/src/config/types.rs`) and the CLI
   stays terse. *Deterministic*: identical Git states yield identical SemVer
   bumps (`crates/cutver-core/src/conventional/deduce.rs`) and manifest diffs
   (`crates/cutver-core/src/manifest.rs`); the changelog entry is stamped with the date it was
   cut, so that part also depends on the day. *Organic*: the tool scales from a
   single-file crate to a polyglot repository through the same manifest
   adapters.
4. **Safe Git by default.** [Implemented] Requires a clean working tree and
   stages selectively the files `cutver` itself modified, plus recognized
   lockfiles the `post_bump` hook regenerated — not `git add .`
   (`crates/cutver-core/src/git/ops.rs:7`, `crates/cutver-core/src/bump/exec/command.rs:33`).
5. **Fail-fast preflight.** [Implemented] Runs the project's declared
   verification commands and aborts before any manifest mutation when a step
   fails (`crates/cutver-core/src/preflight.rs`).
6. **Dry-run first.** [Implemented] `bump` is simulated end to end with
   `--dry-run`; `plugin add --dry-run` prints the plan and returns before
   `apply_add`, so it also skips the install-time digest gate
   (`src/cli/runner/plugin/add.rs:57`). `init` and `plugin remove` have no
   dry-run flag.
7. **Microkernel with a plugin extension surface.** [Implemented] The core
   release pipeline is small and capability-driven; optional integrations —
   manifest formats, changelog rendering, version computation, lifecycle
   events — are extensions behind the plugin engine (`crates/cutver-core/src/lib.rs`).

## Module Layout

[Implemented] The engine is its own package, `crates/cutver-core` (ADR-0007): `cutver` is the CLI that
drives it, and every engine module is re-exported at the binary's root under the path it had before
the move, so `cutver::bump` and `cutver_core::bump` are the same code. Crate responsibilities divide
cleanly across isolated functional domains: `bump` orchestrates the two-phase pipeline, `manifest` houses AST and byte editors, `changelog` handles rendering and extraction, `plugin` encapsulates the WASM microkernel, `git` enforces safety guards, and `config` discovers declarative settings. The full directory layout is specified in [Pipeline Execution & Atomic Guarantees](pipeline.md#source-module-layout).

## Plugin Engine

A design-level summary. The wire contract lives in
[RFC 0001: Cutver Microkernel & Unified Plugin Engine](../rfcs/0001-wasm-plugin-architecture.md)
and the user-facing surface in
[Installing and Managing Plugins](../reference/plugins.md).

- **Capabilities.** [Implemented] Four closed capability domains:
  `manifest.v1`, `lifecycle.v1`, `changelog.v1`, `versioning.v1`
  (`crates/cutver-pdk/src/types.rs:9-15`). Capability and operation are coupled
  at the host in one `PluginCall`, so an impossible pairing cannot be expressed
  (`crates/cutver-core/src/plugin/types.rs:101-109`).
- **Drivers and feature gate.** [Implemented] `PluginDriver` is one trait with
  a WASM driver and a process driver (`crates/cutver-core/src/plugin/driver.rs:1-20`). The process
  driver always compiles; the WASM driver and the `install`/`manage`/`registry`
  modules are gated behind the `plugins` Cargo feature, which is off in the
  default build (`crates/cutver-core/src/plugin.rs:5-13`, `Cargo.toml:40`). The `plugin`
  subcommand is declared in every build but hidden without the feature and
  fails closed with an actionable message (`src/cli/runner/plugin.rs:1-6`).
- **Registry index and entry validation.** [Implemented] The index is an HTTPS
  base of `<name>.toml` entries; parsing validates every field and fails closed
  when the declared `name` disagrees with the requested file stem
  (`crates/cutver-core/src/plugin/registry/entry.rs:77-97`, `crates/cutver-core/src/plugin/registry.rs:36-49`).
- **Two digest gates.** [Implemented] *Install time*: `apply_add` verifies the
  downloaded bytes against the registry `sha256` before the artifact is renamed
  into the cache (`crates/cutver-core/src/plugin/install/apply.rs:52-60`). *Load time*: the loader
  re-verifies the cached file against the `hash` in `cutver.toml`
  (`crates/cutver-core/src/plugin/driver/wasm.rs:171-183`). Each gate is skipped under exactly two
  conditions: the install-time gate is skipped whenever `apply_add` is not
  reached, which includes `plugin add --dry-run`; the load-time gate is skipped
  when the entry has no `hash` (`verify_sha256` returns `Ok(())` for `None`,
  `crates/cutver-core/src/plugin/driver/wasm.rs:93-96`).

## CLI Surface

[Implemented] The command-line surface exposes `bump`, `doctor`, `changelog`, `open`, `init`, and `plugin` (hidden without the `plugins` feature, `src/cli/args/commands.rs:73-74`). Global `-c` / `--config` overrides configuration discovery. Flag-level syntax, arguments, and exit codes live authoritatively in the [CLI Command Reference](../reference/cli.md).

## Declarative Surface & Manifests

[Implemented] Configuration walks upward to find `cutver.toml` or accepts `-c <path>` (`crates/cutver-core/src/config/discovery.rs`). Manifest editing dispatches across `cargo-package`, `json`, `pyproject`, `gradle`, `regex`, and `plugin` via `manifest::editor_for` (`crates/cutver-core/src/manifest/dispatch.rs:11-73`). Specification keys, surgical-diff limits, and lockfile allowlists are owned by the [Configuration Reference](../reference/configuration.md) and [Manifest Editors](../reference/manifests.md).

## Evolution Roadmap

Status is the point of this table. It covers the capabilities the roadmap named,
not a feature inventory; the reference pages are the inventory. `[Implemented]`
cites the deciding `path:line`; `[Partial]` names what is missing; `[Planned]`
names what was searched for and not found.

| Capability | Status | Evidence |
| :--- | :--- | :--- |
| Canonical `cutver.toml` | Implemented | `crates/cutver-core/src/config/discovery.rs` |
| Primary manifest (`primary = true`, `current_source`) | Implemented | `crates/cutver-core/src/config/types.rs:71-77` |
| Conventional Commits and `bump auto` | Implemented | `crates/cutver-core/src/conventional/deduce.rs:51` |
| Structured changelog categorization | Implemented | `crates/cutver-core/src/changelog/render/body.rs:155-200` |
| `post_bump` hook and `[publish]` hooks | Implemented | `crates/cutver-core/src/bump/exec/hooks.rs:39`, `crates/cutver-core/src/bump/exec/publish.rs:283` |
| `cutver config init` | Implemented | `crates/cutver-core/src/init/scaffold/runner.rs:84` |
| `cutver doctor` version and changelog checks | Implemented | `crates/cutver-core/src/bump/exec/doctor.rs:15,39` |
| `cutver doctor --fix` | Planned | No `--fix` flag exists; `doctor` runs version and changelog checks (`src/cli/args/commands.rs:50-54`). |
| `glob` in `[[manifest]]` | Implemented | Workspace-relative expansion with explicit-path precedence and overlap detection (`crates/cutver-core/src/config/workspace.rs`). |
| Cargo `[workspace.package]` / `version.workspace = true` | Implemented | Reads/writes `[workspace.package].version` and validates inheriting members without overwriting them (`crates/cutver-core/src/manifest/cargo_toml.rs`, `crates/cutver-core/src/bump/exec/manifest.rs`). |
| `[workspace] versioning` and per-member overrides | Implemented | Supports `lockstep` (default) and `independent` member versions inside one release config (`crates/cutver-core/src/config/workspace.rs`, [ADR-0013](../adr/0013-workspace-table-globs-and-independent-member-versions.md)). |
| Independent workspace mode (`--package`, path filtering) | Deferred | No `--package` flag and no independent release unit. The changelog does group commits per declared `package` identity ([configuration reference](../reference/configuration.md)), which reports history per package without changing what ships; the independent mode itself stays deferred, with reasons and a reopen condition in [ADR-0002](../adr/0002-shared-version-with-path-filtered-changelogs.md). |
| Internal workspace dependency cascade | Planned | No code updates inter-manifest dependency constraints. |
| Pre-release channels (`--channel`, promotion) | Implemented | `--channel <alpha\|beta\|rc\|stable>` on `bump` and `plan` (`src/cli/args/commands.rs:50,77`), where a version that already carries a prerelease is promoted by the same flag: one function decides both cases (`crates/cutver-core/src/semver_bump.rs:77`), and a request that settles on the version the workspace already carries is reported as a no-op instead of a release (`crates/cutver-core/src/bump/plan/resolve.rs:30`, `crates/cutver-core/src/bump/exec/pipeline.rs:90`). The tree names the channel the run leaves and the one it lands on (`src/cli/tree.rs:48`). The name is decided in [ADR-0005](../adr/0005-prerelease-channel-supersedes-0004.md), which supersedes ADR-0004: the bare word "channel" is this ladder's, and the CI output channel keeps its qualifier. |
| Pi release skill | Implemented | Shipped as `cutver-release` (planned as `release-creator`): drives `cutver release bump` with a mandatory dry-run simulation and health checks (`.pi/skills/cutver-release/SKILL.md`). |

No `[Planned]` row appears as a configuration key or an example above; those
sections describe only shipped behaviour.
