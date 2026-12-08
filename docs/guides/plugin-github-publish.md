# The Reference Plugin: `github-publish`

This repository cuts its own release through a plugin: `github-publish` creates the GitHub release, and
`.github/workflows/release.yml` fills it and then promotes it. The declaration in `cutver.toml` and that
workflow are therefore a working example rather than a sketch.

Everything here is scoped to what this repository can prove: the declaration, the seven release jobs
and the contract tests that pin them. The plugin itself is not built here, so the page names only the
keys this repository sets and says where the rest lives ([below](#what-this-page-cannot-verify)).

## What it does

`github-publish` is a `lifecycle.v1` plugin (`cutver.toml:73`) that owns one artefact: the GitHub
release for the tag `cutver` just created. It declares two slots (`cutver.toml:74`):

| Slot | When it runs here | What it does |
| :--- | :--- | :--- |
| `on_pre_bump` | After preflight, before any manifest or changelog byte is written ([plugin overview](plugin-overview.md):46). | Checks the token and looks for a tag collision against the API; the `--dry-run` rehearsal exercises it. |
| `on_post_release` | Last step of `cutver release publish`, after the tag exists and `[publish].commands` ran ([plugin overview](plugin-overview.md):48; `crates/cutver-core/src/bump/exec/publish.rs:253`). | Creates the release **as a draft** from the notes and title it was handed (`cutver.toml:84-89`). |

Two consequences everything else depends on:

- The title comes from `title_template` and the body from the notes `cutver release publish` streamed in. The
  pinned version publishes that entry verbatim and fails closed when the host sends none.
- A draft is not a release: nothing is visible until the workflow promotes it, after the assets exist.

## The declaration in `cutver.toml`

```toml
[plugins.github-publish]
runtime = "wasm"
source = "github-publish-0.2.1.wasm"
hash = "0a38c934200f833a35cae3a53c03c403566f42f4abc58a744a7b2d8a09874a9b"
capabilities = ["lifecycle.v1"]
events = ["on_pre_bump", "on_post_release"]

[plugins.github-publish.permissions]
network = ["api.github.com", "uploads.github.com"]
env = ["GITHUB_TOKEN", "GITHUB_REPOSITORY"]
filesystem = ["."]

[plugins.github-publish.config]
repository = "cutver/cutver"
draft = true
title_template = "cutver {version}"
```

Every key above, and what depends on it (`cutver.toml:66-91`):

| Key | Value here | What depends on it |
| :--- | :--- | :--- |
| `runtime` | `wasm` | The load-time digest gate is the WASM path: a declared `hash` is re-verified on every load (`crates/cutver-core/src/plugin/driver/wasm.rs`, `verify_sha256`). |
| `source` + `hash` | `github-publish-0.2.1.wasm` and its SHA-256 | One pin, in one file. The workflow hydrates it with `cutver plugin restore` and never names a version of its own (`tests/release_pipeline_contract.rs`, `workflow_restores_the_declared_plugins_instead_of_pinning_them_again`). |
| `capabilities` | `["lifecycle.v1"]` | Lifecycle events only reach a plugin that declares this capability (`tests/release_pipeline_contract.rs`, `declared_capability_events_and_permissions_are_the_ones_the_host_uses`). |
| `events` | both slots | A non-empty `events` list is exactly the set of slots dispatched to the plugin ([plugin overview](plugin-overview.md):52). |
| `permissions.network` | `api.github.com`, `uploads.github.com` | Hosts the guest may reach. The assets here are uploaded by `gh release upload` in the workflow step `Upload binaries into the draft release`, not by the plugin. |
| `permissions.env` | `GITHUB_TOKEN`, `GITHUB_REPOSITORY` | The only two keys the guest sees: both runtimes clear the rest of the environment. Both releasing steps (`Release (bump only)` and `Publish the release` in `release.yml`) export them, or invoking the plugin fails closed (#300; `tests/release_pipeline_contract.rs`, `declared_capability_events_and_permissions_are_the_ones_the_host_uses`). |
| `permissions.filesystem` | `["."]` | The whole workspace tree, wider than the files the plugin reads; kept to match the configuration the sandbox validates, and how the plugin reads its own `[plugins.github-publish.config]` table from `cutver.toml` (`cutver.toml:79-87`). |
| `config.repository` | `cutver/cutver` | The plugin needs it to address the API (`tests/release_pipeline_contract.rs`, `plugin_creates_the_release_as_a_draft`). |
| `config.draft` | `true` | Required, and its default is `false`: without it the plugin publishes a public, asset-less release before the binaries are built (`cutver.toml:84-88`; `tests/release_pipeline_contract.rs`, `plugin_creates_the_release_as_a_draft`). |
| `config.title_template` | `cutver {version}` | The plugin's default title is the bare tag; this names the release (`cutver.toml:89`). |

`checksums` and `generate_release_notes` are deliberately unset, and `cutver.toml:90-91` records why:
the assets are uploaded by the workflow, and this repository renders its own notes.

## The draft-then-promote flow

Five jobs, in dependency order (`tests/release_pipeline_contract.rs`, `JOBS` and `VERIFIED_BEFORE_PUBLISHING`):

| Job | What it does to the release |
| :--- | :--- |
| `version` | Builds the plugin-enabled CLI (`Build the CLI from this commit`), restores the declared plugin artifacts (`Restore the declared plugin artifacts`), then runs `cutver release bump --defer-publish` (`Release (bump only)`). That dispatches `on_pre_bump` only, because `--defer-publish` leaves `on_post_release` to `cutver release publish` ([plugin overview](plugin-overview.md):54) — no tag, no crate, no release (`tests/release_pipeline_contract.rs`, `the_version_job_publishes_nothing_irreversible`). |
| `build-plugins` | Builds and packages the one archive set the release carries (`cutver-plugins-<version>-<slug>`) from the release commit. |
| `smoke-plugins` | Runs the packaged binary on every target. It proves the plugin surface is compiled in, not that a plugin works (`.github/scripts/release-smoke/run-plugins.sh`). |
| `attest` | Records the `smoke` and `smoke-plugins` verdicts for the release commit (`Record the smoke verdicts`) with the archive its own smoke exercised, and uploads them (`Upload the attestations`). |
| `publish` | The only job that publishes, and it waits for the four jobs above (`publish.needs` in `release.yml`; `tests/release_pipeline_contract.rs`, `the_publish_job_waits_for_every_verification_job`). |

Inside `publish`, in this order (`tests/release_pipeline_contract.rs`, `the_tag_the_crate_and_the_draft_are_published_after_verification` and `the_release_carries_the_gate_verdicts_it_enforced`):

1. `Publish the release` runs `cutver release publish --tag … --commit … --notes-file -`, creating the tag,
   pushing it, moving the floating major tag on stable releases, running `cargo publish`, and
   dispatching `on_post_release`, which creates the draft.
2. `Download all asset artifacts`, `Generate SHA256SUMS`, and `Sign SHA256SUMS with Cosign` collect,
   sum, and sign the release archives.
3. `Upload binaries into the draft release` checks the release state and runs
   `gh release upload "$TAG" dist/* --clobber`, then `Attach the gate attestations to the release`
   uploads the commit's gate verdicts alongside them.
4. `Promote the draft release` publishes by the channel `cutver release bump` reported: `stable` runs
   `gh release edit "$TAG" --draft=false --prerelease=false --latest=true`, `alpha|beta|rc` runs the
   same with `--prerelease --latest=false`, and any other value fails closed instead of guessing — so
   a prerelease can never take the repository's Latest slot. A second read proves it is no longer a
   draft.

### What the workflow deliberately does not repeat

- **The plugin pin.** `source` and `hash` live in `cutver.toml`; a second copy of the artifact name in
  the workflow drifted the moment the pin moved (`tests/release_pipeline_contract.rs`,
  `workflow_restores_the_declared_plugins_instead_of_pinning_them_again`).
- **The release itself.** No `softprops/action-gh-release` and no `gh release create` anywhere: a second
  creator races the plugin for the same tag (`tests/release_pipeline_contract.rs`,
  `the_plugin_owns_release_creation_and_the_workflow_publishes_its_draft`), and no workflow other than
  this one may write release metadata (`tests/release_metadata_ownership.rs`,
  `only_the_release_workflow_owns_the_release_metadata`).
- **The title and the body.** `Promote the draft release` sets only the visibility and channel flags
  (`--draft=false`, `--prerelease`, `--latest`) and never passes `--title` or `--notes`: a title or body
  there gives the release a second owner, which is how `title_template` once came out dead
  (`tests/release_pipeline_contract.rs`, `the_promotion_does_not_override_the_title`).

## How a release fails

| What is wrong | What you see | What is left behind |
| :--- | :--- | :--- |
| The build has no plugin runtime | `this build of cutver was compiled without the 'plugins' feature, so it cannot load WASM plugin 'github-publish'` (`crates/cutver-core/src/plugin/error.rs:25`, raised at `crates/cutver-core/src/plugin/manager/factory.rs`) | Nothing: `bump` fails closed on the declaration (`cutver.toml:67-69`). Both releasing jobs build with `--features plugins` for this reason (`Build the CLI from this commit` and `Build the CLI from the release commit` in `release.yml`). |
| The artifact is not in the cache | `failed to read WASM artifact 'github-publish-0.2.1.wasm': …` (`crates/cutver-core/src/plugin/driver/wasm.rs:285`) | Nothing: the driver is created before any slot runs. The step that prevents it is `Restore the declared plugin artifacts` in `release.yml`. |
| The cached bytes are not the pinned build | `failed integrity check: expected hash … got …` (`crates/cutver-core/src/plugin/driver/wasm.rs`, `verify_sha256`; `crates/cutver-core/src/plugin/error.rs:109`) | Nothing. The pin is one file: moving it is a release-configuration change, not a retry. |
| A declared `permissions.env` key is unset | `plugin 'github-publish' declares the environment grant 'GITHUB_TOKEN', but cutver cannot read …` (`crates/cutver-core/src/plugin/error.rs:134`) | Nothing: it fails when the slot invokes the plugin, before the plugin runs, and no release is created. Both releasing steps (`Release (bump only)` and `Publish the release` in `release.yml`) export both keys. Commands that never invoke the plugin — `cutver doctor`, `cutver plugin restore` — run without them (#300). |
| No notes reached the plugin | `cutver release publish` refuses an empty stream before creating the tag (`Publish the release` in `release.yml`), and the plugin itself fails closed when the host sends none | The tag is not created, so nothing needs undoing. |
| The plugin never created its draft | The upload guard in `Upload binaries into the draft release` stops the job and says to check that `cutver release publish` ran on the plugin-enabled build and that `on_post_release` succeeded | The tag and the crate exist; the release does not. The guard never creates a release to cover for the plugin. |

## What this page cannot verify

- **The plugin's full key set.** Every key beyond the table above belongs to the plugin, not to
  `cutver`: the host parses `config` and reads nothing out of it
  ([the configuration tables reference](../reference/configuration-tables.md), where the plugin tables live). A key this repository does not set
  is not observable from here, so this page does not name one.
- **Where the plugin lives.** It is not built in this repository: `crates/` holds the guest SDK
  (`cutver-pdk`) and `src/plugin` is the host. The artifact arrives from the Cutver registry index
  (`crates/cutver-core/src/plugin/registry/fetch.rs:18`), and `cutver plugin info github-publish` prints that entry's
  repository, tier, capabilities and releases (`crates/cutver-core/src/plugin/registry/info.rs:18-20,38-40`). That entry
  is where the plugin's source and its own documentation live.
- **Whether the plugin's behaviour matches this page.** Every claim above is about this repository's
  declaration and workflow, pinned by contract tests that read those two files.

**The residual, in this repository's terms.** `cargo publish` runs inside `cutver release publish`, while the
assets and the promotion come afterwards, so an upload failure leaves a published crate version beside
a draft nobody can see. Nothing was lost: re-run the upload and the promotion, which clobbers the
assets and treats an already-published release as a no-op
([pipeline guarantees](../internals/pipeline.md):108).

## Related documentation

- [Installing and Managing Plugins](../reference/plugins.md): the `[plugins.<name>]` keys, the install
  flow, the two digest gates and the cache.
- [Plugin Overview](plugin-overview.md): the capability set, the lifecycle slots and the wire contract.
- [Writing a Plugin](plugin-authoring.md): the registry entry a plugin needs before a release may pin it.
- [CLI Commands and Exit Codes](../reference/cli.md): `cutver release publish`, `plugin` and their exit codes.
