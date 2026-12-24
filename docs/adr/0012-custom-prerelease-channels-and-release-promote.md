# ADR-0012: Custom prerelease channels and `cutver release promote`

**Status**: accepted
**Date**: 2026-12-23
**Owner**: repository maintainer
**Updates**: [ADR-0005](0005-prerelease-channel-supersedes-0004.md)

## Context

[ADR-0005](0005-prerelease-channel-supersedes-0004.md) named the prerelease ladder a channel and closed
it at four values (`alpha`, `beta`, `rc`, `stable`) without a dedicated promotion verb. Two gaps showed up
in practice:

1. Teams follow different prerelease names (`dev`, `canary`, `preview`, `nightly`, `next`). A closed enum
   turns every naming convention into a breaking API edit across `cutver-core`, the CLI, and `cutver-mcp`.
2. `next_on_channel` did not enforce SemVer 2.0 forward precedence (`next > current`), so moving from
   `1.2.0-rc.1` to `alpha` silently produced `1.2.0-alpha.1`, a downgrade for Cargo, npm, and SemVer.
   Likewise, promoting a stable version via `release bump --channel stable` became a silent no-op instead
   of telling an operator there was no prerelease to promote.

## Decision

1. **Validated `Channel` type (`Channel::Stable | Channel::Prerelease(ChannelName)`).**
   `ChannelName` accepts any lowercase ASCII SemVer 2.0 prerelease identifier (`a-z`, `0-9`, `-`), starting
   and ending with an alphanumeric character and containing at least one letter. `"stable"` is reserved for
   `Channel::Stable`. Empty strings, dots, uppercase letters, and purely numeric strings are rejected at
   the parse boundary (`FromStr`).
2. **Forward-only SemVer monotonicity (`next > current`).**
   `semver_bump::promote` compares the candidate against the current version using
   `Version::cmp_precedence`. Any candidate that is not strictly greater fails closed with
   `PromotionError::Downgrade`, both in `release promote` and in `release bump --channel` when the
   workspace is already on a prerelease.
3. **Explicit `cutver release promote [CHANNEL]` verb.**
   Defaults to `stable`, refuses already-stable versions (`PromotionError::AlreadyStable`) with
   `error.code == "promote"`, and reuses the existing release pipeline (`--dry-run`, `--skip-preflight`,
   `--defer-publish`, `--no-push`, `--json`, `--report`). `cutver release bump --channel` keeps working
   for compatibility and for cutting new prereleases from stable versions.
4. **MCP parity.**
   `cutver-mcp` accepts arbitrary valid channel strings on `release_plan` and `release_bump` and exposes
   `release_promote` as an elicited mutating tool (20 tools total).

## SemVer lexicographic caveat

SemVer 2.0 compares prerelease identifiers lexicographically (`alpha < beta < canary < dev < preview < rc`).
Because `promote` enforces `next > current`, promoting `1.2.0-dev.1` to `alpha` or `beta` is rejected
rather than silently downgrading. Operators using `dev` or `canary` promote forward to a channel that
sorts after it (such as `rc`) or directly to `stable`, or cut a higher base version with `release bump`.

## Consequences

- Easier: any team's prerelease naming convention works without modifying Cutver.
- Safer: accidental downgrades and promoting an already-stable version fail closed before touching files or Git.
- Breaking in `cutver-core` only: `Channel` changed from a 4-variant unit enum to `Stable | Prerelease(ChannelName)`, bumping `cutver-core` to `0.8.0` and refreshing `api-signatures.txt`. CLI 2.x flags (`--channel alpha|beta|rc|stable`) remain compatible.
- Stable-only surfaces (floating major tag, `latest` container tag, Homebrew, Scoop) stay unchanged from ADR-0005.
