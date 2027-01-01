<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cutver-mark-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/cutver-mark-light.svg">
  <img alt="Cutver logo: a geometric C monogram cleaved by a Larimar cyan diagonal blade" src="assets/cutver-mark-dark.svg" width="84" height="84" />
</picture>

# Cutver

Two-phase release platform for polyglot repositories. Bump manifests, check signed gates, write changelogs, and publish only after verification passes.

[![CI](https://github.com/cutver/cutver/actions/workflows/ci.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/ci.yml)
[![Release](https://github.com/cutver/cutver/actions/workflows/release.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/release.yml)
[![GitHub Release](https://img.shields.io/github/v/release/cutver/cutver?style=flat-square&labelColor=0b0e0f&color=096270&logo=github&logoColor=75ddea)](https://github.com/cutver/cutver/releases)
[![Crates.io](https://img.shields.io/crates/v/cutver.svg?style=flat-square&labelColor=0b0e0f&color=096270&logo=rust&logoColor=75ddea)](https://crates.io/crates/cutver)
[![Cosign + SLSA](https://img.shields.io/badge/supply_chain-cosign_%2B_SLSA-196942?style=flat-square&labelColor=0b0e0f&logo=sigstore&logoColor=5cc489)](https://github.com/cutver/cutver/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-196942?style=flat-square&labelColor=0b0e0f)](LICENSE)

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#capabilities">Capabilities</a> ·
  <a href="#ecosystem">Ecosystem</a> ·
  <a href="#plugins">Plugins</a> ·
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

## Capabilities

Tags that land before CI, credentials, or release notes pass leave broken releases behind. Cutver validates declared prerequisites before mutating the working tree and splits cutting the release commit from tagging and publishing, so attested publish steps resume on the same commit after a failure.

| Capability | Observable behavior |
| :--- | :--- |
| Two-phase release | `cutver release bump --defer-publish` updates manifests, changelog, and commits without tagging; `cutver release publish` tags and ships after smoke checks or note edits, and `--resume --commit <SHA>` continues past attested publish steps. |
| Fail-closed gates | `[needs.<phase>]`, `[gates]`, `[gates.trust]`, and `[release_notes]` reject missing credentials, missing or untrusted gate attestations, and blank notes before modifying files; `cutver doctor --fix` remediates supported drift transactionally. |
| Polyglot workspaces | Dependency graphs, cycle checks, lockfile guards, atomic cascades, full workspace `cutver release plan` trees, and independent `--package <NAME>` releases across Cargo, Node/JS/TS, Python, and Go. |
| Channels, notes, and hooks | Custom SemVer prerelease channels (`--channel <name>`), `cutver release promote`, tag-preserving `cutver release notes-sync`, and lifecycle hooks across pre-bump, post-bump, publish, rollback, and failure stages. |
| Signed supply chain | Release workflows sign commits, tags, gate verdicts (`cutver gate verify`), checksums, and build provenance before promoting a release. |
| Automation and MCP | `--json` and `--report` emit versioned machine contracts; the workspace also ships an embeddable engine crate and the `cutver-mcp` stdio server for coding agents. |

## Quick start

Package managers and containers ship the plugin-enabled build. `cargo install cutver` builds lean without the WebAssembly runtime; pass `--features plugins` to enable plugins or `--features plugins,attest-verify` to include offline gate signature verification.

| Platform | Install |
| :--- | :--- |
| Windows (winget) | `winget install cutver.cutver` |
| Windows (Scoop) | `scoop bucket add cutver https://github.com/cutver/scoop-bucket && scoop install cutver` |
| macOS / Linux (Homebrew) | `brew install cutver/tap/cutver` |
| Rust (Cargo) | `cargo install cutver --features plugins` |
| Container | `docker pull ghcr.io/cutver/cutver:latest` |

Initialize `cutver.toml`, check manifest health, and inspect the next release plan:

```bash
cutver config init
cutver doctor
cutver release plan
```

Expected result: `cutver config init` writes `cutver.toml` from detected manifests, `cutver doctor` exits `0` when versions agree, and `cutver release plan` renders the deduced release plan. `doctor` and `release plan` are read-only; delete `cutver.toml` to undo `config init`.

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

## Ecosystem

| Project | Role |
| :--- | :--- |
| [cutver.dev](https://cutver.dev) | Official website, guides, references, and remote docs MCP server. |
| [cutver/setup](https://github.com/cutver/setup) | GitHub Action that installs, caches, and verifies `cutver` and `cutver-mcp` across Linux, macOS, and Windows runners. |
| [cutver/release-pr](https://github.com/cutver/release-pr) | GitHub Action for rolling Release PRs built on Cutver's two-phase release lifecycle. |
| [cutver/plugins](https://github.com/cutver/plugins) & [cutver/registry](https://github.com/cutver/registry) | Official first-party plugins and the declarative catalog with capabilities and integrity digests. |
| [cutver/skills](https://github.com/cutver/skills) | Official AI coding agent skills for Cutver release workflows, gates, changelogs, and plugins. |
| `cutver-core` & `cutver-mcp` | Embeddable release engine crate and sibling MCP stdio server inside this workspace. |

## Plugins

Cutver routes extension points through one versioned JSON envelope covering manifests, lifecycle hooks, changelogs, versioning schemes, forges, diagnostic checks, and registry publishers. Plugins run as capability-sandboxed WebAssembly modules or timeout-bounded child processes, with SHA-256 verification on install and every load.

Browse verified plugins in [`cutver/registry`](https://github.com/cutver/registry) or review the capability contracts in [Plugin Capabilities](docs/guides/plugin-capabilities.md).

```bash
cutver plugin search
cutver plugin schema > cutver-plugin-contract.schema.json
```

## Documentation

| Area | Guides and references |
| :--- | :--- |
| Start here | [Getting Started](docs/guides/getting-started.md) · [Installation](docs/guides/installation.md) · [Visual Tour](docs/guides/visual-tour.md) · [FAQ](docs/guides/faq.md) |
| Configuration and CLI | [cutver.toml Reference](docs/reference/configuration.md) · [Manifests](docs/reference/manifests.md) · [CLI and Exit Codes](docs/reference/cli.md) · [Machine Contract](docs/internals/machine-contract.md) |
| Release safety and CI | [Gates](docs/guides/gates.md) · [GitHub Actions](docs/integrations/github-actions.md) · [Release PR Workflow](docs/integrations/release-pr-workflow.md) · [Production Workflow](docs/integrations/production-release-workflow.md) · [Containers](docs/integrations/containers.md) |
| MCP and agents | [MCP Server](docs/integrations/mcp.md) · [MCP Tools](docs/reference/mcp-tools.md) · [AI Coding Skills](docs/integrations/agent-skills.md) |
| Monorepos and plugins | [Monorepos](docs/guides/monorepos.md) · [Plugin Overview](docs/guides/plugin-overview.md) · [Capabilities](docs/guides/plugin-capabilities.md) · [Authoring](docs/guides/plugin-authoring.md) · [Process Runtime](docs/guides/plugin-process-runtime.md) |
| Internals and roadmap | [Architecture](docs/internals/design.md) · [Pipeline and Atomicity](docs/internals/pipeline.md) · [Release Resume](docs/internals/release-resume.md) · [Versioning Policy](docs/reference/versioning-policy.md) · [ADRs](https://github.com/cutver/cutver/tree/main/docs/adr) · [Issues](https://github.com/cutver/cutver/issues) |
| Contributing | [Contributing](CONTRIBUTING.md) · [Governance](https://github.com/cutver/.github/blob/main/GOVERNANCE.md) · [Local Gate](docs/internals/local-gate.md) · [Insignia](docs/reference/insignia.md) · [Accessibility](docs/accessibility.md) |

## Security and license

Cutver sends no telemetry; network traffic occurs only during Git pushes, plugin installs or searches, or configured hooks and publish commands. Configured `[hooks]` and `[publish]` commands execute in your shell. Native process plugins start with a cleared environment containing only a minimal system baseline and keys declared in `permissions.env`. Report vulnerabilities privately through [SECURITY.md](SECURITY.md).

MIT © [Cutver Authors](https://github.com/cutver/cutver) & [Row0902](https://github.com/Row0902)
