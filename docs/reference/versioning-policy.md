# Ecosystem Versioning Policy

Every versioned tool in the Cutver ecosystem follows Semantic Versioning 2.0.0 with explicit compatibility boundaries per artifact class. Use this page to decide whether a change requires a `MAJOR`, `MINOR`, or `PATCH` release, how prereleases behave, and what order cross-repository releases must follow.

## Ecosystem versioning map

| Tool / artifact | Manifest & tag format | Schedule | Compatibility boundary |
| :--- | :--- | :--- | :--- |
| `cutver` CLI | `Cargo.toml`, `vX.Y.Z` | Primary release | CLI commands, flags, exit codes, `cutver.toml`, and `schemaVersion` JSON envelopes |
| `cutver-core` | `crates/cutver-core/Cargo.toml` | Independent `0.x` (ADR-0007) | Public Rust API pinned in `crates/cutver-core/api-signatures.txt` |
| `cutver-pdk` | `crates/cutver-pdk/Cargo.toml` | Independent `0.x` | Wire envelope (`PROTOCOL_VERSION = "1"`) and capability DTO types |
| `cutver-mcp` | `crates/cutver-mcp/Cargo.toml` | Independent `0.x` (shipped in `cutver` archives and images) | MCP tool surface, schemas, protocol revisions, and elicitation contract |
| GitHub Actions (`setup`, `release`, `release-pr`) | `package.json`, `vX.Y.Z` + moving `vX` | Independent | Action inputs, outputs, defaults, runner/Node baseline, and minimum `cutver` major |
| Official plugins (`cutver/plugins`) | `<plugin>-vX.Y.Z` | Independent per plugin | Plugin config keys, declared capability/operation set, and emitted DTO fields |
| Agent skills (`cutver/skills`) | `package.json`, `vX.Y.Z` | Independent rolling Release PR | Skill directory names, `SKILL.md` frontmatter schema, and documented command contracts |
| Continuous channels (`registry`, `homebrew-tap`, `scoop-bucket`, `cutver.dev`, `sandbox`) | No independent SemVer | Continuous / upstream mirror | Mirror upstream versions or version internal JSON schemas where consumers parse them |

## When to bump `MAJOR`, `MINOR`, or `PATCH`

For `1.0+` artifacts, bump the highest segment triggered by any change in the release.

| Artifact | `MAJOR` (`X.0.0`) | `MINOR` (`x.Y.0`) | `PATCH` (`x.y.Z`) |
| :--- | :--- | :--- | :--- |
| `cutver` CLI | Removing or renaming a subcommand, flag, or exit-code meaning; removing, renaming, re-typing, or reordering `--json` fields (requires a `schemaVersion` bump); removing deprecated `cutver.toml` keys; bumping plugin `PROTOCOL_VERSION`; incompatible changes to default Git, tag, or publish behavior | New subcommands, flags, or manifest kinds; additive `--json` fields appended inside `schemaVersion: 1`; new backward-compatible `cutver.toml` keys; new deprecation warnings (old spelling keeps working); new ADR-ratified plugin capabilities | Bug fixes restoring documented behavior, security fixes, dependency updates, footprint or speed improvements, clearer error text preserving `code` and `exitCode`, internal refactors |
| `cutver-core` & `cutver-pdk` | Removing or incompatibly changing public items pinned in `api-signatures.txt` or wire DTO contracts; breaking MSRV bump | Additive public API items, enum variants or DTO fields that preserve callers and decoders | Internal bug fixes, security patches, dependency updates, documentation fixes |
| `cutver-mcp` | Removing or renaming an MCP tool, tightening required inputs, dropping a supported MCP protocol revision, or weakening the fail-closed elicitation contract | New MCP tools or resources, optional tool inputs, supporting a newer MCP protocol revision while keeping prior ones | Bug fixes, SDK patch updates, error-message polish preserving envelopes and protocol error codes |
| GitHub Actions (`setup`, `release`, `release-pr`) | Removing or renaming inputs or outputs, incompatible default behavior, raising required runner/Node or minimum `cutver` major (starts a new moving tag `v(X+1)`) | New optional inputs or outputs, compatible workflow or forge capabilities (advances existing `vX`) | Bug fixes, dependency updates, internal refactors, documentation inside the action package |
| Official plugins (`cutver/plugins`) | Removing or renaming plugin config keys, required permissions, or output fields; moving to a new `PROTOCOL_VERSION` | New optional config keys, additive output fields, new compatible operations | Bug fixes, security patches, clearer diagnostics, performance improvements |
| Agent skills (`cutver/skills`) | Removing or renaming a skill directory, or breaking `SKILL.md` frontmatter schema | Adding new skills or new optional workflow sections | Updating command examples, fixing typos, tightening accuracy without breaking triggers or paths |

