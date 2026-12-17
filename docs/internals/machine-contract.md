# Machine Contract

> Outcome first: every JSON object `cutver` prints opens with `schemaVersion`, so a consumer can tell
> whether it reads the schema it was written for instead of silently misreading a field. Human output
> is unaffected: this page is the contract for `--json`, `--report` and their exit codes.

The rule is one key, in one place (`crates/cutver-core/src/contract.rs`):

```json
{"schemaVersion": 1, "…": "the surface's own keys, in their documented order"}
```

`schemaVersion` is always the **first** key, its value is an integer, and the payload's keys follow in
the order the surface documents. Version `1` only grows additively: a new key is not a new version,
because a consumer that ignores unknown keys keeps reading the same values. It changes only when an
existing key changes meaning or disappears.

## Keys held in reserve

An optional key is part of the contract even where its *presence* is not: it may appear, it may be
absent, and a consumer that ignores unknown keys reads both the same. `cutver release plan --json` reserves
`packages` that way (#449) — the per-package breakdown of a multi-package release, absent rather than
present and empty for a repository with one manifest, so every plan the tool writes today keeps its
bytes and `schemaVersion` stays `1`. The number itself is owned by the
[command surfaces page](machine-contract-surfaces.md), and the plan's own keys are specified there.

## Surfaces

| Command | Shape | Versioned since |
| :--- | :--- | :--- |
| `cutver release bump --json` | One compact object on stdout (children route stdout to stderr): the outcome, then the record of what the run applied (`manifests`, `changelog_path`, `commit_message`). | `1` |
| `cutver release bump --report <PATH>` | The same object, in that file, atomically, plus one trailing newline. | `1` |
| `cutver release plan --json` | The release plan: tag, commit, notes, phases and blockers, all as data. | `1` |
| `cutver changelog latest --json` | The release context, pretty-printed. | `1` |
| `cutver changelog show <V> --json` | The release context, pretty-printed. | `1` |
| `cutver doctor --json` | The diagnosis: drift and check statuses as data. | `1` |
| `cutver plugin list --json` | `{"schemaVersion", "plugins": [...]}`. | `1` |
| `cutver plugin info <NAME> --json` | The registry entry, pretty-printed. | `1` |
| `cutver plugin search --json` | `{"schemaVersion", "plugins": [...]}`. | `1` |
| `cutver release publish --json` | The closing phase: the tag, the commit, the refs pushed, the floating major tag, each `[publish] commands` result and the `on_post_release` outcome. | `1` |
| `cutver gate attest --json` | The verdict it just recorded, and the file it landed in. | `1` |
| `cutver config init --json` | The manifests detected, the primary source of truth and the files written. | `1` |

`changelog` carries two keys that look alike and are not: `schemaVersion` is the contract version and
`version` the release version the entry describes.

The surfaces that do not emit JSON are deliberate: `open --print-url` (a URL), `plan` without `--json`
(the same tree the dry run prints) and `plugin add|update|restore|remove` print human output only.
`open` and those four `plugin` subcommands declare no `--json` at all, so passing it to them is a usage
error, not a silent fallback; `plan` prints the tree until the flag asks for its object.

Several of these need more than a row: the CI output channel `bump`, `plan` and `publish` also fill on a
runner, and `doctor --json`, `plan --json` and `changelog --json` are specified as data on the
[command surfaces page](machine-contract-surfaces.md); the object `publish --json`, `attest --json` and
`init --json` print is on the [release tail page](machine-contract-release-tail.md). This table stays
the index to both.

### The release result

`cutver release bump --json` and `--report` report the outcome first and then the record of what the
run applied, so a rehearsal describes the same thing a real run does (#324 T1). **A consumer
authorizes `cutver release plan --json` and compares that plan against this record** (#324 S4a, S4b):
the plan is `read_only: true` and carries the rendered entry as `notes`, which the result cannot — so
the record is not a second authorization source, it is the evidence of what the authorized plan
produced.

- `manifests` is always an array, one `{path, from, to}` per manifest the run rewrote — `from` the
  version it read, `to` the one it wrote. A `--dry-run` reports the manifest it *would* rewrite with
  the same two versions, so the plan and the result are one shape, and the entries are exactly the
  `manifests[]` of `cutver release plan --json`.
- `changelog_path` is the changelog file the run prepends the entry to, or `null` when the project
  declares none — the plan's `changelog.path`. It holds a path, so it is not called `changelog`: in
  the plan that word is an object, and the entry itself is the plan's `notes`.
- `commit_message` is the message the release commit carries, and the one a `--dry-run` would use.
- With `--defer-publish --no-push`, the release commit lands locally, `deferred` is `true`, `publish_push_command` is `null`, and zero refs are pushed (`--no-push` without `--defer-publish` fails closed with `error.code == "bump"`).

`manifests` and `changelog_path` are always present — `[]` and `null`, never omitted — because a
consumer must not have to branch on absence to read a record. Every path in the object is relative to
the workspace root with forward slashes, as `crates/cutver-core/src/bump/plan/document.rs` names a
plan's `manifests[].path`: a consumer runs inside the checkout, and a CI path like
`/home/runner/work/…` is not part of the release. The three keys are additive inside version `1` —
every key that was there keeps its position — and the richer plan (`notes`, `phases`, `artifacts`,
`gates`, `blockers`) stays `cutver release plan --json`.

## Exit Codes

The exit code is the outcome and never the format — `--json` does not move it:

| Code | Meaning | Includes |
| :---: | :--- | :--- |
| `0` | Success | A finished release, a clean `doctor` run, notes emitted, entries listed. |
| `1` | General error | Configuration, git, preflight, plugin, registry or serialization failure. |
| `2` | Drift detected | `cutver doctor` found version drift, or `CHANGELOG.md` disagrees with the Git tags. |

A machine reads the outcome from the exit code first and the object second. `doctor --json` makes
the split visible: the diagnosis is on stdout as data, the code is `2` when it found drift, and
nothing is rendered for a human to scrape.

## Errors

When an invocation asked for machine output, its failure is machine output too: one compact object on
**stderr**, nothing added to stdout. `--json` selects it, and so does `--report <PATH>` for `bump`: the
flag for a machine that must read the object alone, so its failure is readable alone too.

```json
{"schemaVersion":1,"error":{"code":"config","exitCode":1,"message":"no cutver.toml found …"}}
```

- `code` names the failure class, never the message: a consumer branches on it instead of matching
  prose. A new `code` is additive and does not bump `schemaVersion`.
- `exitCode` always equals the process exit code, so the code and the object cannot disagree. It is
  `1`: `2` is drift, and drift is an outcome `doctor` reports as data rather than a failure.
- `message` is the text the human path prints, without the coloured `Error:` marker, newlines
  included, so `Where:` and `Fix:` lines stay inside the string. The two sites that print their own
  marker (`Error loading config:`, `Error checking changelog:`) keep it, so both read alike.

A message is escaped, so the envelope is one JSON line however long the human text is.

| `code` | Failure |
| :--- | :--- |
| `attest` | Recording a gate attestation: the gate name, the commit or the write. |
| `bump` | The release run: preflight, manifests, git, the plan itself. |
| `changelog` | Reading the changelog, resolving a release, rendering notes. |
| `changelog_check` | `doctor --check-changelog` could not compare entries with tags. |
| `config` | Discovering, loading or parsing `cutver.toml`. |
| `doctor` | A `doctor` check could not run, or its JSON could not be rendered. |
| `external` | A `cutver-<name>` subcommand could not be resolved or executed. |
| `init` | Scaffolding the configuration. |
| `open` | Resolving the URL or launching the browser. |
| `plan` | `cutver release plan` could not compute the release: a plugin-driven surface, or notes it could not render. |
| `plugin` | Any `plugin` subcommand: cache, registry, digest, the plugin feature. |
| `publish` | The closing phase prepared by `bump --defer-publish`. |
| `report` | Serializing or writing the `--json`/`--report` result after the release finished. |

`external` still has no machine surface: its envelope is wired, but `wants_machine` answers `false` for
it, so its failures render for a human and the code stays reserved. `init` and `attest` were the other
two names here and answer on `--json` now, so their codes are the class those objects carry.

### Limits

- A degradation warning (`warning: …`) stays human prose: it is not a failure, so the command
  continues and exits `0`.
- A **deprecation** is the same kind of line with one difference: it is also data. It names the
  spelling and the release that removes it, and either its replacement or, for a spelling the host
  accepts and ignores, the reason it has no effect. `doctor --json` carries it in `warnings`. A
  detected CI gets the same sentence as a `::warning::` annotation.
- A `cutver-<name>` external subcommand's own stderr and exit code pass through unwrapped: cutver does
  not own that output, and the exit code is the child's. Clap usage errors — a missing argument, an
  unknown flag — exit before this code runs and are never enveloped.
- Without machine mode nothing changes: the human path keeps `Error: …` on stderr, the exit codes,
  and the same rendered tree, dashboard and notes.

## Migration: `plugin search --json` (breaking in `1`)

It was a bare array, which has no room for a version: read `.plugins[]` instead of `.[]`.
