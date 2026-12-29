<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cutver-mark-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/cutver-mark-light.svg">
  <img alt="Cutver logo: a geometric C monogram cleaved by a Larimar cyan diagonal blade" src="assets/cutver-mark-dark.svg" width="84" height="84" />
</picture>

# cutver

One `cutver.toml` bumps manifests across polyglot workspaces, validates preflights, credentials, notes, and CI gates before writing disk, renders the changelog, and splits cutting from publishing. Run it locally, in CI, through a versioned `--json` contract, or over MCP.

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

Release failures hurt when a tag lands on the remote before CI or credentials fail, so Cutver checks every declared prerequisite before writing disk and lets you split the release commit from tag publication. When a publish command fails mid-way, attested steps let you resume on the same commit instead of moving tags.

| Capability | Observable behavior |
| :--- | :--- |
| Two-phase release | `cutver release bump --defer-publish` writes manifests, changelog, and the release commit without tagging; `cutver release publish` tags and ships after smoke tests or note edits. |
| Fail before writing | `[needs.<phase>]`, `[gates]`, and `[release_notes]` reject missing credentials, unattested CI gates, or blank/missing notes before mutating the working tree. |
| Recoverable publish | Each `[publish]` command is attested on success so `cutver release publish --resume --commit <SHA>` continues without re-tagging. |
| Polyglot workspaces | Dependency graph, cycle checks, lockfile guards, atomic cascades, and independent `--package <NAME>` releases across Cargo, Node/JS/TS (`npm`, `pnpm`, `yarn`, `bun`), Python (`pyproject.toml`), and Go (`go.mod`). |
| Forge sync and hooks | `cutver release notes-sync` updates published release notes through `forge.v1` without moving tags; `[hooks]` supports structured tables (`commands`, `timeout_seconds`, `env`, `channels`, `stage_paths`) across 12 lifecycle slots including best-effort `on_rollback` and `on_publish_failed`. |
| Prerelease channels | Custom validated prerelease channels (`--channel <name>`) and `cutver release promote` advance forward along one SemVer 2.0 ladder. |
| Contract, core, and MCP | `--json` and `--report` emit `schemaVersion: 1` payloads (exit codes `0`, `1`, `2`); `cutver-core` exposes the engine in Rust and `cutver-mcp` serves 21 tools on `rmcp` (MCP `2026-07-28`) with cross-process per-root locks. |

## Quick start

Package managers and containers ship the plugin-enabled build (`cutver-plugins-<version>-<slug>`). Building from source requires Rust 1.99+ (`cargo install cutver` builds lean without WASM; add `--features plugins` for WebAssembly plugins).

| Platform | Install |
| :--- | :--- |
| Windows (winget) | `winget install cutver.cutver` |
| Windows (Scoop) | `scoop bucket add cutver https://github.com/cutver/scoop-bucket && scoop install cutver` |
| macOS / Linux (Homebrew) | `brew install cutver/tap/cutver` |
| Rust (Cargo) | `cargo install cutver --features plugins` |
| Containers | `docker pull ghcr.io/cutver/cutver:latest` (`:plugins` is the same image) |

Generate a starter `cutver.toml`, verify manifest health, and inspect the next release plan:

```bash
cutver config init
cutver doctor
cutver release plan
```

Expected result: `cutver config init` creates `cutver.toml` from detected manifests, `cutver doctor` exits `0` when versions agree, and `cutver release plan` prints the deduced next version. `doctor` and `release plan` are read-only; remove `cutver.toml` to undo `config init`.

```toml
[workspace]
release_units = "independent"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[[manifest]]
path = "packages/web/package.json"
kind = "node-package"
package = "web"

[preflight]
tests = "cargo test"
```

## Two-phase release

Cut the release commit first, inspect the rendered changelog, then tag and publish with reviewed notes:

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

Without `--defer-publish`, both phases run in one command; `--dry-run` simulates without writing. To update notes on an existing tag without rewriting Git history or attestations:

```bash
cutver release notes-sync --tag v1.3.0 --notes-file .github/releases/v1.3.0.md
```

## Plugins

The core implements every stage; five stages are typed plugin slots over one versioned JSON envelope (`PROTOCOL_VERSION = "1"`):

