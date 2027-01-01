# cutver 2.5.0-rc.1 | Hexagonal Engine, Codegen Contract, MCP Parity, and Larimar CLI
2027-01-01 | cutver-core 0.10.0 | cutver-pdk 0.4.0 | cutver-macros 0.1.0 | schemaVersion: 1

Cutver 2.5.0-rc.1 is the release candidate introducing the centralized `CutverEngine` facade, hexagonal I/O ports, `PlanDigest` authorization type-state, generated TypeScript wire contracts, `check.v1` and `publish.v1` plugin contracts, DSSE Ed25519 signed gate attestations, full workspace plan rendering, and the Larimar mineral CLI theme. The CLI crate now lives at `crates/cutver-cli` while keeping the `cutver` binary name and `schemaVersion: 1` contract intact. Companion crates `cutver-macros 0.1.0`, `cutver-pdk 0.4.0`, and `cutver-core 0.10.0` are published to crates.io ahead of this prerelease.

## At a glance

| Area | Change | Action required | Ref |
| :--- | :--- | :--- | :--- |
| Engine and ports | Hexagonal `EnginePorts`, `CutverEngine`, `PolicyEngine`, `WorkspaceLock`, `OverlayWorkspaceFs`, `EventSink`, and `PlanDigest -> AuthorizedPlan` authorization | No | [#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569) |
| Workspace layout | Moved root CLI crate into `crates/cutver-cli`; added `crates/cutver-macros` and `crates/xtask` codegen | No | [#567](https://github.com/cutver/cutver/pull/567), [#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569) |
| Plugin contracts | Added `check.v1` (ADR-0015) and `publish.v1` (ADR-0016) guest contracts, golden fixtures, and schemas | No | [#569](https://github.com/cutver/cutver/pull/569) |
| CLI and MCP parity | Full workspace `cutver release plan` human tree, Larimar `Theme`, Wave 4 nouns, and 44-tool `cutver-mcp` parity | No | [#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569) |
| Signed gate attestations | DSSE Ed25519 signing and fail-closed verification for `smoke` and `smoke-plugins` gates via `[gates.trust]` and `attest-verify` | No | [#571](https://github.com/cutver/cutver/pull/571) |
| Supply chain and CI | SLSA provenance, native ARM64 builds, `ADR-0021` to `ADR-0025`, and `CONTRACT.md` updates | No | [#562](https://github.com/cutver/cutver/pull/562), [#565](https://github.com/cutver/cutver/pull/565), [#566](https://github.com/cutver/cutver/pull/566) |

> [!NOTE]
> This is a release candidate on the `rc` channel. It is marked as a prerelease (leaving the GitHub `latest` slot on `v2.4.0`), and Homebrew, Scoop, and Winget stay pinned to `v2.4.0` until stable `2.5.0` ships. Existing `cutver.toml` files remain valid with no edits.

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

## Cryptographically signed gate attestations

[#571](https://github.com/cutver/cutver/pull/571) | ADR-0021
*Action required*: no.

Gate attestations written during previous releases recorded plain JSON verdicts with no cryptographic signature, so `cutver release publish` trusted the file contents on disk rather than a verifiable key. The release binary also compiled without the `attest-verify` feature.

Release builds now compile with `--features plugins,attest-verify`, and `cutver.toml` declares `[gates.trust]` with `require_signed = true` and the repository Ed25519 public key. The `attest` job fails closed when `CUTVER_GATE_SIGNING_KEY` is absent, signs both `smoke` and `smoke-plugins` as in-toto Statement v1 payloads inside DSSE v1.0.2 Ed25519 envelopes via `cutver gate attest --sign-key`, and verifies both verdicts with `cutver gate verify --commit` before `publish` runs.

```bash
cutver gate trust --json
cutver gate verify --commit <40-hex-sha> --json
```

## Changed subsystems and plugin contracts

*Action required*: no.

- Added namespaced `<pkg>-v<semver>` independent release pipeline support, `publish-library.yml`, post-bump `api-signatures.txt` refresh via `[hooks.post_bump]` (`API_SNAPSHOT=update` and explicit `stage_paths`), fixed `release-smoke` fixture paths after `#567`, pinned `sigstore/cosign-installer@v4.1.4`, and pinned `cutver/setup` to `v1.6.0` (`98009526ec9b2da228a47f7e3da4e019fe746dd4`) ([#570](https://github.com/cutver/cutver/pull/570), [#571](https://github.com/cutver/cutver/pull/571), [#572](https://github.com/cutver/cutver/pull/572)).
- Added `check.v1` diagnostic plugin contract (ADR-0015) and `publish.v1` publishing plugin contract (ADR-0016) across `cutver-pdk 0.4.0`, `cutver-core 0.10.0`, and `cutver-cli` ([#569](https://github.com/cutver/cutver/pull/569)).
- Added `crates/cutver-macros` with `cutver_op` and `cutver_capability` procedural macros for operation metadata and contract consistency ([#568](https://github.com/cutver/cutver/pull/568), [#569](https://github.com/cutver/cutver/pull/569)).
- Migrated the root CLI crate into `crates/cutver-cli` so workspace layout separates binary, core engine, PDK, macros, MCP adapter, and codegen ([#567](https://github.com/cutver/cutver/pull/567)).
- Added SLSA provenance, native ARM64 release builds, and refreshed repository documentation ([#562](https://github.com/cutver/cutver/pull/562)).
- Added platform architecture records `ADR-0021` through `ADR-0025` and updated `CONTRACT.md` ([#565](https://github.com/cutver/cutver/pull/565), [#566](https://github.com/cutver/cutver/pull/566)).

## What this release does not include

- Stable promotion of `2.5.0`, moving the GitHub `latest` slot off `v2.4.0`, or updates to Homebrew, Scoop, or Winget manifests (deferred to the stable release).
- Publication of `cutver-mcp` to crates.io (`publish = false` in `crates/cutver-mcp/Cargo.toml`).
- Desktop UI binaries (`cutver-app` ships from its own repository).

<details>
<summary>Verification boundary</summary>

- Verified via PR `#569` CI (11/11 required checks passed across Linux, macOS, and Windows default and `plugins` matrices, `Publish dry-run`, container build, and contract checks) at merge commit `792eac9`.
- Verified companion crates published on crates.io (`yanked: false`): `cutver-macros 0.1.0`, `cutver-pdk 0.4.0`, and `cutver-core 0.10.0`.
- Verified end-to-end release publication via run [`53094031670`](https://github.com/cutver/cutver/actions/runs/53094031670) (`Check & Version`, 8/8 `Build plugins` with `plugins,attest-verify`, 8/8 `Smoke plugins`, DSSE Ed25519 `Attest the release gates`, Cosign `v4.1.4` `SHA256SUMS.bundle`, SLSA build provenance, `cutver 2.5.0-rc.1` published to crates.io with `yanked: false`, and live `cutver/setup@v1.6.0` smoke verification with `verify-signature: "true"`).
- Verified Ed25519 signed gate attestations and release workflow pins via `attest_security_contract` (4/4), `release_pipeline_contract` (59/59), and `api_signatures` (17/17).
- Not yet verified in production: post-RC stable promotion and package-manager manifest updates (run on stable `2.5.0` only).

</details>
