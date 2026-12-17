# CLI Command Reference

Comprehensive command-line interface documentation for `cutver`.

Every command supports `--help`; each section below lists the same flags. `cutver --help` lists them.

## Exit Codes

`cutver` uses deterministic exit codes across all commands:

| Code | Meaning | Common Scenarios |
| :---: | :--- | :--- |
| `0` | **Success** | Release finished successfully, doctor checks passed, or notes emitted. |
| `1` | **General Error** | Configuration parse error, missing file, preflight test failure, a hook or publish command that outlives its timeout, `cutver release publish` validation failure, or git safety violation. |
| `2` | **Drift Detected** | `cutver doctor` detected manifest version drift across packages or mismatch between tags and changelog. |

Every JSON surface reports the same outcome and opens with `schemaVersion` ([machine contract](../internals/machine-contract.md)).

`cutver doctor` reports more than drift, and none of it moves the exit code. Besides one row per
`[plugins.<name>.permissions] filesystem` grant — the declared spelling, the resolved guest path and
the canonical host directory behind it, with the plugin name and capability set — it prints one row per
`[plugins.<name>.permissions] env` grant stating whether the host can produce it, never its value. Its
`--json` object carries a `plugins` array (one entry per declared plugin: `name`, `runtime`,
`capabilities`, `grants`, `env_grants`) and a `plugin_load_error` field for a driver that could not be
built at all. Each `grants` entry carries `effect`: `applied` under the WASM runtime, `ignored` under
`runtime = "process"`, which applies only `permissions.env` (#367).
An unset environment grant is a row of its own rather than a load failure: grants are resolved when the
plugin is invoked (#300), so a host that exports none of them still gets a diagnosis. The exit code
stays `0` for a clean run, `2` for drift, and `1` only when a check could not run.

## Global Options

These flags are accepted by every subcommand, before or after its name. `--root <PATH>`, the flag that names the repository instead of the process working directory, is documented with discovery itself: [configuration.md](configuration.md#configuration-discovery--precedence).

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--ci` / `--no-ci` | `--ci` turns the CI output channel on — `$GITHUB_OUTPUT`, `$GITHUB_STEP_SUMMARY` and a stderr failure annotation — without `GITHUB_ACTIONS` and without a named sink; `--no-ci` turns it off even on a detected CI. Without either, the CI output channel follows `GITHUB_ACTIONS` reading `true` (trimmed, case-insensitive) plus a named file. It never writes stdout, so `--json` is unaffected: [CI output channel](../internals/machine-contract-surfaces.md#ci-output-channel). |
| | `--verbose` | Forwards a `runtime = "process"` plugin child's stderr to cutver's own stderr, unchanged, on a call that exits `0`, so a plugin that logs while it works can be read at last. Without it the stderr of a successful call is drained and dropped, and a failed call's stderr is its error message either way, byte for byte. Nothing else in `cutver` becomes verbose today: this is the flag's one effect. Under `runtime = "wasm"` it changes nothing, because a WASM plugin has no child and no stderr. |
| `-c <PATH>` | `--config <PATH>` | Explicit path to `cutver.toml`; without it, discovery walks up from the current directory. |

## Command groups

Since 2.0.0 the first level of the command line is a noun and the second level is the verb: `cutver release
bump`, `cutver config init`, `cutver repo open`, `cutver gate attest`. The three groups that made that move
have [their own page](cli-groups.md), which also lists every deprecated 1.x spelling and the canonical one
that replaces it. The sections below keep the prose each verb always had.

## Release Commands

The commands that cut a release, in the order the two-phase flow uses them. Each heading below carries the
2.0.0 spelling — `cutver release bump`, `cutver release plan`, `cutver release publish` and `cutver config
init` — and every 1.x spelling still works until 3.0.0, with one `warning:` line naming its replacement.
Diagnostics, the changelog, `repo open` and the plugin commands have [their own page](cli-tools.md),
because both pages are bound by the same documentation ceiling and one page of nine commands is past it.

### `cutver config init`

`cutver config init [OPTIONS]` scans project files, detects package manifests, determines primary source of truth, and scaffolds `cutver.toml`, a starter `CHANGELOG.md`, and default release notes template. The configuration it writes is the smallest one a first release needs — the detected `[[manifest]]` entries, `[changelog]` and `[git]`'s release guards — because every other table is added when a project asks for what it configures (ADR-0006 rule 1). It also writes `[hooks] post_bump = "cargo check --workspace"` when it detects Rust, because `Cargo.lock` records the package version the release rewrites.

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| `-u` | `--update` | Appends newly added package manifests to existing `cutver.toml` without overwriting settings. |
| `-f` | `--force` | Overwrites `cutver.toml` and default template if they already exist. |
| `-p <DIR>` | `--path <DIR>` | Target directory to inspect and initialize (default: current directory). `--path` takes priority over `--root`: it is the flag that names the directory to write into, so `cutver config init --path ./pkg --root ../repo` initializes `./pkg`, and a wrapper that passes `--root` on every command still works. |
| `-nt` | `--no-template` | Skips scaffolding `.github/templates/cutver/RELEASE.md`. |
| | `--dry-run` | Prints the plan and writes nothing: the manifests it found, and the files it would create or append to. The summary says the files are a plan, and it names the command that writes them. |
| | `--json` | Prints the manifests it detected, which one is the primary source of truth, the files it wrote — or would write under `--dry-run` — and whether the run wrote them, as one compact object on stdout instead of the prose summary. |

### `cutver release bump`

Calculates SemVer updates, runs preflights, applies atomic manifest changes, updates the changelog, commits, and tags. Add `--defer-publish` to stop after the branch push and close the release later with `cutver release publish` ([Release Pipeline Order and Atomic Guarantees](../internals/pipeline.md)). A project that declares [`[release_notes]`](configuration-tables.md#release_notes) also holds the release to its notes: the tag the run is about to cut needs a non-blank `<tag>.md` that names the breaking commits of `<previous tag>..HEAD`, and the run fails before its preflight and its hooks when it does not — on `--dry-run` too.

```text
cutver release bump [LEVEL] [OPTIONS]
```

`[LEVEL]` is `patch`, `minor`, `major` or `auto` (default: `auto`).

`--channel <CHANNEL>` is the prerelease ladder: `alpha`, `beta` and `rc` append the channel and start its counter (`1.3.0` becomes `1.3.0-alpha.1`), and `stable` is the release itself. On a version that is already a prerelease the channel **promotes** it, and the level is ignored: the same channel moves only the counter (`1.2.0-alpha.1` → `1.2.0-alpha.2`, and any build metadata is dropped exactly as a level drops it, `1.2.0-alpha.1+build.7` → `1.2.0-alpha.2`), another channel starts its own counter on the same base (`1.2.0-alpha.3` with `--channel beta` → `1.2.0-beta.1`), and `stable` drops the suffix with no increment (`1.2.0-rc.1` → `1.2.0`) — no rung is validated, so `alpha` promotes exactly like `rc`. On a stable version a named level still cuts the version it names, so `plan minor --channel stable` on `1.2.3` reports `1.3.0`; a request that yields the version the repository already carries releases nothing ([No-op](#no-op)), which is why `--first-release`, whose tag carries the version the manifests declare, is never one. The bare word "channel" always means that ladder; the [CI output channel](../internals/machine-contract-surfaces.md#ci-output-channel) and the gate channel carry their qualifier every time they are written. The plan tree names the channel the run leaves and the one it lands on, so reading suffixes by eye is not part of approving a release, and names the floating major tag it deliberately does not move — in a `Stable-only` section — instead of dropping the line (ADR-0005). A prerelease also publishes the crate: `[publish].commands` runs on every channel, and no default requirement selects a prerelease, so a consumer opts in by naming the version.

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--channel <CHANNEL>` | Publishes on this channel: `alpha`, `beta`, `rc` or `stable` — applied to the version the level cuts, or as a promotion when the version already carries a prerelease. Without the flag the version keeps no channel of its own, exactly as before. |
| | `--dry-run` | Simulates the release without writing to disk, committing, or pushing tags. |
| `-fr`, `--fr` | `--first-release` | Cuts an initial release tag without incrementing the manifest version. |
| | `--skip-preflight <STEP>` | Bypasses one or more named preflight checks (can be repeated). |
| | `--defer-publish` | Creates the release commit and pushes the branch, then stops: no tag, no tag push, no floating tag move, no `[publish]` commands, no `on_post_release` dispatch. `cutver release publish` performs those. |
| | `--no-push` | Requires `--defer-publish`. Stops after creating the local release commit without pushing the branch or checking `[needs.push]`, leaving `[publish] push` in `cutver.toml` intact for `cutver release publish`. |
| | `--json` | Prints the release result as one JSON object on stdout; child processes (`[preflight]`, `[hooks]`, `[publish]` and `git`) route their stdout to stderr so stdout carries only that object. |
| | `--report <PATH>` | Writes that same object to this file, atomically, and nothing else. Use it when a machine must read the object alone. |
| `-c <PATH>` | `--config <PATH>` | Explicit path to `cutver.toml`. |

```bash
# Preview, run, or skip a preflight step; then commit and leave the tag and publishing to `cutver release publish`
cutver release bump auto --dry-run
cutver release bump auto
cutver release bump auto --skip-preflight lint
cutver release bump minor --defer-publish
```

#### Machine-readable result

`--json` and `--report` are independent: either, both, or neither. Both describe a real and a `--dry-run` run alike, a failed run writes no report, and field order is part of the contract: the object opens with `schemaVersion`, then `released`, `deferred`, `version`, `tag`, `commit`, `floating_tag`, `publish_push_command`, `publish_commands` and the record of what the run applied — `manifests`, `changelog_path`, `commit_message`.

```json
{"released":true,"deferred":false,"version":"0.19.0","tag":"v0.19.0","commit":"abc1234","floating_tag":"v0","publish_push_command":null,"publish_commands":["cargo publish"],"manifests":[{"path":"Cargo.toml","from":"0.18.2","to":"0.19.0"}],"changelog_path":"CHANGELOG.md","commit_message":"chore(release): v0.19.0"}
```

`released` is `false` on a `--dry-run` and on a [no-op](#no-op) — the one authority is `!dry_run && !no_op()` (`crates/cutver-core/src/bump/types.rs:348`); `floating_tag` is `null` when the run never reached it, and always on a prerelease, which publishes exactly its own version and moves no floating tag (ADR-0005); `publish_commands` lists the rendered `[publish].commands` and is always an array. `publish_push_command` is the *planned* push line, so it is filled on a `--dry-run` report and `null` on a real run, whose pushes have already happened: read it before the run and confirm the refs afterwards with `git ls-remote origin`. On a detected CI it also fills the runner's sinks ([CI output channel](../internals/machine-contract-surfaces.md#ci-output-channel)). The last three keys are the record of what the run applied, and a consumer **authorizes `release plan --json` and compares its result against that record**: `manifests`, one `{path, from, to}` per manifest — always an array, `[]` when nothing was rewritten — whose entries are exactly the plan's `manifests[]`; `changelog_path`, the file the run prepends to, `null` when the project declares none, named for what it holds because in the plan `changelog` is an object and `notes` is the entry; and `commit_message`. The [machine contract](../internals/machine-contract.md#the-release-result) states them, including why every path is relative to the workspace root.

#### No-op

A request that yields the version the repository already carries releases nothing: `cutver release bump --channel stable` on a stable version with no level named exits `0`, writes no file, makes no commit and creates no tag — no preflight step runs, no hook, no `[publish]` command and no lifecycle plugin dispatch, `on_pre_bump` included. The tree opens a `No-op` section and marks the commit and the tag `[SKIPPED]`, `released` is `false` in `--json`, `--report` and both CI sinks, and a versioning plugin that answers with the current version is reported the same way.

---

### `cutver release plan`

Computes the release the workspace is about to cut and reports it without changing anything: no file, no git mutation, no `[preflight]`, no `[hooks]`, no `[publish] commands` and no plugin dispatch — not even `on_pre_bump`, which `bump --dry-run` still dispatches. A dirty tree on the wrong branch is the normal case, because that is the state CI asks the question in. A plan on a channel names it in the tree and adds no `channel` key to the JSON: `current_version`, `next_version` and `manifests[].from`/`to` already report the transition.

```text
cutver release plan [LEVEL] [--json] [--skip-preflight <STEP>]... [--first-release] [--channel <CHANNEL>]
```

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--channel <CHANNEL>` | Reports the version the run would cut on this prerelease channel: `alpha`, `beta`, `rc` or `stable`, computed exactly like `bump --channel`. A plan reports it and writes nothing. |
| | `--json` | Prints the plan as one JSON object on stdout instead of the plan tree. |
| | `--skip-preflight <STEP>` | Marks a named preflight step as skipped; a plan never runs one (can be repeated). |
| `-fr`, `--fr` | `--first-release` | Plans the initial release: the tag carries the version the manifests already declare. |
| `-c <PATH>` | `--config <PATH>` | Explicit path to `cutver.toml`. |

`notes` is the rendered changelog entry, produced without writing the file, and `phases` is the release in order (`validate`, `mutate`, `publish`) with the steps each phase would run. The guards that abort a real `bump` — dirty tree, required branch, an existing release tag, an invalid tag name — arrive as one-line `blockers`, and the command still exits `0`; exit `1` means no plan could be computed. Every key, including `gates`, is documented in the [machine surfaces reference](../internals/machine-contract-surfaces.md).

---

### `cutver release publish`

Closes a release that `bump --defer-publish` prepared: it creates the annotated tag, pushes it, moves the floating major tag on a stable release only (a prerelease moves none — ADR-0005), runs `[publish].commands` and dispatches the `on_post_release` plugins. Validation fails closed before any of that, naming the command that resolves the problem and stating that nothing was written; an existing-tag error names the commit it points at (`crates/cutver-core/src/bump/types.rs:85-88`). Every declared `[[artifact]]` glob is also verified after validation and before the tag: one that matches fewer files than its `at_least` fails closed naming the glob and the counts, and `--dry-run` reports that same verdict. Which inputs are validated, and why the split exists, live in [Release Pipeline Order and Atomic Guarantees](../internals/pipeline.md). On a detected CI it also fills the runner's sinks with what it published ([CI output channel](../internals/machine-contract-surfaces.md#ci-output-channel)).

```text
cutver release publish --tag <TAG> [OPTIONS]
```

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--tag <TAG>` | Release tag to publish. It must be a valid git ref, and it must equal the version the manifests declare at `HEAD`, so the tag is derived from the release commit instead of trusted from the command line. |
| | `--commit <SHA>` | The release commit the caller verified. When given it must be `HEAD`; omit it to publish whatever `HEAD` is. |
| | `--notes-file <PATH>` | Release notes for the `on_post_release` payload, which is what renders the draft release. The file is the command's input rather than a change in the tree, so a path that names a directory is refused before the clean-tree check; `-` reads the notes from standard input instead. An empty stream — or one carrying only whitespace — is refused before the tag, the pushes and the commands, because a release published with no notes cannot be corrected by re-running. |
| | `--require-gate <NAME>` | Refuses to publish unless this gate has an attestation for the commit being published (can be repeated). It adds to the gates `[gates] require` already declares, which `publish` enforces whether or not the flag is given; a gate named both ways is required once. The refusal names the gate and the commit, and a recorded `failure` refuses too. `[gates] dir` is exempt from the clean-tree check exactly like `--notes-file`: an attestation is an input, not a change in the tree. See [`cutver gate attest`](#cutver-gate). |
| | `--dry-run` | Validates and prints the plan without creating a tag, pushing anything or running a command. |
| | `--resume` | Continues a release an earlier `cutver release publish` left unfinished, driven by the repository instead of a run record: it repeats only the steps that are harmless to repeat and refuses whatever the evidence contradicts. It requires `--commit`, and it reads the `publish-<i>` attestations — entry `i`'s 1-based position in declaration order — as the prefix it must not repeat: it runs from the first `[publish] commands` entry nothing attests and names that entry as unattested, refuses a prefix broken by a stray attestation as its own bookkeeping defect, and dispatches `on_post_release` when every entry is attested and `post-release` is not. `--dry-run --resume` reports the verdict the real resume would reach and writes nothing. |
| | `--json` | Prints what the run published as one compact object on stdout instead of the plan tree: the tag, the commit, the refs pushed, the floating major tag, each `[publish] commands` result with its exit code, and the `on_post_release` outcome. `--dry-run` reports the same keys with the values of a run that published nothing. A refusal prints one object on stderr and nothing on stdout. |
| `-c <PATH>` | `--config <PATH>` | Explicit path to `cutver.toml`. |

The refusals a resume performs, and the evidence each one names, are [specified with the closing phase](../internals/release-resume.md).

```bash
cutver release bump minor --defer-publish --report .cutver-release.json
cutver release publish --tag v1.3.0 --commit "$(git rev-parse HEAD)" --notes-file RELEASE_NOTES.md
cutver release publish --tag v1.3.0 --commit "$(git rev-parse HEAD)" --resume
```

---

## Gate Commands

### `cutver gate`

Edits `[gates] require` in `cutver.toml` and nothing else: `add` declares a gate and creates the table when the file has none, `remove` drops one and keeps the key when the last gate goes (`require = []` is the honest record), `list` reports the declaration, and `attest` records the verdict the other three answer about, so `release publish --require-gate` can read it. Every comment, key order, blank line and byte the key does not own survives, and a gate already declared (`add`) or not declared (`remove`) is refused with a message naming the gate and the file, never silently skipped.

```text
cutver gate add <NAME> [--dry-run] [--json]
cutver gate remove <NAME> [--dry-run] [--json]
cutver gate list [--commit <SHA>] [--json]
cutver gate attest <GATE> --commit <SHA> --conclusion success|failure [--run <URL>] [--json]
```

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| `[NAME]` | | The gate to declare or drop: letters, digits, `-`, `_` and an inner `.`, which is also its file name inside `[gates] dir`. |
| | `--dry-run` | Prints the exact `[gates]` table this run would write and writes nothing. |
| | `--commit <SHA>` | `list` only: reports whether each declared gate has an attestation for this commit. Without it the declaration is reported and no attestation is read; a `[gates] dir` the file does not declare is named rather than answered from the default, and a gate with no attestation is a finding, never a refusal. |
| `[GATE]` | | `attest` only: the gate this attestation covers. It becomes the file name inside `[gates] dir`, so only letters, digits, `-`, `_` and an inner `.` are accepted. The verdict is recorded, never verified: `cutver` signs nothing and talks to no network, so an attestation is only as trustworthy as the machine that wrote it. |
| | `--conclusion <VERDICT>` | `attest` only: `success` or `failure`, and nothing else. A recorded `failure` refuses a release that requires the gate, in the same voice as a missing attestation. |
| | `--run <URL>` | `attest` only: the run that produced the verdict, stored with it and reported by `release plan --json`. |
| | `--json` | Prints the outcome as one compact object instead of the report: `action`, `gate`, `path`, `require`, `dry_run` and `written` for `add`/`remove`; `commit`, `dir` and `gates` (`name`, `attested`) for `list`; the record it wrote for `attest`. The next-steps block is the human channel's only. |

`add` and `remove` also print a channel-neutral next-steps block: `attest` first, then `publish --require-gate`, what `cutver` will not do, and the two traps this repository measured — `actions/upload-artifact` skips hidden paths, so a `[gates] dir` under `.cutver/` needs `include-hidden-files: true`, and a workflow that pins its job list fails its own contract test until the pin names the new job. The core writes no vendor file: the template to copy is `examples/github-actions-gates.yml` (ADR-0006 rule 2).

---

## Related Documentation

- [The Noun Groups](cli-groups.md): `release`, `config` and `repo`, and every deprecated spelling.
- [Diagnostics, Changelog, Repo and Plugins](cli-tools.md): the commands that report, read or reach.
- [Getting Started with cutver](../guides/getting-started.md): Walkthrough of your first release.
- [Machine Contract](../internals/machine-contract.md): `schemaVersion`, every JSON surface, and exit codes.
- [Complete cutver.toml Configuration Reference](configuration.md): Reference for all configuration keys.
- [Language Manifests and Surgical Diff Guarantees](manifests.md): How cutver updates each file kind.