| Slot | What the plugin decides |
| :--- | :--- |
| `manifest.v1` | Read, write, and query dependencies/lockfiles for custom manifest formats. |
| `lifecycle.v1` | Run across 12 events (`on_pre_bump` through `on_post_release`, `on_pre_publish`, `on_pre_promote`, `on_rollback`, `on_publish_failed`). |
| `changelog.v1` | Render release notes deterministically without network access. |
| `versioning.v1` | Compute the next version with a custom scheme such as CalVer. |
| `forge.v1` | Run idempotent `upsert_release`, `sync_notes`, and `upload_asset` calls against a forge. |

Plugins run as capability-sandboxed WASM modules (`runtime = "wasm"`) or timeout-bounded child processes (`runtime = "process"`), with SHA-256 verification on install and every load. Export the Draft 2020-12 JSON Schema for polyglot authors or discover all 8 official plugins dynamically from `cutver/registry`:

```bash
cutver plugin schema > cutver-plugin-contract.schema.json
cutver plugin search
```

Official plugins in [`cutver/registry`](https://github.com/cutver/registry): `github-publish`, `gitlab-publish`, `gitea-publish`, `webhook-notify`, `helm-chart`, `calver`, `keepachangelog`, and `github-releases`.

## Planned work

Proposals deferred past `v2.4.0` live under `docs/adr/` and GitHub issues:

- Pluggable `doctor` and preflight checks (`check.v1`): [ADR-0015](docs/adr/0015-check-v1-capability-for-pluggable-doctor-and-preflight-guards.md)
- Typed registry publishers (`publish.v1`): [ADR-0016](docs/adr/0016-publish-v1-capability-for-typed-registry-publishers.md)
- Transactional `doctor --fix` remediation: [ADR-0018](docs/adr/0018-transactional-doctor-fix-remediation.md)
- Move root CLI crate into `crates/cutver-cli`: [#555](https://github.com/cutver/cutver/issues/555)

## Documentation

| Area | Guides & References |
| :--- | :--- |
| Start here | [Getting Started](docs/guides/getting-started.md) · [Installation](docs/guides/installation.md) · [Visual Tour](docs/guides/visual-tour.md) · [FAQ](docs/guides/faq.md) |
| Configuration & CLI | [cutver.toml Reference](docs/reference/configuration.md) · [Manifests](docs/reference/manifests.md) · [CLI & Exit Codes](docs/reference/cli.md) · [Machine Contract](docs/internals/machine-contract.md) |
| Release safety & CI | [Gates](docs/guides/gates.md) · [GitHub Actions](docs/integrations/github-actions.md) · [Release PR Workflow](docs/integrations/release-pr-workflow.md) · [Production Workflow](docs/integrations/production-release-workflow.md) · [Containers](docs/integrations/containers.md) |
| MCP & Agents | [MCP Server](docs/integrations/mcp.md) · [MCP Tools](docs/reference/mcp-tools.md) · [AI Coding Skills](docs/integrations/agent-skills.md) |
| Monorepos & Plugins | [Monorepos](docs/guides/monorepos.md) · [Plugin Overview](docs/guides/plugin-overview.md) · [Capabilities](docs/guides/plugin-capabilities.md) · [Authoring](docs/guides/plugin-authoring.md) · [Process Runtime](docs/guides/plugin-process-runtime.md) |
| Internals & Policy | [Architecture](docs/internals/design.md) · [Pipeline & Atomicity](docs/internals/pipeline.md) · [Release Resume](docs/internals/release-resume.md) · [Versioning Policy](docs/reference/versioning-policy.md) |
| Contributing | [Contributing](CONTRIBUTING.md) · [Governance](https://github.com/cutver/.github/blob/main/GOVERNANCE.md) · [Local Gate](docs/internals/local-gate.md) · [Insignia](docs/reference/insignia.md) · [Accessibility](docs/accessibility.md) |

## Security and license

Cutver has no built-in telemetry; network traffic happens only during git pushes, plugin installs or searches, or configured hooks and publish commands. Configured `[hooks]` and `[publish]` commands run in your shell; native `runtime = "process"` plugins start from `env_clear()` plus a minimal system baseline and only the keys declared in `permissions.env`. Report vulnerabilities privately via [SECURITY.md](SECURITY.md).

MIT © [Cutver Authors](https://github.com/cutver/cutver) & [Row0902](https://github.com/Row0902)
