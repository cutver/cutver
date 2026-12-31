# cutver 2.5.0-rc.1 | Hexagonal Engine, Codegen Contract, MCP Parity, and Larimar CLI
2026-12-31 | cutver-core 0.10.0 | cutver-pdk 0.4.0 | cutver-macros 0.1.0 | schemaVersion: 1

Cutver 2.5.0-rc.1 is the release candidate introducing the centralized `CutverEngine` facade, hexagonal I/O ports, `PlanDigest` authorization type-state, generated TypeScript wire contracts, `check.v1` and `publish.v1` plugin contracts, full workspace plan rendering, and the Larimar mineral CLI theme. The CLI crate now lives at `crates/cutver-cli` while keeping the `cutver` binary name and `schemaVersion: 1` contract intact. Companion crates `cutver-macros 0.1.0`, `cutver-pdk 0.4.0`, and `cutver-core 0.10.0` are published in topological order ahead of this prerelease.

## At a glance

| Area | Change | Action required | Ref |
| :--- | :--- | :--- | :--- |
| Engine and ports | Hexagonal `EnginePorts`, `CutverEngine`, `PolicyEngine`, `WorkspaceLock`, `OverlayWorkspaceFs`, `EventSink`, and `PlanDigest -> AuthorizedPlan` authorization | No | [#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569) |
| Workspace layout | Moved root CLI crate into `crates/cutver-cli`; added `crates/cutver-macros` and `crates/xtask` codegen | No | [#567](https://github.com/cutver/cutver/pull/567), [#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569) |
| Plugin contracts | Added `check.v1` (ADR-0015) and `publish.v1` (ADR-0016) guest contracts, golden fixtures, and schemas | No | [#569](https://github.com/cutver/cutver/pull/569) |
| CLI and MCP parity | Full workspace `cutver release plan` human tree, Larimar `Theme`, Wave 4 nouns, and 44-tool `cutver-mcp` parity | No | [#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569) |
| Supply chain and CI | SLSA provenance, native ARM64 builds, `ADR-0021` to `ADR-0025`, and `CONTRACT.md` updates | No | [#562](https://github.com/cutver/cutver/pull/562), [#565](https://github.com/cutver/cutver/pull/565), [#566](https://github.com/cutver/cutver/pull/566) |

> [!NOTE]
> This is a release candidate on the `rc` channel. Package managers (Homebrew, Scoop, and Winget) stay pinned to `v2.4.0` until `v2.5.0` stable ships. Existing `cutver.toml` files remain valid with no edits.

## Hexagonal engine ports and PlanDigest authorization

[#568](https://github.com/cutver/cutver/pull/568) | [#569](https://github.com/cutver/cutver/pull/569) | ADR-0023
*Action required*: no.

External hosts such as desktop apps and REST/SSE servers need a single synchronous engine facade with injectable I/O, locking, and authorization rather than shelling out to stdout or bypassing guards. Previously, release logic called ambient filesystem, clock, and Git helpers directly across scattered modules.

`cutver-core 0.10.0` consolidates all runtime effects behind `EnginePorts` (`WorkspaceFs`, `Clock`, `GitPort`, `ProcessExecutor`, `SecretProvider`, `EventSink`, and `WorkspaceLock`) and exposes `CutverEngine`. Every mutating release action computes a canonical FIPS 180-4 SHA-256 `PlanDigest` inside `PlannedAction`, which must match both the approved digest and current `HEAD` before minting an `AuthorizedPlan`. `OverlayWorkspaceFs` computes in-memory unified diffs without touching the working tree.

```bash
cutver release plan --json
cutver doctor --json
```

## Codegen contract, workspace tree, and MCP parity

[#567](https://github.com/cutver/cutver/pull/567) | [#568](https://github.com/cutver/cutver/pull/568) | [#569](https://github.com/cutver/cutver/pull/569)
*Action required*: no.

Maintaining separate hand-written TypeScript definitions for `OperationId`, `FailureCode`, and `EventEnvelope` risked drift between Rust and UI clients. Running `cutver release plan` without `--package` in independent workspaces previously emitted no human tree summary.

`crates/xtask` now generates `contracts/generated/cutver-contract.ts` directly from `cutver_core::contract`. In `cutver-cli`, `cutver release plan` renders the full workspace tree when `--package` is omitted, and output styling uses the Larimar mineral `Theme` across `None`, `Ansi16`, and `TrueColor` levels. `cutver-mcp` reaches 44-tool parity against the engine operation catalog.

## Changed subsystems and plugin contracts

*Action required*: no.

- Added `check.v1` diagnostic plugin contract (ADR-0015) and `publish.v1` publishing plugin contract (ADR-0016) across `cutver-pdk 0.4.0`, `cutver-core 0.10.0`, and `cutver-cli` ([#569](https://github.com/cutver/cutver/pull/569)).
- Added `crates/cutver-macros` with `cutver_op` and `cutver_capability` procedural macros for operation metadata and contract consistency ([#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569)).
- Migrated the root CLI crate into `crates/cutver-cli` so workspace layout separates binary, core engine, PDK, macros, MCP adapter, and codegen ([#567](https://github.com/cutver/cutver/pull/567)).
- Added SLSA provenance, native ARM64 release builds, and refreshed repository documentation ([#562](https://github.com/cutver/cutver/pull/562)).
- Added platform architecture records `ADR-0021` through `ADR-0025` and updated `CONTRACT.md` ([#565](https://github.com/cutver/cutver/pull/565), [#566](https://github.com/cutver/cutver/pull/566)).

## What this release does not include

- Stable promotion of `v2.5.0` or updates to Homebrew, Scoop, or Winget manifests (deferred to the stable release).
- Publication of `cutver-mcp` to crates.io (`publish = false` in `crates/cutver-mcp/Cargo.toml`).
- Desktop UI binaries (`cutver-app` ships from its own repository).

<details>
<summary>Verification boundary</summary>

- Verified via PR `#569` CI (11/11 required checks passed across Linux, macOS, and Windows default and `plugins` matrices, `Publish dry-run`, container build, and contract checks) at merge commit `792eac9`.
- Verified `cutver release plan minor --package cutver --channel rc --json` against the prepared `cutver-v2.5.0-rc.1` notes path before opening the release preparation pull request.
- Companion crates `cutver-macros 0.1.0`, `cutver-pdk 0.4.0`, and `cutver-core 0.10.0` must be published to crates.io in topological order before `release.yml` runs for `cutver-v2.5.0-rc.1`.
- Not yet verified in production: post-RC stable promotion and package-manager manifest updates (run on stable `v2.5.0` only).

</details>
