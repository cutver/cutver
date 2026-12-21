# Deterministic e2e rule suite — slice 1: catalog, coverage contract, machine-contract atoms

Branch `feat/deterministic-rule-suite`. A data-backed rule catalog under `rules/` whose coverage of the smallest
breakable atoms is derived from source and enforced by `tests/rule_suite_contract.rs`.

## Specs

- **S1** — «Necesito que determinemos una suite de reglas deterministas para cutver, que sean de todo tipo y excelentemente armadas.»
- **S2** — «Necesito que las reglas sean e2e, desde lo mínimo que pueda romper cualquier parte»
- **S3** — «Dale» — aprueba el diseño registrado en L4: regla observable, reproducible y ejecutada; capas A0–A3; diez tipos de regla; catálogo como dato con contrato de cobertura bidireccional; rebanada 1 acotada a catálogo + contrato + átomos A0 de contrato máquina.

## Tasks

- T1 | S1-S3 | inline | feature document, Engram mirror, visible todo | 45b0b0e
- T2 | S2-S3 | inline | `rules/README.md` (45b0b0e), `rules/machine-contract.toml` + `tests/rule_suite_contract.rs` | ebaae04
- T3 | S2-S3 | inline | promote the six target failure-code rules to enforced with e2e evidence (`tests/e2e_rule_machine_contract.rs`, catalog) | 7af1e05
- T4 | S2-S3 | worker (tests/catalogs) + parent (derivation fix) | A0 config and manifest-kind atoms: `rules/config.toml`, `rules/manifests.toml`, `tests/e2e_rule_config.rs`, `tests/e2e_rule_manifests.rs`, derivation in `tests/rule_suite_contract.rs` | 1a34b54

## Log

- L1 (user): «Necesito que determinemos una suite de reglas deterministas para cutver, que sean de todo tipo y excelentemente armadas.»
- L2 (user): «Necesito que las reglas sean e2e, desde lo mínimo que pueda romper cualquier parte»
- L3 (user): «Dale»
- L4 (design accepted by S3): a rule is valid only when it is (a) observable on the public interface —
  stdout, stderr, exit code, `--json`, file tree, Git objects — (b) reproducible byte-for-byte from the same
  input, and (c) executed by a named e2e test; layers: A0 atoms (shared inputs that break several routes at
  once), A1 edges (atom x route), A2 domain transitions, A3 flow invariants; kinds: existence, rejection,
  transition, determinism, atomicity, phase-order, resume, contract, compatibility, boundary; the catalog is
  data under `rules/`, one TOML per domain, with a two-way coverage contract derived from source like
  `tests/freeze_scope_list.rs` derives `CONTRACT.md`; levels mirror `CONTRACT.md`: `enforced` (gated by its
  test) and `target` (declared, awaiting evidence); slice 1 = catalog + coverage contract + A0 machine-contract
  atoms.
- L5 (parent scope note): slice 1 declares every derived atom; the six failure codes no test pins today
  (doctor, changelog_check, external, open, plugin, report) enter as `target` rules so the debt is named, and
  promoting them to `enforced` is the next feature slice, not this one.
- L6 (evidence, parent): `cargo test --test rule_suite_contract` 4 passed; RED observed when the `failure-code:report` coverage was removed (the contract failed naming that atom); `source_line_budget`, `ci_workflow_contract` and `freeze_scope_list` all green.
- L7 (user): «Dale» — aprueba la rebanada 2: promover a `enforced` las seis reglas `target` de códigos de fallo (doctor, changelog_check, external, open, plugin, report) con evidencia e2e.
- L8 (evidence, parent): `cargo test --test e2e_rule_machine_contract` 4 passed (`doctor`, `changelog_check`, `plugin`, `report` each reach a one-line envelope with its exact `error.code`); `external` and `open` are internal-only (`wants_machine` is false for them), so their rules were rewritten to the observable human-path behavior and pinned by `tests/e2e_external.rs::test_e2e_external_subcommand_not_found` and `tests/e2e_open.rs::test_open_missing_remote_fails_cleanly`. `rule_suite_contract` 4 passed, `source_line_budget` 8 passed, `ci_workflow_contract` 8 passed. No `target` rules remain in the catalog.
- L9 (user): «Dale» — aprueba la rebanada 3: átomos A0 de configuración y manifiestos (clave desconocida, conjuntos cerrados de claves por tabla y los `kind` `regex`, `plugin`, `template` con evidencia e2e).
- L10 (evidence, parent): `rule_suite_contract` 4/4, `e2e_rule_config` 5/5, `e2e_rule_manifests` 6/6 (the plugin kind test is `#[cfg(unix)]` and does not run on Windows), `source_line_budget` 8/8, `ci_workflow_contract` 8/8. Catalog now holds 40 rules, all `enforced`, zero `target`: derived atoms cover 12 config tables, every closed `*_KEYS` key set, and the 7 manifest kinds. Worker adapted two fixtures only (artifact needs `glob`; preflight plan needs a changelog); the parent fixed `manifest_kind_atoms()` to read only 4-space-indented variant declarations.
- L11 (user): «Cuando termines este slice cierra por ahora» — slice 3 is the last slice of this feature for now; later slices (A1 CLI/env atoms, A3 flow invariants) stay unwritten.
