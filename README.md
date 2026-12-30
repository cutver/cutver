<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cutver-mark-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/cutver-mark-light.svg">
  <img alt="Cutver logo: a geometric C monogram cleaved by a Larimar cyan diagonal blade" src="assets/cutver-mark-dark.svg" width="84" height="84" />
</picture>

# Cutver

Two-phase release platform for polyglot repositories. One `cutver.toml` bumps manifests, checks preflights, credentials, notes, and CI gates before writing disk, renders the changelog, and separates the release commit from tagging and publishing.

[![CI](https://github.com/cutver/cutver/actions/workflows/ci.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/ci.yml)
[![Release](https://github.com/cutver/cutver/actions/workflows/release.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/release.yml)
[![GitHub Release](https://img.shields.io/github/v/release/cutver/cutver?style=flat-square&labelColor=0b0e0f&color=096270&logo=github&logoColor=75ddea)](https://github.com/cutver/cutver/releases)
[![Crates.io](https://img.shields.io/crates/v/cutver.svg?style=flat-square&labelColor=0b0e0f&color=096270&logo=rust&logoColor=75ddea)](https://crates.io/crates/cutver)
[![Cosign + SLSA](https://img.shields.io/badge/supply_chain-cosign_%2B_SLSA-196942?style=flat-square&labelColor=0b0e0f&logo=sigstore&logoColor=5cc489)](https://github.com/cutver/cutver/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-196942?style=flat-square&labelColor=0b0e0f)](LICENSE)

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#what-it-does-today">Capabilities</a> ·
  <a href="#platform-ecosystem">Ecosystem</a> ·
  <a href="#plugins">Plugins</a> ·
  <a href="#planned-work">Planned work</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="https://cutver.dev">cutver.dev</a>
</p>

<p align="center"><sub><a href="https://github.com/user-attachments/assets/5567bfea-a752-4ced-96ee-7fd793ce2562">57-second film</a> of four release commands and a dry run · <a href="docs/accessibility.md">transcript and audio description</a></sub></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/architecture-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/architecture-light.svg">
  <img alt="Cutver two-phase release architecture diagram" src="assets/architecture-dark.svg" width="820" />
</picture>

</div>

## What it does today

Tags that land before CI, credentials, or release notes pass leave broken releases behind. Cutver validates declared prerequisites before mutating the working tree and splits cutting the bump commit from tagging and publishing, so each attested `[publish]` step can resume on the same commit after a failure.

| Capability | Observable behavior |
| :--- | :--- |
| Two-phase release | `cutver release bump --defer-publish` updates manifests, changelog, and commits without tagging; `cutver release publish` tags and ships after smoke tests or note edits, and `--resume --commit <SHA>` continues past attested `[publish]` steps. |
| Fail before writing | `[needs.<phase>]`, `[gates]`, and `[release_notes]` reject missing credentials, unattested CI gates, or missing/blank notes before modifying files. |
| Polyglot workspaces | Dependency graphs, cycle checks, lockfile guards, atomic cascades, and independent `--package <NAME>` releases across Cargo, Node/JS/TS (`npm`, `pnpm`, `yarn`, `bun`), Python (`pyproject.toml`), and Go (`go.mod`). |
| Channels, notes, and hooks | Custom SemVer 2.0 prerelease channels (`--channel <name>`), `cutver release promote`, tag-preserving `cutver release notes-sync` via `forge.v1`, and structured `[hooks]` across 12 lifecycle slots including `on_rollback` and `on_publish_failed`. |
| Signed supply chain | Release workflows create SSH-signed commits and tags, keyless Cosign signatures (`SHA256SUMS.bundle`), and SLSA Build Provenance attestations (`actions/attest@v4`) verifiable with `gh attestation verify`. |
| Contract, core, and MCP | `--json` and `--report` emit `schemaVersion: 1` payloads (exit codes `0`, `1`, `2`); `cutver-core` exposes the Rust engine and `cutver-mcp` serves 21 tools over `rmcp` (MCP `2026-07-28`) with per-root locks. |

## Quick start

Package managers and containers ship the plugin-enabled build (`cutver-plugins-<version>-<slug>`). Building from source requires Rust 1.99+ (`cargo install cutver` builds lean without WASM; pass `--features plugins` to enable WebAssembly plugins).

| Platform | Install |
| :--- | :--- |
| Windows (winget) | `winget install cutver.cutver` |
| Windows (Scoop) | `scoop bucket add cutver https://github.com/cutver/scoop-bucket && scoop install cutver` |
| macOS / Linux (Homebrew) | `brew install cutver/tap/cutver` |
| Rust (Cargo) | `cargo install cutver --features plugins` |
| Container | `docker pull ghcr.io/cutver/cutver:latest` (`:plugins` points to the same digest) |

Initialize `cutver.toml`, check manifest health, and inspect the next release plan:

```bash
cutver config init
cutver doctor
cutver release plan
```

Expected result: `cutver config init` writes `cutver.toml` from detected manifests, `cutver doctor` exits `0` when versions agree, and `cutver release plan` prints the deduced next version. `doctor` and `release plan` are read-only; delete `cutver.toml` to undo `config init`.

### Two-phase release example

Cut the release commit first, inspect the rendered changelog, then tag and publish with reviewed notes:

```bash
cutver release bump auto --defer-publish
git show HEAD:CHANGELOG.md
cutver release publish --tag v1.3.0 --notes-file - <<'EOF'
## Demo 1.3.0

`demo` now greets you on start.
EOF
```

Observed output from a scratch repository (`…` elides build output):

```text
$ cutver release bump auto --defer-publish
[main c22b42f] chore(release): v1.3.0 [skip ci]
…
✔ Release Plan: 1.2.0 -> 1.3.0 (minor (deduced from 1 feature))
…
│   └── tag: v1.3.0 [DEFERRED]
└── Publish
    ├── push: true
    └── deferred: cutver release publish --tag v1.3.0

$ cutver release publish --tag v1.3.0 --notes-file -
…
 * [new tag]         v1.3.0 -> v1.3.0
✔ Published: v1.3.0 at c22b42fafb5f3356f02c498f92bbbe6a661be6df
```

Run `cutver release bump auto` without `--defer-publish` to execute both phases together, or add `--dry-run` to simulate without writing. To sync edited notes onto an existing tag without touching Git history or attestations:

```bash
cutver release notes-sync --tag v1.3.0 --notes-file .github/releases/v1.3.0.md
```

## Platform ecosystem

| Component | Role |
| :--- | :--- |
| [cutver.dev](https://cutver.dev) | Official website, guides, and remote docs MCP server. |
| [cutver/setup](https://github.com/cutver/setup) | GitHub Action installing `cutver` and `cutver-mcp` with `SHA256SUMS` checks and opt-in Cosign bundle verification. |
| [cutver/release-pr](https://github.com/cutver/release-pr) | Rolling Release PR GitHub Action built over the two-phase `--json` contract. |
| [cutver/plugins](https://github.com/cutver/plugins) & [cutver/registry](https://github.com/cutver/registry) | 8 official sandboxed WASM plugins and the declarative index with SHA-256 digests. |
| [cutver/skills](https://github.com/cutver/skills) | Official AI coding agent skills for Cutver 2.x workflows. |
| `cutver-core` & `cutver-mcp` | Embeddable Rust release engine and sibling MCP stdio server inside this workspace. |

## Plugins

Five pipeline stages accept typed plugins over one versioned JSON envelope (`PROTOCOL_VERSION = "1"`):

| Slot | Responsibility |
| :--- | :--- |
| `manifest.v1` | Read, write, and query dependencies and lockfiles for custom manifest formats. |
| `lifecycle.v1` | React to 12 events (`on_pre_bump` through `on_post_release`, `on_pre_publish`, `on_pre_promote`, `on_rollback`, `on_publish_failed`). |
| `changelog.v1` | Render release notes deterministically without network access. |
| `versioning.v1` | Compute the next version with custom schemes such as CalVer. |
| `forge.v1` | Execute idempotent `upsert_release`, `sync_notes`, and `upload_asset` calls against a forge. |

Plugins run as capability-sandboxed WASM modules (`runtime = "wasm"`) or timeout-bounded child processes (`runtime = "process"`), with SHA-256 verification on install and every load. Official plugins in [`cutver/registry`](https://github.com/cutver/registry): `github-publish`, `gitlab-publish`, `gitea-publish`, `webhook-notify`, `helm-chart`, `calver`, `keepachangelog`, and `github-releases`.

```bash
cutver plugin schema > cutver-plugin-contract.schema.json
cutver plugin search
```

## Planned work

Accepted proposals and tracked items beyond `v2.4.0`:

- Tamper-resistant gate attestations with Sigstore bundles and DSSE: [ADR-0021](docs/adr/0021-tamper-resistant-gate-attestations-with-sigstore-and-dsse.md) and [#561](https://github.com/cutver/cutver/issues/561)
- Pluggable `doctor` and preflight checks (`check.v1`): [ADR-0015](docs/adr/0015-check-v1-capability-for-pluggable-doctor-and-preflight-guards.md)
- Typed registry publishers (`publish.v1`): [ADR-0016](docs/adr/0016-publish-v1-capability-for-typed-registry-publishers.md)
- Transactional `doctor --fix` remediation: [ADR-0018](docs/adr/0018-transactional-doctor-fix-remediation.md)
- Move root CLI crate into `crates/cutver-cli`: [#555](https://github.com/cutver/cutver/issues/555)

## Documentation

| Area | Guides and references |
| :--- | :--- |
| Start here | [Getting Started](docs/guides/getting-started.md) · [Installation](docs/guides/installation.md) · [Visual Tour](docs/guides/visual-tour.md) · [FAQ](docs/guides/faq.md) |
| Configuration and CLI | [cutver.toml Reference](docs/reference/configuration.md) · [Manifests](docs/reference/manifests.md) · [CLI and Exit Codes](docs/reference/cli.md) · [Machine Contract](docs/internals/machine-contract.md) |
| Release safety and CI | [Gates](docs/guides/gates.md) · [GitHub Actions](docs/integrations/github-actions.md) · [Release PR Workflow](docs/integrations/release-pr-workflow.md) · [Production Workflow](docs/integrations/production-release-workflow.md) · [Containers](docs/integrations/containers.md) |
| MCP and agents | [MCP Server](docs/integrations/mcp.md) · [MCP Tools](docs/reference/mcp-tools.md) · [AI Coding Skills](docs/integrations/agent-skills.md) |
| Monorepos and plugins | [Monorepos](docs/guides/monorepos.md) · [Plugin Overview](docs/guides/plugin-overview.md) · [Capabilities](docs/guides/plugin-capabilities.md) · [Authoring](docs/guides/plugin-authoring.md) · [Process Runtime](docs/guides/plugin-process-runtime.md) |
| Internals and policy | [Architecture](docs/internals/design.md) · [Pipeline and Atomicity](docs/internals/pipeline.md) · [Release Resume](docs/internals/release-resume.md) · [Versioning Policy](docs/reference/versioning-policy.md) |
| Contributing | [Contributing](CONTRIBUTING.md) · [Governance](https://github.com/cutver/.github/blob/main/GOVERNANCE.md) · [Local Gate](docs/internals/local-gate.md) · [Insignia](docs/reference/insignia.md) · [Accessibility](docs/accessibility.md) |

## Security and license

Cutver sends no telemetry; network traffic occurs only during git pushes, plugin installs or searches, or configured hooks and publish commands. Configured `[hooks]` and `[publish]` commands execute in your shell. Native `runtime = "process"` plugins start from `env_clear()` with only a minimal system baseline and keys declared in `permissions.env`. Report vulnerabilities privately through [SECURITY.md](SECURITY.md).

MIT © [Cutver Authors](https://github.com/cutver/cutver) & [Row0902](https://github.com/Row0902)
