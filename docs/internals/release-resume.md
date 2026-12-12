# Resuming a Closing Phase

> Outcome first: an attestation is both the run's record that a step completed and the repair handle for
> the step that did not. `cutver release publish --resume` reads that record, repeats only what is
> harmless to repeat, runs the `[publish] commands` entry nothing attests and names it, and refuses
> everything the record contradicts. The flag itself and its table row live in the
> [`cutver release publish` reference](../reference/cli.md#cutver-release-publish).

## What the closing phase records

The closing phase attests its own work, so a resume has evidence to read that no human produced:

- **`publish-<n>`**, for the release commit, written the moment `[publish].commands` entry `n` exits `0`
  and **before entry `n+1` starts**. An entry that fails attests nothing, and neither does an entry the
  failure kept from running.
- **`post-release`**, for the release commit, written after a successful `on_post_release` dispatch.
  The draft release object is created by the plugin and nothing in the binary can query it, so this
  record is the only release-object evidence the run can produce.

Both go through the same writer `cutver gate attest` uses (`crates/cutver-core/src/config/gates/store.rs`),
into `[gates] dir` — one JSON object per gate, `schemaVersion` first. The directory is an input the
closing phase declares to the clean-tree guard, so the record it writes does not turn the worktree
dirty. The identity is the entry's 1-based position in declaration order; the index is stable because
the list lives in `cutver.toml` and reordering it is a config change a reviewer sees.

Recording a verdict by hand is therefore not a second mechanism: `cutver gate attest publish-2 --commit <sha>`
is how a human says a step landed outside the run, and a resume reads it exactly like the run's own
record.

**One `post-release` record covers every plugin.** The dispatch is attested once, after all of them
returned, so with two `on_post_release` plugins where the second fails, the record is absent and the
next resume dispatches both again — one of them arbitrary code that already ran, which is the repeat
the S6 rule exists to avoid. Per-plugin records (`post-release-<plugin>`) would close it and are not
built yet; the repair today is to record the dispatch by hand once the remaining plugin really ran
(`cutver gate attest post-release --commit <sha> --conclusion success`), which makes the next resume
leave all of them alone.

## What `--resume` does

Nothing else persists a run record, so a resume reads the repository for its plan: the release tag here
and on the remote, and the attestations above. Within that evidence:

- **It repeats the steps that are harmless to repeat** — creating a tag that is absent, pushing it,
  moving the floating major tag, verifying the gates read-only.
- **It runs from the first `[publish] commands` entry nothing attests** — reading the attested prefix as
  steps it must not repeat, never as an authorization to skip the rest. The outcome tree names that
  entry, the command it spells, and the fact that nothing attested it. Each entry it runs is attested
  as it exits `0`, so a second resume repeats none of them.
- **It dispatches `on_post_release`** when `post-release` is unattested and every `[publish] commands`
  entry is attested. A plugin the channel attests is left alone, and the tree names it.
- **A dry run writes nothing and attests nothing**, and reports the plan the real resume would follow.

## What `--resume` refuses

It refuses, naming the step and the evidence it found, whenever the repository says this is not the
release it continues:

- **no `--commit`** — a resume cannot re-identify the release it continues, which is why the flag
  requires the commit rather than guessing at `HEAD`;
- **`--commit` is not `HEAD`** — the release moved on, and the same rule a plain `cutver release publish`
  applies stands here;
- **the version the manifests declare at `HEAD` does not produce `--tag`** — the same derivation a plain
  `cutver release publish` performs;
- **the local or the remote tag `--tag` points at another commit** — a tag naming a different commit is
  a different release, so repeating a step over it would rewrite something this run did not do;
- **the `publish-<n>` records are not a contiguous prefix** — `publish-3` attested while `publish-2` is
  not is this program's own bookkeeping defect, not a state a release is resumed from: only the closing
  phase writes those records, in declaration order, so a hole means the record and the run disagree and
  the rest cannot be executed on a guess. Repair it by deleting the stray record or by attesting the
  missing entry, then resume again.

A refusal names the evidence, and writes, tags, pushes and executes nothing. A resume whose steps are
all already in place exits `0`, reports itself as `Resumed` rather than `Published`, and leaves the tag
and the remote exactly as they were.

## What a resume still cannot finish

The asset upload and the package promotion are CI's steps (`.github/workflows/release.yml`), and the
binary cannot resume them. `post-release` records that the plugin dispatch ran — which is what creates
the draft — not that the upload landed or that the draft was promoted. When those steps fail, re-run
them; that is the residual stated in [Pipeline Execution](pipeline.md), and it is finished by CI, never
by cutting the release again. The dispatch record is also all-or-nothing across plugins, as stated
above: a workspace whose plugins fail one at a time repairs that by attesting the dispatch by hand,
not by expecting the resume to know which plugin already ran.
