<!-- One pull request, one unit. Tick a box only when you can point at the evidence: an unticked box
     invites a question, and a ticked box without evidence spends the reviewer's attention twice.
     The sections above the checklist answer what changed, where the request came from, why this way,
     where it lives and what breaks if it ships wrong; the checklist is the evidence behind them.
     What each prompt is really asking for lives in the contributing guide; this file is only the
     prompt, kept short because a reviewer reads it in fifteen seconds or not at all. -->

## What changed

<One or two sentences: the behaviour before, the behaviour after, and the command that shows it.>

## The issue

`Closes #<number>`. When there is none — a typo, or a follow-up a reviewer asked for on another pull
request — write `none` and say where the request came from. An issue's answers are context this diff
does not repeat: the outcome the reporter wanted, the boundary they were asked about, the clause they
quoted, the check they said would have caught it. A reviewer who has to open another tab to find those
answers is reviewing two threads instead of one, and the form cost the reporter the same effort either
way.

## Why this way

<The decision, and the alternative that was rejected, with the reason it was rejected. Two sentences is
enough; silence is not. A diff shows what the code does and never why it does it that way, so a reviewer
who disagrees with the approach has nothing to disagree with and reviews the same code twice. Write
`mechanical` when the change has no design in it — a rename, a dependency bump, a typo — and say what
makes it one, because "obvious" is the answer that hides a decision.>

## Where it lives

<The surfaces this touches and who consumes each: the command, the flag, the configuration key, the
JSON field, the exit code, the page. A change that reaches a consumer the diff does not show — a message
mirrored in a second place, a generated file, a prompt another tool reads — names it here. That is the
class of change a compiler cannot find and a reviewer finds only if told where to look.>

## What breaks if this ships wrong

<The concrete failure, and how it is undone: revert, re-tag, `cutver release publish --resume --commit <sha>`,
restore the file. Write `nothing irreversible` when that is true — it is an answer, and it is the one
that lets a release go out on a Friday. A tag and a pushed commit outlive the pull request that caused
them, so those two are the cases worth a sentence rather than a shrug.>

## How a reviewer reproduces it

<One command, or one short sequence, that shows the behaviour — runnable in this tree as checked out.
The checklist asks whether a test failed first; this asks what a reviewer types to see the result
without reverse-engineering the diff. When the answer is "run the test named below", say that and name
it.>

## The five checks

- [ ] **The gate was run.** `sh scripts/check.sh` exited `0`, and its summary reads zero failed and zero *not run here*. A step this host could not run is reported there as not-run, never as a pass — if one is in that bucket, name it and say why the change is still safe, or run it somewhere it can.

- [ ] **The docs moved with the behaviour.** A new or changed surface sent me back to the pages that describe the flow *around* it, not only to its own reference row: a new flag changes what the first-run page recommends. That is the freshness half of the documentation rules, and shipping the reference row alone buys presence, not freshness.

- [ ] **The slice boundary is stated.** Either this diff sits inside 300–400 lines of effective change, or the section below says why it is one unit and where its reviewable slices are. That range is a target with an evidence rule attached, not a gate: the evidence is the paragraph, not a line count.

- [ ] **Every claim is verified.** Every command, number and behaviour named above was run in this tree, in this state. A claim nobody ran is a rumour, and a reviewer who has to check one is not reviewing the diff.

- [ ] **A test failed before the fix.** The body names the test that fails on the previous commit, and the command that shows it red. A change with no behaviour to test says so and why — "nothing to test" without that sentence is a claim nobody can check, and a test written after the code pins what it does instead of what it was supposed to do.

A change that alters something others consume — a flag's meaning, a config format, a JSON field, a promise a document makes — says so above and says what a reader upgrading across it has to do. A `minor` or `major` release fails until the commits of `<previous tag>..HEAD` declare what the release does about compatibility (#307); the declaration is a commit message, so it goes through the grammar in [the contributing guide's commits section](CONTRIBUTING.md#commits).

## The slice boundary, when the diff is past the target

<Delete this section inside 300–400 lines. Otherwise: why is this one unit, and where are the seams a
reviewer reads it along? A chain of pull requests is the sanctioned answer.>

## Required checks

Two contexts must be green before merge, by these exact names: `CI gate` and `Exactly one type label`.

**The label trap.** `gh pr create --label type:fix` creates the pull request first and applies the label
second, so a fresh pull request always shows a red `opened` run and a green `labeled` run — expected.
The latest run is the one that counts, so a `labeled` run that is still red means zero or two `type:*`
labels, and its message says which count it objects to.

The reasoning behind all of it — what the gate collapses, the budgets, the test policy — is in
[the contributing guide](CONTRIBUTING.md).
