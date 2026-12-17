# Release PR Workflow (`cutver/release-pr`)

Open and update one rolling Release PR on every push to `main`, let reviewers inspect manifest diffs
or edit release notes in place, and publish the release automatically when the PR merges — with zero
forge code inside `cutver` ([ADR-0011](../adr/0011-drive-release-prs-through-an-adapter-over-the-two-phase-contract.md)).

[`cutver/release-pr`](https://github.com/cutver/release-pr) is a zero-dependency Node 24 GitHub Action
that drives the installed `cutver` CLI over its `schemaVersion: 1` `--json` contract.

---

## Quick Path

Add `.github/workflows/release-pr.yml` to your repository:

```yaml
name: Release PR

on:
  push:
    branches: [main]

permissions:
  contents: write
  pull-requests: write

jobs:
  release-pr:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0

      - uses: cutver/setup@v1
        with:
          plugins: true

      - uses: cutver/release-pr@v1
        with:
          token: ${{ secrets.GITHUB_TOKEN }}
```

> **Downstream workflows:** Pushes and tags created with the default `GITHUB_TOKEN` do not trigger
> other GitHub Actions workflows. Pass a GitHub App installation token in `token` (and to
> `actions/checkout`) when pushing the Release PR branch must run CI checks or pushing the tag must
> trigger downstream release workflows.

---

## How the Two Phases Run

Every push to `main` enters `mode: auto`, which inspects the pushed commit before choosing a phase:

| Phase | Trigger | What `cutver/release-pr` executes |
| :--- | :--- | :--- |
| **Phase A (`prepare`)** | Ordinary push to `main` | Runs `cutver release plan auto --json`. Exits `noop` if `HEAD` has no commits past the current tag. Otherwise seeds or preserves `.github/releases/<tag>.md`, runs `cutver release bump auto --defer-publish --no-push --json`, pushes one rolling branch (`cutver/release-<base>`), and opens or updates a single Release PR. |
| **Phase B (`publish`)** | Merged Release PR commit on `main` | Detects the merged Release PR by its metadata marker (or rolling branch + label), resolves the notes file path, and runs `cutver release publish --tag <TAG> --commit <MERGE_SHA> --notes-file <PATH> --json`. |

Rehearse the exact underlying CLI sequence locally against any repository with a `cutver.toml`:

```bash
cutver release plan auto --json
cutver release bump auto --defer-publish --no-push --json
cutver release publish --tag v1.3.0 --commit HEAD --notes-file .github/releases/v1.3.0.md --json
```

Passing `--no-push` without `--defer-publish` fails closed: `cutver` refuses to create a local-only
release tag silently.

---

## Release PR vs. Direct `workflow_dispatch`

Choose the Release PR workflow or the direct [Production Release Workflow](production-release-workflow.md)
based on your branch policy and release cadence:

| Dimension | `cutver/release-pr` | Direct `workflow_dispatch` |
| :--- | :--- | :--- |
| **Branch protection on `main`** | No bot push bypass needed for the bump commit; maintainers merge the PR normally. | Requires a bot token allowed to push the release commit directly to `main`. |
| **Release notes & review** | Edit `.github/releases/<tag>.md` or commit `NO-BREAKING-CHANGE:` directly on the rolling PR branch. | Prepare notes or compatibility trailers in a separate PR before dispatching. |
| **Escalating bumps** | One rolling branch (`cutver/release-<base>`) keeps the same PR URL and discussion if `patch` escalates to `minor` or `major`. | Each dispatch cuts one explicit or auto-deduced version immediately. |
| **Pre-tag artifact gates** | Run CI checks on the PR and enforce `[gates]` on the merge commit before Phase B publishes. | Run build, signing, and smoke jobs between `release bump --defer-publish` and `release publish`. |
| **Closing phase guarantees** | Runs `cutver release publish` verbatim — `[gates]`, `[needs.publish]`, attestations, and `--resume` apply unchanged. | Identical: runs `cutver release publish` verbatim. |

---

## Key Inputs and Outputs

| Input | Default | Purpose |
| :--- | :--- | :--- |
| `mode` | `auto` | `auto` (detect merged PR -> publish, else prepare), `prepare`, or `publish`. |
| `base-branch` | `GITHUB_REF_NAME` | Target release branch (e.g. `main`). |
| `channel` | `""` | Optional prerelease channel (`alpha`, `beta`, `rc`, `stable`); branches as `cutver/release-<base>-<channel>`. |
| `bump` | `auto` | SemVer level passed to `release plan` and `release bump` (`auto`, `patch`, `minor`, `major`). |
| `seed-release-notes` | `true` | Seed `.github/releases/<tag>.md` from `plan.notes` when `[release_notes]` is configured without clobbering human edits. |
| `skip-preflight` | `""` | Comma-separated `[preflight]` step names forwarded as `--skip-preflight` during Phase A. |
| `require-gate` | `""` | Comma-separated `[gates]` names forwarded as `--require-gate` during Phase B. |
| `dry-run` | `false` | Simulate Phase A or Phase B without pushing branches, creating PRs, or tagging. |

Outputs exported for downstream steps: `phase` (`prepare`, `publish`, or `noop`), `pr-number`,
`pr-url`, `pr-branch`, `released`, `version`, `tag`, and `commit`.

---

## Notes, Compatibility, and Safety Guarantees

- **Human edits survive updates:** When new commits land on `main` while a Release PR is open, Phase A
  restores any human-edited `.github/releases/<tag>.md` from the existing rolling branch before running
  `release bump --defer-publish --no-push`.
- **Zero CLI bypass for compatibility gates:** Minor and major bumps still require explicit
  `NO-BREAKING-CHANGE:` or `BREAKING CHANGE:` trailers when configured; Phase A surfaces any blocker in
  the PR or fails closed instead of weakening the rule.
- **No stdin notes in `--json` mode:** Because `cutver release publish --json` forbids `--notes-file -`
  to protect protocol stdio, Phase B always passes the committed `.github/releases/<tag>.md` path or a
  temporary file outside the repository.
- **Omit `[skip ci]` from `[git] commit_message`:** Do not include `[skip ci]` in `cutver.toml`'s
  `[git] commit_message` when using `cutver/release-pr`. GitHub copies commit subjects into squash-merge
  bodies, which stops `on: push` from firing Phase B automatically on merge.
- **Interrupted publishes recover cleanly:** If Phase B fails mid-publish after creating the tag, re-run
  `cutver release publish --resume` as documented in [Release Resume](../internals/release-resume.md).

---

## Related Documentation

- [GitHub Actions Integration Guide](github-actions.md): installing `cutver` with `cutver/setup@v1` and push-triggered workflows.
- [Production Release Workflow](production-release-workflow.md): direct `workflow_dispatch` release pipeline with a GitHub App token.
- [Machine Contract](../internals/machine-contract.md): the `schemaVersion: 1` `--json` payloads `cutver/release-pr` consumes.
- [Release Resume](../internals/release-resume.md): recovering interrupted closing-phase publishes.
- [ADR-0011](../adr/0011-drive-release-prs-through-an-adapter-over-the-two-phase-contract.md): design constraints and rejected alternatives.
