# Frequently Asked Questions

Short answers to the questions that decide whether cutver fits a project.

---

## How does cutver differ from `semantic-release`, `changesets`, or `cargo-release`?

Cutver is a standalone, language-agnostic release engine written in Rust. Unlike
ecosystem-specific tools (`cargo-release` for Rust, `changesets` for npm), Cutver operates across any
combination of ecosystems simultaneously (Cargo, npm, PyPI, Gradle, arbitrary text). Unlike
Node-heavy orchestrators (`semantic-release`), Cutver requires zero node runtime or dependencies,
executes in milliseconds, provides a guaranteed zero-residue rollback on preflight failure, and
exposes four typed capability slots extended through sandboxed WebAssembly plugins.

The prior-art comparison recorded during design lives in the
[workspace releases RFC](../rfcs/0002-workspace-releases.md).

---

## What happens if a preflight check, hook, or commit fails halfway through?

Cutver uses a strict **two-phase atomic execution model**:

1. **Phase 1 (In-Memory Validation):** Computes new versions, parses commits, checks changelog
   drift, runs preflight verification, and dry-runs every mutation in memory.
2. **Phase 2 (Atomic Apply):** Commits, tags, and runs post-hooks only once all validations pass.
   The tag and the publish commands can also be deferred to a closing `cutver release publish` run, so CI
   can verify the built artifacts before anything irreversible happens.

If a failure occurs during preflights or staging, Cutver immediately aborts without touching disk,
leaving no uncommitted diffs, no partial manifest bumps, and no orphaned Git tags.

The exact boundaries are documented in the
[pipeline execution and atomic guarantees](../internals/pipeline.md) page.

---

## How do I see what a release will do before it runs?

`cutver release plan` computes the whole release and performs none of it: no file, no git mutation, no
preflight, no `[publish]` command and no plugin dispatch — not even `on_pre_bump`, which
`bump --dry-run` still dispatches. It exits `0` even when the plan carries blockers, because the
release decision is yours, and a dirty tree on the wrong branch is the normal case: that is the state CI
asks the question in. The [first release](getting-started.md) reads the plan before it cuts anything.

---

## Do I need WebAssembly or Wasmtime if I only want minimal CI bumps?

No, and you no longer choose between the two at install time: the release publishes one archive, the build
with the runtime.

- **`cutver` from Homebrew or Scoop** (`brew install Row0902/tap/cutver`, `scoop install cutver`)
  links the sandboxed WebAssembly plugin engine (`Wasmtime`), so `cutver plugin add/remove/list` works.
  Every package manager installs this build, and the container image is that same build: `:latest` and
  `:plugins` name it alike.
- **The lean build** is what `cargo install cutver` builds: the complete core engine (manifest parsing,
  SemVer deduction, atomic apply, preflight checks, changelog rendering) with no WebAssembly runtime
  linked in, so it is materially smaller. It is a functional subset, not a second product, and no
  release archive carries it — build it from source if you need it.

Neither build has a fixed size to quote here: it differs per target and changes every release. The
release workflow measures every archive it uploads and writes the bytes and MiB of each one into that
run's job summary; the artifacts themselves are on the
[releases page](https://github.com/cutver/cutver/releases).

---

## Are third-party WebAssembly plugins secure? Can they access my filesystem or secrets?

Not without a grant, and the grant is written by you rather than by the plugin. The default-deny rule,
the permission keys and the two digest gates are stated once, in the
[plugin reference](../reference/plugins.md#runtime-sandbox). The filesystem grants an author works
with are in the [authoring guide](plugin-authoring.md), and the runtime that is deliberately *not*
contained is in [the process runtime](plugin-process-runtime.md).

---

## How does cutver preserve formatting, comments, and key ordering in manifests?

Rather than re-serializing entire configuration files (which destroys comments and formatting),
Cutver uses surgical, format-preserving AST editors (like `toml_edit` for TOML and byte-span
targeted surgery for JSON and Gradle). Only the exact version fields are mutated; comments,
whitespace, and existing key order survive the diff untouched.

Per-format guarantees are listed in the
[language manifests reference](../reference/manifests.md).

---

## Related Documentation

- [Installation Guide](../guides/installation.md): one package name, and the lean build from source if you want it.
- [Getting Started Walkthrough](../guides/getting-started.md): the first release end to end.
- [Plugin Engine Architecture](../rfcs/0001-wasm-plugin-architecture.md): the microkernel behind the capability slots.
