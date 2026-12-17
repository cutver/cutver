<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cutver-mark-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/cutver-mark-light.svg">
  <img alt="Cutver logo: a geometric C monogram combined with an emerald green verified release checkmark, separated by an atomic 45-degree cut" src="assets/cutver-mark-dark.svg" width="84" height="84" />
</picture>

# cutver

A release engine for repositories where the version lives in more than one file. One `cutver.toml` bumps
every declared manifest, runs preflights and hooks, writes the changelog, commits, tags and publishes — in
any language. **Split the cut from publication** with `cutver release bump --defer-publish`, enforce CI gates
and credentials before the first irreversible write, resume interrupted publishes with `--resume`, or drive
releases through a versioned `--json` contract.

[![CI](https://github.com/cutver/cutver/actions/workflows/ci.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/ci.yml)
[![Release](https://github.com/cutver/cutver/actions/workflows/release.yml/badge.svg)](https://github.com/cutver/cutver/actions/workflows/release.yml)
[![GitHub Release](https://img.shields.io/github/v/release/cutver/cutver?logo=github&color=blue&style=flat-square)](https://github.com/cutver/cutver/releases)
[![released with: cutver](https://img.shields.io/badge/released%20with-cutver-0969da?style=flat-square&logo=git&logoColor=white)](https://github.com/cutver/cutver)
[![Cosign Signed](https://img.shields.io/badge/cosign-signed_binaries-blue?style=flat-square&logo=sigstore)](https://github.com/cutver/cutver/releases)
[![Crates.io](https://img.shields.io/crates/v/cutver.svg?logo=rust&color=orange&style=flat-square)](https://crates.io/crates/cutver)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg?style=flat-square)](LICENSE)

<p align="center">
  <a href="#quickstart">Quickstart</a> •
  <a href="#the-two-phase-release">Two-phase release</a> •
  <a href="#why-cutver-is-built-this-way">Why cutver</a> •
  <a href="#plugins">Plugins</a> •
  <a href="#documentation">Docs</a>
</p>

<p align="center"><sub><a href="https://github.com/user-attachments/assets/5567bfea-a752-4ced-96ee-7fd793ce2562">57-second film</a> of four release commands and a dry run • <a href="docs/accessibility.md">transcript and audio description</a></sub></p>

</div>

## Quickstart

Package managers and containers ship the plugin-enabled build (`cutver-plugins-<version>-<slug>`); from
source, `cargo install cutver` builds lean and `--features plugins` enables WebAssembly plugins.

| Platform | Install |
| :--- | :--- |
| Windows (winget) | `winget install cutver.cutver` |
| Windows (Scoop) | `scoop install cutver` |
| macOS / Linux (Homebrew) | `brew install Row0902/tap/cutver` |
| Rust (Cargo) | `cargo install cutver --features plugins` |
| Containers | `docker pull ghcr.io/cutver/cutver:latest` (`:plugins` is the same image) |

Scaffold `cutver.toml`, check manifest health, and inspect the next release without touching disk:

```bash
cutver config init
cutver doctor
cutver release plan
```

A minimal `cutver.toml` synchronizing two manifests with a preflight check:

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

## The two-phase release

One command cuts the release commit and a second publishes it, leaving the gap for changelog review, artifact smoke tests, or rewritten notes:

```bash
cutver release plan                       # read-only plan; writes, commits and pushes nothing
cutver release bump auto --defer-publish  # preflights, manifests, changelog, release commit — no tag
git show HEAD:CHANGELOG.md                # the notes cutver rendered, to review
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

Without `--defer-publish`, the same steps run in one process; `--dry-run` simulates without writing. See [Pipeline Execution & Atomic Guarantees](docs/internals/pipeline.md).

## Why cutver is built this way

| Capability | How cutver handles it |
| :--- | :--- |
| **Two-phase release** | `--defer-publish` stops after the release commit; `release publish` tags and ships after CI smoke tests or note edits. |
| **Fail before writing** | `[needs.<phase>]`, `[gates]`, and `[release_notes]` refuse missing credentials, unattested CI gates, or missing notes before mutating. |
| **Recoverable publish** | Each `[publish]` command is attested on success so `release publish --resume --commit <SHA>` continues without re-tagging. |
| **Machine contract** | `--json` and `--report` emit `schemaVersion: 1` payloads, structured stderr errors, and exit codes `0` (ok), `1` (error), `2` (drift). |
| **Prerelease & library core** | `--channel alpha\|beta\|rc\|stable` promotes along one SemVer ladder; `cutver-core` exposes the engine as a Rust crate. |

## Plugins

The core implements every stage; four stages are also typed plugin slots:

| Slot | What the plugin decides |
| :--- | :--- |
| `manifest.v1` | Read and write a manifest format the core does not know. |
| `lifecycle.v1` | Run on `on_pre_bump`, `on_post_bump` or `on_post_release`. |
| `changelog.v1` | Render the release notes. |
| `versioning.v1` | Decide the next version from your commits. |

Plugins run as capability-sandboxed WASM modules (`runtime = "wasm"`) or timeout-bounded processes (`runtime = "process"`) over one versioned JSON envelope, with digest verification on install (`cutver plugin add`) and every load. See [Plugin Overview](docs/guides/plugin-overview.md), [Writing a Plugin](docs/guides/plugin-authoring.md), and [Plugin Reference](docs/reference/plugins.md).

## Documentation

| Area | Guides & References |
| :--- | :--- |
| **Start here** | [Getting Started](docs/guides/getting-started.md) · [Installation](docs/guides/installation.md) · [Visual Tour](docs/guides/visual-tour.md) · [FAQ](docs/guides/faq.md) |
| **Configuration & CLI** | [cutver.toml Reference](docs/reference/configuration.md) · [Manifests](docs/reference/manifests.md) · [CLI & Exit Codes](docs/reference/cli.md) · [Machine Contract](docs/internals/machine-contract.md) |
| **Release safety & CI** | [GitHub Actions](docs/integrations/github-actions.md) · [Release PR Workflow](docs/integrations/release-pr-workflow.md) · [Production Workflow](docs/integrations/production-release-workflow.md) · [Containers](docs/integrations/containers.md) · [MCP Server](docs/integrations/mcp.md) · [AI Coding Skills](docs/integrations/agent-skills.md) |
| **Monorepos & Plugins** | [Monorepos](docs/guides/monorepos.md) · [Plugin Overview](docs/guides/plugin-overview.md) · [Process Runtime](docs/guides/plugin-process-runtime.md) · [Reference Plugin](docs/guides/plugin-github-publish.md) |
| **Internals** | [Architecture](docs/internals/design.md) · [Pipeline & Atomicity](docs/internals/pipeline.md) · [Release Resume](docs/internals/release-resume.md) · [Engine API Snapshot](docs/internals/engine-api-snapshot.md) |
| **Contributing** | [Contributing Guide](CONTRIBUTING.md) · [Local Gate](docs/internals/local-gate.md) · [Insignia](docs/reference/insignia.md) · [Accessibility](docs/accessibility.md) |

## License

MIT © [Cutver Authors](https://github.com/cutver/cutver) & [Row0902](https://github.com/Row0902)