## Pre-1.0, prereleases, and deprecations

- **Pre-1.0 crates and plugins (`0.y.z`)**: Follow Cargo SemVer. Breaking changes bump the minor segment (`0.Y.0`). Compatible features and bug fixes bump the patch segment (`0.y.Z`).
- **Prereleases**: Use `--channel alpha`, `--channel beta`, or `--channel rc` (ADR-0005 and ADR-0012). Prereleases never advance moving stable `@vN` tags or stable Homebrew/Scoop formulas.
- **Two-release deprecation window**: Under the surface compatibility policy in `CONTRACT.md` Pillar VII.2, a surface is never removed in the release that deprecates or renames it. Announce and warn in `vX.Y.0` (CLI `warning:` on stderr plus `doctor --json`). Removal ships no earlier than `v(X+1).0.0`.
- **Exception for `PROTOCOL_VERSION`**: As documented in [Plugin compatibility](plugin-compatibility.md), the host currently accepts one `PROTOCOL_VERSION` value at a time. Treat any `PROTOCOL_VERSION` bump as an immediate breaking major change until a dual-reader release exists.

## Conventional Commits to bump mapping

`cutver release bump auto` derives the next version directly from Conventional Commits:

| Commit header / footer | Deduced bump | Release notes requirement |
| :--- | :--- | :--- |
| `feat!:`, `fix!:`, or `BREAKING CHANGE:` | `MAJOR` (`0.Y.0` pre-1.0) | Must cite `#<pr>` or 7-char short SHA in `.github/releases/<tag>.md` |
| `feat:` | `MINOR` (`0.y.Z` pre-1.0) | Included in release changelog |
| `fix:`, `perf:`, `refactor:` | `PATCH` | Included in release changelog |
| `docs:`, `test:`, `ci:`, `build:`, `chore:`, `style:` | None by itself | Catalog-only repos (such as `cutver/skills`) may cut a release explicitly when shipping updated skill content |

A commit that mislabels its type produces a misleading version number. Breaking changes must follow the release notes floor enforced by `cutver doctor --check-notes`.

## Cross-repository release order

Publish downstream dependencies before anything that pins or wraps them:

1. `cutver-pdk` (only when wire DTOs or capabilities changed)
2. `cutver-core` (only when engine API changed; must be on crates.io before `cutver` depends on it)
3. `cutver` (packages `cutver-mcp`, archives, OCI image, and updates `cutver/homebrew-tap` and `cutver/scoop-bucket`)
4. `cutver/plugins` and `cutver/registry` (when plugins target new capabilities or ship fixes)
5. `cutver/setup`, `cutver/release`, and `cutver/release-pr` (when consuming new CLI contracts or shipping action fixes)
6. `cutver/skills` (when documentation or agent workflows reflect shipped behavior)

## Related documentation

- [Plugin compatibility](plugin-compatibility.md): wire envelope guarantees and `PROTOCOL_VERSION` rules.
- [Machine contract](../internals/machine-contract.md): `schemaVersion` envelopes, exit codes, and field-order guarantees.
- [Architectural and quality contract](../../CONTRACT.md): Pillars IV.2, VII.2, and VII.3 compatibility laws.
- [Contributing guide](../../CONTRIBUTING.md): commit grammar, engine-first publishing, and release notes rules.
