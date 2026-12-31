# CLI Reference: The Noun Groups

Since 2.0.0 the first level of the command line is a noun — the domain acted on — and the second level is
the verb, so a command reads as what it touches followed by what it does (ADR-0008). This page documents
the three groups the move created. The flags below are the flags the verbs always had: the tree moved, the
surface did not.

The longer prose for each release verb — the channel ladder, the release report, the no-op rule — stays
[next to the verb it describes](cli.md#cutver-release-bump), and none of it changed here. `cutver repo open` is the
third group: reaching outside the workspace is one verb today, so it is documented with its flags on the
[diagnostics page](cli-tools.md#cutver-repo), next to the other commands that read or reach.

### `cutver release`

The five verbs that cut, promote, publish, or synchronize a release, in lifecycle order.

```text
cutver release bump [LEVEL] [OPTIONS]
cutver release promote [CHANNEL] [OPTIONS]
cutver release plan [LEVEL] [OPTIONS]
cutver release publish --tag <TAG> [OPTIONS]
cutver release notes-sync --tag <TAG> [OPTIONS]
cutver release status [--json]
cutver release commits [--from <REF>] [--to <REF>] [--json]
cutver release rollback [--tag <TAG>] [--dry-run] [--json]
cutver release apply [LEVEL] --digest <SHA256> [--channel <CHANNEL>] [--dry-run] [--json]
cutver release verify [--json]
```

#### `release bump`

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--channel <CHANNEL>` | Publishes on `stable` or any valid lowercase SemVer prerelease identifier (`alpha`, `beta`, `rc`, `dev`, `canary`, `preview`, ...). |
| | `--dry-run` | Simulates the release without writing to disk, committing, or pushing tags. |
| `-fr`, `--fr` | `--first-release` | Cuts an initial release tag without incrementing the manifest version. |
| | `--skip-preflight <STEP>` | Bypasses one or more named preflight checks (can be repeated). |
| | `--defer-publish` | Creates the release commit and pushes the branch, then stops: `release publish` does the rest. |
| | `--no-push` | Requires `--defer-publish`. Stops after the local release commit without pushing the branch. |
| | `--json` | Prints the release result as one JSON object on stdout. |
| | `--report <PATH>` | Writes that same object to this file, atomically, and nothing else. |
| | `--package <NAME>` | Releases one package in a workspace with `[workspace] release_units = "independent"`. |

#### `release promote`

Promotes an existing prerelease forward to `[CHANNEL]` (default: `stable`, or any valid lowercase SemVer
identifier). Fails closed when the current version is already stable or when the target would downgrade
precedence in SemVer 2.0 order ([ADR-0012](../adr/0012-custom-prerelease-channels-and-release-promote.md)).

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--dry-run` | Simulates the promotion without writing to disk, committing, or pushing tags. |
| | `--skip-preflight <STEP>` | Bypasses one or more named preflight checks (can be repeated). |
| | `--defer-publish` | Creates the promotion commit and pushes the branch, then stops for `release publish`. |
| | `--no-push` | Requires `--defer-publish`. Stops after the local promotion commit without pushing the branch. |
| | `--json` | Prints the promotion result as one JSON object on stdout. |
| | `--report <PATH>` | Writes that same object to this file, atomically, and nothing else. |
| | `--package <NAME>` | Promotes one package in a workspace with `[workspace] release_units = "independent"`. |

#### `release plan`

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--channel <CHANNEL>` | Reports the version the run would cut on `stable` or any valid lowercase SemVer prerelease channel. |
| | `--json` | Prints the plan as one JSON object on stdout instead of the plan tree. |
| `-fr`, `--fr` | `--first-release` | Plans the initial release: the tag carries the version the manifests already declare. |
| | `--skip-preflight <STEP>` | Marks a named preflight step as skipped; a plan never runs one (can be repeated). |
| | `--package <NAME>` | Plans one package in a workspace with `[workspace] release_units = "independent"`. |

#### `release publish`

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--tag <TAG>` | Release tag to publish; it must equal the version the manifests declare at `HEAD`. |
| | `--commit <SHA>` | The release commit the caller verified. When given it must be `HEAD`. |
| | `--notes-file <PATH>` | Release notes for the `on_post_release` plugins; `-` reads standard input. |
| | `--require-gate <NAME>` | Refuses to publish unless this gate has an attestation for the commit (can be repeated). |
| | `--dry-run` | Validates and prints the plan without creating a tag, pushing anything or running a command. |
| | `--resume` | Continues a release an earlier run left unfinished, driven by repository evidence. Requires `--commit`. |
| | `--json` | Prints what the run published as one JSON object on stdout instead of the plan tree. |
| | `--package <NAME>` | Publishes one package in a workspace with `[workspace] release_units = "independent"`. |

#### `release notes-sync`

Synchronizes published release notes for an existing tag through a `forge.v1` plugin without rewriting
Git history, moving tags, or modifying attestations ([ADR-0014](../adr/0014-forge-v1-capability-for-forge-release-operations.md)).

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--tag <TAG>` | Existing release tag whose published notes should be synchronized. |
| | `--notes-file <PATH>` | Notes file to send (defaults to `[release_notes] path_for(tag)` when declared; `-` reads stdin). |
| | `--plugin <NAME>` | Explicit `forge.v1` plugin name when more than one declares `forge.v1`. |
| | `--dry-run` | Validates notes and previews the plugin dispatch without mutating the remote release. |
| | `--json` | Prints the sync result as one JSON object on stdout instead of human text. |

#### `release status`, `commits`, and `rollback`

- `release status [--json]`: reports primary version, branch, clean state, latest tag, commit count since tag, and required gates.
- `release commits [--from <REF>] [--to <REF>] [--json]`: lists structured Conventional Commits in `<from>..<to>` (defaults to latest tag to `HEAD`).
- `release rollback [--tag <TAG>] [--dry-run] [--json]`: local-only rollback refusing dirty trees, pushed commits, or tags already on `origin`.
- `release apply [LEVEL] --digest <SHA256> [--channel <CHANNEL>] [--dry-run] [--json]`: executes a release plan strictly bound to its SHA-256 `PlanDigest` and `HEAD`.
- `release verify [--json]`: checks manifest drift, clean tree, and required gate attestations.

```bash
cutver release plan --json
cutver release bump minor --defer-publish
cutver release publish --tag v1.3.0 --commit "$(git rev-parse HEAD)" --resume
```

### `cutver config`

Configuration is written by one verb today, and the group is where the next one goes.

```text
cutver config init [OPTIONS]
cutver config init --update [OPTIONS]
cutver config show [--json]
cutver config validate [--json]
cutver config schema [--json]
cutver config migrate [--dry-run] [--json]
cutver config completions <SHELL>
```

`config show` prints the resolved configuration summary; `config validate` verifies syntax, unknown keys, and manifest declarations; `config schema` prints the canonical Draft 2020-12 machine-contract JSON Schema; `config migrate` reports deprecated keys (`--dry-run`, `--json`); `config completions` emits shell completions (`bash`, `zsh`, `fish`, `powershell`).

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| `-u` | `--update` | Appends newly discovered package manifests to `cutver.toml` without overwriting settings. |
| `-f` | `--force` | Overwrites `cutver.toml` and the default template if they already exist. |
| `-p <DIR>` | `--path <DIR>` | Target directory to inspect and initialize (default: current directory); it takes priority over `--root`. |
| `-nt` | `--no-template` | Skips scaffolding `.github/templates/cutver/RELEASE.md`. |
| | `--dry-run` | Prints the plan and writes nothing: the manifests it found, and the files it would write. |
| | `--json` | Prints the manifests, the primary source of truth and the files it wrote as one object on stdout. |

```bash
cutver config init
cutver config init --update --json
```

### `cutver gate attest`

Records one gate's verdict for one commit, into `[gates] dir` (default `.cutver/attestations`). It is the
fourth action of `cutver gate` and the one `release publish --require-gate` reads; its flags are listed
with the rest of the group in the [gate section](cli.md#cutver-gate).

## Deprecated spellings

Every verb this release moved stays reachable under its 1.x name until 3.0.0. A deprecated spelling prints
one `warning:` line on stderr naming its replacement, before the command runs — stdout is untouched, so a
`--json` payload is still one parseable object. No subcommand answers to the old name any more: argv
normalization is the only thing that still knows it, which is why one shim can retire all six.

| Deprecated | Canonical | Removed in |
| :--- | :--- | :--- |
| `cutver bump <level>` | `cutver release bump <level>` | 3.0.0 |
| `cutver plan` | `cutver release plan` | 3.0.0 |
| `cutver publish --tag <TAG>` | `cutver release publish --tag <TAG>` | 3.0.0 |
| `cutver init` | `cutver config init` | 3.0.0 |
| `cutver open` | `cutver repo open` | 3.0.0 |
| `cutver attest <GATE>` | `cutver gate attest <GATE>` | 3.0.0 |

The rewrite happens in argv normalization, before the parser runs, and it reads the command position
only: a flag *value* that happens to spell an old verb — `--config bump`, a gate named `open` — is left
alone, and nothing after a `--` separator is rewritten.

## Related Documentation

- [CLI Command Reference](cli.md): exit codes, the release verbs in full, and the gate group.
- [Diagnostics, Changelog, Repo and Plugins](cli-tools.md): `doctor`, `changelog`, `repo open` and `plugin`.
- [Release Pipeline Order and Atomic Guarantees](../internals/pipeline.md): what `release bump` and
  `release publish` do, and in what order.
