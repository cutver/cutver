# Wiring gates into a release

A gate is a check a release refuses to ship without. `[gates] require` names them, `cutver gate attest`
records a verdict for one commit, and `cutver release publish` refuses to tag that commit until every
required gate has one. This page takes a project from `require = ["smoke"]` to a green release.

The keys themselves live in [the configuration reference](../reference/configuration-tables.md#gates);
this page is the wiring around them.

## 1. Declare the gate

```bash
cutver gate add smoke
```

That writes `[gates] require = ["smoke"]` into `cutver.toml` and leaves every comment and every other
key byte-identical, then prints the order of the steps below. `cutver gate list` prints what is
declared, and `cutver release plan --json` reports each gate's state for the release you are about to cut.

Adding a gate that is already declared, or removing one that is not, is refused with a message that
names the gate and the file. A rehearsal is `--dry-run`: it prints the exact `[gates]` bytes it would
write and writes nothing.

## 2. Record the verdict where the gate runs

```bash
cutver gate attest smoke --commit "$(git rev-parse HEAD)" --conclusion success --run "$RUN_URL"
```

`--commit` is the load-bearing argument. An attestation answers for one commit, and `publish` compares
it against the commit it is about to tag, so a verdict recorded for the branch or for an earlier run
does not satisfy it. `--run` is free-form provenance: the URL a reader follows to see why the verdict
was given.

`[gates] dir` is where the file lands (`.cutver/attestations` by default). That directory is an input
to `publish`, not a change in the tree, so it is exempt from `[git] require_clean_tree` — and it is
gitignored in this repository, which is why it has to travel as a CI artifact.

## 3. Publish only after the verdicts exist

```bash
cutver release publish --tag v1.3.0 --commit "$(git rev-parse HEAD)" --require-gate smoke
```

`publish` enforces `[gates] require` whether or not `--require-gate` repeats it; the flag is how a
single invocation adds a gate the file does not carry. The check runs after validation and before the
tag, the pushes and the `[publish] commands`, so a missing or failed verdict costs a red run and no
release. `--resume` does not repeat a publish command that has no passing verdict for the release
commit, so a resumed release cannot quietly re-run a step nobody verified.

## 4. Copy the workflow slice

[`examples/github-actions-gates.yml`](../../examples/github-actions-gates.yml) is the two jobs that do
steps 2 and 3, next to the `cutver release bump --defer-publish` job that publishes the `tag` and `commit`
outputs. Copy it into your release workflow and replace the gate command.

Two traps are measured in this repository and both are cheap to hit:

- **`actions/upload-artifact` skips hidden paths.** `.cutver/attestations` is hidden, so the upload
  step needs `include-hidden-files: true`; without it the artifact is created empty, the publish job
  downloads nothing, and `publish` refuses a gate it never received.
- **A workflow that pins its own job list fails its contract test** until the pin names the new jobs.
  This repository's `cargo test` reads `release.yml`, so adding a job there without the pin turns the
  bump preflight red and no release starts at all. If your suite does the same, update it in the same
  change.

## What an attestation is worth

An attestation is an **unsigned record**: a JSON file any process on the machine can write, and
`cutver` verifies nothing about who produced it. It is only as trustworthy as the machine and the
repository that wrote it, which is why the directory is treated as an input and why a verdict for
another commit is refused rather than reused.

That is not the same thing as a **sigstore attestation or signature** — the `SHA256SUMS.bundle` a
release already carries. That one is cryptographic and checkable by a third party; a gate verdict is
not. Both are called "attestation" in this pipeline; when the word matters, name which one you mean.

## See also

- [`cutver gate attest`](../reference/cli-groups.md#cutver-gate-attest), [`cutver release publish`](../reference/cli.md#cutver-release-publish),
  and [`cutver gate`](../reference/cli.md#cutver-gate) for the flags on this page.
- [Release pipeline order](../internals/pipeline.md) for what runs before what.
