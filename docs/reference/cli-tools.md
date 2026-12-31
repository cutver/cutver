# CLI Reference: Diagnostics, Changelog, Repo and Plugins

The commands that report, read or reach outside the repository, split from the [release command
reference](cli.md) because nine commands on one page is past the documentation ceiling and compression
is what deletes facts. Every command supports `--help`. Exit codes and the `--ci` channel are the same
for all of them and documented once, [there](cli.md#exit-codes).

### `cutver doctor`

Validates configuration syntax, verifies declared manifest files, detects **version drift**, and repairs unambiguous lockstep drift with `--fix`: `cutver doctor [--check-changelog] [--check-notes] [--fix] [--dry-run] [--json]`.

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--check-changelog` | Verifies that release entries in `CHANGELOG.md` match Git release tags. Headings are read through `[git] tag_prefix`, the same as `changelog latest` and `show`, so the commands agree: with `tag_prefix = "release-"`, `## release-1.2.0` is the entry for that tag. A tag whose entry is really absent is still drift, exit code `2`. |
| | `--check-notes` | Verifies the release-notes contract: every tag at or above [`[release_notes] since`](configuration-tables.md#release_notes) has a non-blank `<tag>.md` in [`[release_notes] dir`](configuration-tables.md#release_notes), and every breaking commit of a tag's range that can reach a consumer is named in that file as `#<PR>` or by its 7-character short hash. Breaking-ness is `src/conventional`'s, the classifier the bump gate itself obeys; a `docs`, `test`, `tests`, `ci`, `style` or `chore` commit cannot be the break even when its message carries the token, because writing about a break is not one. Drift is exit code `2`, and the flag is opt-in exactly like `--check-changelog`: without it the `notes` check reports `skipped`. |
| | `--fix` | Atomically repairs unambiguous lockstep manifest version drift under RAII rollback (never touches `Independent` members, templates, or Git history). |
| | `--dry-run` | Previews planned `--fix` edits without writing to disk (requires `--fix`). |
| | `--json` | Prints the diagnosis as one JSON object on stdout — `ok`, a `checks` entry per check (`ok`/`drift`/`skipped`), the drift arrays, the `plugins` report and `plugin_load_error` — and renders no dashboard or drift text. The exit code still reports the outcome: `0` clean, `2` drift, `1` a check could not run. See the [machine contract](../internals/machine-contract.md). |
| `-c <PATH>` | `--config <PATH>` | Explicit path to `cutver.toml`. |

The release workflow runs the same check on its `Release notes preflight` step, between `Doctor` and
`cutver release bump` (`.github/workflows/release.yml`): drift exits `2` there, a check that could not run exits
`1`, and either one stops the release before any version is written. It checks the tags that exist, so it
stops a dispatch whose history has a gap. The tag about to be cut is a different rule and a different
authority: declaring [`[release_notes]`](configuration-tables.md#release_notes) makes `cutver release bump` itself
refuse the release before its preflight and its hooks when `<tag>.md` is missing, blank, or never names a
breaking commit of `<previous tag>..HEAD`, so no dispatch can cut a tag whose notes nobody wrote. The
`release: published` audit stays the after-the-fact report, for a tag cut outside this workflow.

`doctor` also reports the plugin side of the document, because a grant that resolves somewhere
unexpected is otherwise invisible until a guest hits `EPERM`. One `Grant` row per
`[plugins.<name>.permissions] filesystem` entry carries the plugin name, its capability set and the
three values resolution keeps — the declared spelling, the guest path the plugin mounts and the
canonical host directory behind it — plus where the grant landed: `inside the workspace`, `OUTSIDE the
workspace`, or `unresolved` when the directory does not exist yet. One `Grant` row per
`[plugins.<name>.permissions] env` entry states `set` or `unset` and never prints the value, so a
runner can tell which key it forgot without reading a secret. A `Plugins` row counts what is
declared. A plugin whose driver cannot be built is reported in that row with its typed error instead
of failing the command; `--json` carries the same data as `plugins` and `plugin_load_error`, and
neither moves `ok` or the exit code. An unset environment grant is a row, not a load failure: grants
are resolved when the plugin is invoked (#300).

---

### `cutver changelog`

Utilities to extract and inspect release notes from `CHANGELOG.md`; `latest` prints the newest entry to stdout and skips `[Unreleased]`:

```text
cutver changelog latest [-H/--include-header] [-p/--path <PATH>] [--template <PATH>] [--json]
cutver changelog show <VERSION> [-H/--include-header] [-p/--path <PATH>] [--template <PATH>] [--json]
cutver changelog render <VERSION> [--from <REF>] [--to <REF>] [--template <PATH>] [--json]
cutver changelog open [TARGET] [--print-url] [--browser <BROWSER>]
```

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| `-H` | `--include-header` | Keeps the release heading the entry was extracted from. |
| `-p <PATH>` | `--path <PATH>` | Reads this changelog file instead of the one `cutver.toml` declares or `CHANGELOG.md`. |
| | `--from <REF>` | `render` only: start Git ref (defaults to latest release tag). |
| | `--to <REF>` | `render` only: end Git ref (defaults to `HEAD`). |
| | `--template <PATH>` | Renders the body through an arbitrary MiniJinja template file. |
| | `--json` | Prints the release context as one JSON object on stdout instead of the rendered notes. |

`changelog latest` and `show` read headings through `[git] tag_prefix`: with `tag_prefix = "release-"`,
`## release-1.2.0` is the entry for `1.2.0`. Exactly one marker is stripped, so a `v`/`V` heading still
matches under another prefix and a doubled marker is not read as a version. `changelog open` reads no
changelog: it builds the release URL from the same prefix.

`--json` builds its context from git and fails closed: an unreadable commit range (not a repository, an
unknown tag, an unusable `git`) goes to stderr with exit `1` instead of printing `"commits": []`, so a
consumer can tell an empty range from an unreadable one. `--template` keeps rendering the body with an
empty commit list. The object opens with `schemaVersion` and then the release context keys, including
`version` — the release version, not the schema one.

---

### `cutver repo`

The noun that reaches outside the workspace. One verb so far, `cutver repo open`.

#### `repo open`

Resolves the repository remote, a release or a tag comparison to a URL and opens it in a browser, or
prints it: `cutver repo open [TARGET] [--print-url] [--browser <BROWSER>]`. `TARGET` takes a version
(`0.9.1`), a range (`v1.0.0...v1.1.0`) or the literal `compare`, and omitting it targets the repository
remote. `changelog open` is the same surface reached through the changelog command, listed above with
the flags it shares.

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--print-url` | Prints the resolved URL to stdout instead of launching a browser; `--dry-run` is a visible alias, so a script can ask for the target without opening it. |
| | `--browser <BROWSER>` | Launches this browser or command instead of the environment's default. |

#### `repo info`

Reports structured repository metadata (`root_dir`, `branch`, `head`, `remote_url`, `has_origin`, `clean`, `latest_tag`): `cutver repo info [--json]`.

---

### `cutver workspace`

Inspects workspace members, internal dependency graphs, and affected packages (ADR-0023).

```text
cutver workspace list [--json]
cutver workspace graph [--json]
cutver workspace affected [--from <REF>] [--to <REF>] [--json]
```

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--from <REF>` | `affected` only: start Git ref (defaults to latest release tag). |
| | `--to <REF>` | `affected` only: end Git ref (defaults to `HEAD`). |
| | `--json` | Prints the result as one compact JSON object on stdout. |

---

### `cutver manifest`

Inspects, validates, and surgically updates declared manifests under atomic rollback (ADR-0023).

```text
cutver manifest list [--json]
cutver manifest check [--json]
cutver manifest set <VERSION> [--path <PATH>] [--dry-run] [--json]
cutver manifest diff <VERSION> [--package <NAME>] [--json]
```

| Flag | Long Option | Description |
| :--- | :--- | :--- |
| | `--path <PATH>` | `set` only: limit update to one declared non-template manifest path. |
| | `--package <NAME>` | `diff` only: limit in-memory unified diff to one declared package. |
| | `--dry-run` | `set` only: preview edits without writing to disk. |
| | `--json` | Prints the result as one compact JSON object on stdout. |

---

### `cutver plugin`

Installs, inspects, updates and removes plugins from the registry index. Requires a plugin-enabled build (`--features plugins`): a lean binary hides the subcommand and fails closed naming the flag.

```text
cutver plugin add <NAME> [--version <VERSION>] [--registry <BASE>] [--event <EVENT>]... [--manifest-match <GLOB>]... [--dry-run] [--force]
cutver plugin list [--json]
cutver plugin restore [--registry <BASE>] [--dry-run]
cutver plugin update [NAME] [--version <VERSION>] [--registry <BASE>] [--dry-run]
cutver plugin info <NAME> [--registry <BASE>] [--json]
cutver plugin search [QUERY] [--registry <BASE>] [--json]
cutver plugin verify [--json]
cutver plugin check [--json]
cutver plugin remove <NAME> [--keep-artifact]
```

`plugin verify` checks artifact presence and SHA-256 digests; `plugin check` also validates driver and grant initialization. Both accept `--json`.

```bash
cutver plugin schema
```

`cutver plugin schema` prints canonical JSON Schema (Draft 2020-12) covering the invocation envelope and all five capability families (`manifest.v1`, `lifecycle.v1`, `changelog.v1`, `versioning.v1`, `forge.v1`) for polyglot plugin authors and validators.

`plugin` exits `1` on any failure: an unresolvable cache root, an unreachable registry, a digest mismatch, an unknown capability, or a declaration that already exists. The install flow, the digest trust model, the cache layout and the `[plugins.<name>]` keys live in the [plugin reference](plugins.md). Every `plugin` JSON surface opens with `schemaVersion`; `list` and `search` wrap their entries in `{"schemaVersion": 1, "plugins": [...]}`, because a bare array has no room for a version.

---

## Related Documentation

- [Release Command Reference](cli.md): exit codes, the `--ci` channel and the release verbs, `config init` and the gate group.
- [Plugin Reference](plugins.md): the install flow, capabilities and the `[plugins.<name>]` keys.
- [Complete cutver.toml Configuration Reference](configuration.md): every configuration key.
- [Machine Contract](../internals/machine-contract.md): `schemaVersion`, every JSON surface, and exit codes.
