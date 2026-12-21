# Deterministic e2e rule suite — slice 1: catalog, coverage contract, machine-contract atoms

Branch `feat/deterministic-rule-suite`. A data-backed rule catalog under `rules/` whose coverage of the smallest
breakable atoms is derived from source and enforced by `tests/rule_suite_contract.rs`.

## Specs

- **S1** — «Necesito que determinemos una suite de reglas deterministas para cutver, que sean de todo tipo y excelentemente armadas.»
- **S2** — «Necesito que las reglas sean e2e, desde lo mínimo que pueda romper cualquier parte»
- **S3** — «Dale» — aprueba el diseño registrado en L4: regla observable, reproducible y ejecutada; capas A0–A3; diez tipos de regla; catálogo como dato con contrato de cobertura bidireccional; rebanada 1 acotada a catálogo + contrato + átomos A0 de contrato máquina.

## Tasks

- T1 | S1-S3 | inline | feature document, Engram mirror, visible todo | commit pended
- T2 | S2-S3 | inline | `rules/README.md`, `rules/machine-contract.toml`, `tests/rule_suite_contract.rs` | commit pended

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
