<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cutver-mark-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/cutver-mark-light.svg">
  <img alt="Cutver logo: a geometric C monogram cleaved by a Larimar cyan diagonal blade" src="assets/cutver-mark-dark.svg" width="84" height="84" />
</picture>

# cutver

One `cutver.toml` bumps every declared manifest across languages, validates preflights, credentials, and CI gates before the first write, renders the changelog, and splits cutting from publishing. Run it locally, in CI, through a versioned `--json` contract, or over MCP.

[![CI](https://github.com/cutver/cutver/actions/workflows/ci.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/ci.yml)
[![Release](https://github.com/cutver/cutver/actions/workflows/release.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/release.yml)
[![GitHub Release](https://img.shields.io/github/v/release/cutver/cutver?style=flat-square&labelColor=0b0e0f&color=096270&logo=github&logoColor=75ddea)](https://github.com/cutver/cutver/releases)
[![released with: cutver](https://img.shields.io/badge/released%20with-cutver-096270?style=flat-square&labelColor=0b0e0f&logo=git&logoColor=75ddea)](https://github.com/cutver/cutver)
[![Cosign Signed](https://img.shields.io/badge/cosign-signed_binaries-196942?style=flat-square&labelColor=0b0e0f&logo=sigstore&logoColor=5cc489)](https://github.com/cutver/cutver/releases)
[![Crates.io](https://img.shields.io/crates/v/cutver.svg?style=flat-square&labelColor=0b0e0f&color=096270&logo=rust&logoColor=75ddea)](https://crates.io/crates/cutver)
[![License: MIT](https://img.shields.io/badge/license-MIT-196942?style=flat-square&labelColor=0b0e0f)](LICENSE)

<p align="center">
  <strong><a href="#quick-start">Quick start</a></strong> ·
  <a href="#what-it-does-today">Capabilities</a> ·
  <a href="#two-phase-release">Two-phase release</a> ·
  <a href="#plugins">Plugins</a> ·
  <a href="#planned-work">Planned work</a> ·
  <a href="#documentation">Docs</a>
</p>

<p align="center"><sub><a href="https://github.com/user-attachments/assets/5567bfea-a752-4ced-96ee-7fd793ce2562">57-second film</a> of four release commands and a dry run · <a href="docs/accessibility.md">transcript and audio description</a></sub></p>

</div>

## What it does today

Release failures hurt when a tag already exists on the remote before CI or credentials fail, so Cutver checks every declared prerequisite before writing disk and lets you split the release commit from tag publication. When a publish command fails mid-way, attested steps let you resume on the same commit instead of force-moving tags.

| Capability | Observable behavior |
| :--- | :--- |
| Two-phase release | `cutver release bump --defer-publish` writes manifests, changelog, and the release commit without tagging; `cutver release publish` tags and ships after smoke tests or note edits. |
| Fail before writing | `[needs.<phase>]`, `[gates]`, and `[release_notes]` reject missing credentials, unattested CI gates, or missing notes before mutating the working tree. |
| Recoverable publish | Each `[publish]` command is attested on success so `cutver release publish --resume --commit <SHA>` continues without re-tagging. |
| Workspaces and globs | `[workspace]` versioning, `[[manifest]]` glob expansion, and Cargo `[workspace.package]` inheritance keep multi-manifest repos aligned under one transaction. |
| Prerelease channels | Custom validated prerelease channels (`--channel <name>`) and `cutver release promote` advance forward along one SemVer 2.0 ladder. |
| Machine contract and core | `--json` and `--report` emit `schemaVersion: 1` payloads with exit codes `0` (ok), `1` (error), and `2` (drift); `cutver-core` exposes the engine as a Rust crate and `cutver-mcp` exposes it over stdio MCP. |
| Current boundary | Each release cuts one version unit across the repository; independent per-package releases and dependency cascades are proposed in [ADR-0017](docs/adr/0017-reopen-adr-0002-workspace-dependency-cascade-and-independent-releases.md). |

## Quick start

Package managers and containers ship the plugin-enabled build (`cutver-plugins-<version>-<slug>`). Building from source with Cargo requires Rust 1.99+ (`cargo install cutver` builds lean without the WASM runtime; add `--features plugins` for WebAssembly plugins).

| Platform | Install |
| :--- | :--- |
| Windows (winget) | `winget install cutver.cutver` |
| Windows (Scoop) | `scoop install cutver` |
| macOS / Linux (Homebrew) | `brew install cutver/tap/cutver` |
| Rust (Cargo) | `cargo install cutver --features plugins` |
| Containers | `docker pull ghcr.io/cutver/cutver:latest` (`:plugins` is the same image) |

Generate a starter `cutver.toml`, verify manifest health, and inspect the next release plan:

```bash
cutver config init
cutver doctor
cutver release plan
```

Expected result: `cutver config init` creates `cutver.toml` from detected manifests, `cutver doctor` exits `0` when versions agree, and `cutver release plan` prints the deduced next version.
Scope note: `doctor` and `release plan` are read-only; remove `cutver.toml` to undo `config init`.

A minimal `cutver.toml` synchronizing Cargo and Node manifests with a preflight test command:

```toml
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[[manifest]]
path = "package.json"
kind = "json"

[preflight]
tests = "cargo test"
```

## Two-phase release

Cut the release commit first, inspect the rendered changelog, then tag and publish with reviewed or rewritten notes:

```bash
cutver release plan
cutver release bump auto --defer-publish
git show HEAD:CHANGELOG.md
cutver release publish --tag v1.3.0 --notes-file - <<'EOF'
## Demo 1.3.0

`demo` now greets you on start. Rewritten by hand before it was published.
EOF
```

Real output from a scratch repository (`…` elides build noise):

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
├── Tag
│   └── v1.3.0
└── Push
    └── git push origin refs/tags/v1.3.0
```

Without `--defer-publish`, both phases run in one command; `--dry-run` simulates without writing. See [Pipeline Execution & Atomic Guarantees](docs/internals/pipeline.md).

## Plugins

The core implements every stage; four stages are also typed plugin slots over one versioned JSON envelope:

| Slot | What the plugin decides |
| :--- | :--- |
| `manifest.v1` | Read and write a manifest format the core does not know. |
| `lifecycle.v1` | Run on `on_pre_bump`, `on_post_bump`, or `on_post_release`. |
| `changelog.v1` | Render the release notes. |
| `versioning.v1` | Decide the next version from commits. |

Plugins run as capability-sandboxed WASM modules (`runtime = "wasm"`) or timeout-bounded child processes (`runtime = "process"`), with SHA-256 digest verification on install (`cutver plugin add`) and every load. See [Plugin Overview](docs/guides/plugin-overview.md), [Writing a Plugin](docs/guides/plugin-authoring.md), and [Plugin Reference](docs/reference/plugins.md).

## Planned work

Proposed architecture decisions not yet shipped live under `docs/adr/`:

- Typed forge release and notes-sync capability (`forge.v1`): [ADR-0014](docs/adr/0014-forge-v1-capability-for-forge-release-operations.md)
- Pluggable `doctor` and preflight checks (`check.v1`) and typed registry publishers (`publish.v1`): [ADR-0015](docs/adr/0015-check-v1-capability-for-pluggable-doctor-and-preflight-guards.md), [ADR-0016](docs/adr/0016-publish-v1-capability-for-typed-registry-publishers.md)
- Workspace dependency cascade and independent per-package releases: [ADR-0017](docs/adr/0017-reopen-adr-0002-workspace-dependency-cascade-and-independent-releases.md)
- Transactional `doctor --fix` remediation and expanded lifecycle hooks: [ADR-0018](docs/adr/0018-transactional-doctor-fix-remediation.md), [ADR-0019](docs/adr/0019-lifecycle-and-shell-hooks-evolution.md)

## Documentation

| Area | Guides & References |
| :--- | :--- |
| Start here | [Getting Started](docs/guides/getting-started.md) · [Installation](docs/guides/installation.md) · [Visual Tour](docs/guides/visual-tour.md) · [FAQ](docs/guides/faq.md) |
| Configuration & CLI | [cutver.toml Reference](docs/reference/configuration.md) · [Manifests](docs/reference/manifests.md) · [CLI & Exit Codes](docs/reference/cli.md) · [Machine Contract](docs/internals/machine-contract.md) |
| Release safety & CI | [Gates](docs/guides/gates.md) · [GitHub Actions](docs/integrations/github-actions.md) · [Release PR Workflow](docs/integrations/release-pr-workflow.md) · [Production Workflow](docs/integrations/production-release-workflow.md) · [Containers](docs/integrations/containers.md) · [MCP Server](docs/integrations/mcp.md) · [AI Coding Skills](docs/integrations/agent-skills.md) |
| Monorepos & Plugins | [Monorepos](docs/guides/monorepos.md) · [Plugin Overview](docs/guides/plugin-overview.md) · [Process Runtime](docs/guides/plugin-process-runtime.md) · [Reference Plugin](docs/guides/plugin-github-publish.md) |
| Internals | [Architecture](docs/internals/design.md) · [Pipeline & Atomicity](docs/internals/pipeline.md) · [Release Resume](docs/internals/release-resume.md) · [Engine API Snapshot](docs/internals/engine-api-snapshot.md) |
| Contributing | [Contributing Guide](CONTRIBUTING.md) · [Local Gate](docs/internals/local-gate.md) · [Insignia](docs/reference/insignia.md) · [Accessibility](docs/accessibility.md) |

## Security and license

Cutver has no built-in telemetry; network traffic happens only when you run git pushes, plugin installs or searches, or configured hooks and publish commands. Configured `[hooks]` and `[publish]` commands run in your shell; native `runtime = "process"` plugins start from `env_clear()` plus a minimal system baseline and only the keys declared in `permissions.env`. Report vulnerabilities privately via [SECURITY.md](SECURITY.md).

MIT © [Cutver Authors](https://github.com/cutver/cutver) & [Row0902](https://github.com/Row0902)
