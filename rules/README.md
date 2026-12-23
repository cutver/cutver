# The deterministic rule suite

This directory is cutver's rule catalog. Prose in `docs/` explains; a file here **states**. Every rule is
data so a test can check the catalog against the code that owns each surface.

## What a rule is

A rule is valid only when all three hold:

1. **Observable** — stated over the public interface only: `stdout`, `stderr`, exit code, `--json`, the file
   tree and Git objects. Never over an internal module.
2. **Reproducible** — the same input yields the same output bytes: fixed date, no network, no wall clock, no
   filesystem ordering. The test runs the same way twice on two independent fixtures.
3. **Executed** — an `enforced` rule names the e2e test that fails when the rule breaks. A rule without a test
   is a `target`: declared debt, and the first thing to fix.

A rule test asserts every observable effect: exit code, exact stdout, exact stderr, and that rejected input
leaves stored state unchanged. The one allowed normalization is the temporary-directory prefix.

## Catalog format

One TOML file per domain under this directory; each carries `domain` and one or more `[[rule]]` tables.
`tests/rule_suite_contract.rs` parses every file here and enforces the schema.

| Field | Values |
| :--- | :--- |
| `id` | Stable, never renumbered: `<area>.<subject>.<name>`, lowercase, dot-separated |
| `layer` | `A0` atom · `A1` edge (atom × route) · `A2` domain transition · `A3` flow invariant |
| `kind` | `existence` · `rejection` · `transition` · `determinism` · `atomicity` · `phase-order` · `resume` · `contract` · `compatibility` · `boundary` |
| `level` | `enforced` (gated by its test) or `target` (declared, awaiting evidence) — the `CONTRACT.md` scale |
| `statement` | One normative sentence, present tense, ending in a period |
| `surface` | The command, flag, key or field the rule speaks about |
| `covers` | Atom ids this rule pins; may be empty |
| `evidence` | `path::test_fn` for a test that exists; required when `enforced`, forbidden when `target` |

## Atom coverage is derived from source

An **atom** is the smallest shared input whose breakage reaches several routes. The contract test derives the
atoms from their single source of truth and fails when a derived atom has no rule covering it:

| Atom id | Derived from |
| :--- | :--- |
| `exit-code:<n>` | the Exit Codes table in `docs/reference/cli.md` |
| `failure-code:<string>` | `FailureCode::as_str` in `src/cli/machine.rs` |
| `schema-version:<n>` | `SCHEMA_VERSION` in `crates/cutver-core/src/contract.rs` |
| `config-table:<name>` | `ROOT_KEYS` in `crates/cutver-core/src/config/validation/keys.rs` |
| `config-key:<table>.<key>` | each `*_KEYS` slice in the same file |
| `manifest-kind:<kind>` | `ManifestKind` in `crates/cutver-core/src/config/types.rs` |

A new failure code, exit code or schema version therefore fails the build until a rule names it. Coverage
proves a rule exists; `level = "enforced"` proves a test pins it, and the gap between the two is the
catalog's visible debt. A code that never reaches an envelope — `external` and `open` — is covered by a
rule over what its path prints, and the statement says that no envelope is produced.

## Adding a rule

1. Write the e2e test first and watch it fail for the right reason.
2. Add the `[[rule]]` entry with that `evidence` and promote it to `enforced`.
3. Run `cargo test --test rule_suite_contract`; the contract rejects an unknown atom, an id that breaks the
   pattern, or an evidence path whose function is missing.
