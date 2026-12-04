# Feature: `contract-creator` transversal skill

Extract the enforceable-rules discipline from `CONTRACT.md` into a portable skill that works in any
repository, any stack and any agent. Delivered to the global skills directory:
`C:\Users\Admin\.agents\skills\contract-creator\` — 17 files, 2.643 lines, validator PASS from there.

## Specs

- **S1** Transversal to the agent, not only to the project: «Esta skill debe ser completamente transversal, no solo al proyecto, stack, también al agente, no todo trabajan con gentle'shell.» No harness-specific vocabulary (no ODD, no `todo`, no memory tool names, no "Gentle Shell").
- **S2** Stack profiles, the most relevant: «Debe tener perfiles, rust, go, ts, js, python, .net, es decir, los más relevante» — one file per stack, conforming to one profile contract.
- **S3** Purpose: «la skill contract-creator debe ser el mejor recurso que deba tener una persona para que su agente no tenga deriba de como se trabaja» — the generated contract must be enforceable, not aspirational.
- **S4** Preflight on missing document: «con prefligh si no existe el CONTRACT.md».
- **S5** Detection before questioning: «debe detectar el stack, y de qué trata».
- **S6** Adaptive questionnaire with recommendations and justification: «y en base a eso preparar un breve cuestionario que el agente debe hacerle al humano con recomendaciones y su jjustificación».
- **S7** Origin: `CONTRACT.md` is the reference implementation; the new artifact must be «una skill transversal al proyecto, al stack, al lengua etc».

## Tasks

| ID | Spec | Route | What |
| :--- | :--- | :--- | :--- |
| T1 | S1, S3, S7 | parent | `SKILL.md`: doctrine in compressed form, activation, hard rules, decision gates, execution steps, output contract |
| T2 | S3, S7 | parent | `references/doctrine.md`: the fourteen portable principles, each with the failure it prevents |
| T3 | S4, S5 | parent | `references/preflight.md`: existence gate, stack detection by evidence, purpose detection, irreversible-effect scan, checker inventory |
| T4 | S6 | parent | `references/questionnaire.md`: at most two rounds, each question with a default recommendation and its justification |
| T5 | S1, S3 | parent | `references/audit.md` + `references/profile-contract.md` + `assets/CONTRACT.template.md` |
| T6 | S2 | workers | six stack profiles: rust, go, typescript, javascript, python, dotnet |
| T7 | S1-S7 | parent | verification: profile contract compliance on all six, no harness vocabulary, no invented checker commands, cross-links resolve |
| T8 | S3 | parent | `references/currency.md` + doctrine D15-D18: the repository outranks the profile, legacy→successor catalogue, revisit triggers instead of a date stamp |
| T9 | S1 | parent | `references/install.md`: minimal working set, degradation rule, per-agent-family install, four-step acceptance run |
| T10 | S3, S7 | parent | `references/worked-example.md`: the existing contract as an end-to-end case with real checkers |
| T11 | S3 | parent | `assets/validate-skill.sh`: the profile contract and the doctrine's currency rule as an executable acceptance check |

## Log

- **L1** (user): «El @CONTRACT.md me parece una de las mejores cosas que hecho para flujos agenticos estrictamente dirigidos, he llegado ala conclusión que lo ideal sería convertirlo en una skill transversal al proyecto, al stack, al lengua etc, que piensas?»
- **L2** (user): «Esta skill debe ser completamente transversal, no solo al proyecto, stack, también al agente, no todo trabajan con gentle'shell. Debe tener perfiles, rust, go, ts, js, python, .net, es decir, los más relevante, la skill contract-creator debe ser el mejor recurso que deba tener una persona para que su agente no tenga deriba de como se trabaja, con prefligh si no existe el CONTRACT.md, debe detectar el stack, y de qué trata y en base a eso preparar un breve cuestionario que el agente debe hacerle al humano con recomendaciones y su jjustificación»
- **L3** (decision, parent): the artifact was first authored at `.agents/skills/contract-creator/` inside this repository so it was reviewable in git; installing it user-globally was the human's call. Artifacts are written in English per repository convention. No commits: the working tree carries unrelated in-flight work on `feat/449-policy-skeleton`.
- **L11** (decision, user + installed, parent): «la skill es global». Installed at `C:\Users\Admin\.agents\skills\contract-creator\` (17 files, 2.643 lines) and the in-repository copy was **removed**, because the skill's own `install.md` says one home per skill and two copies drift. The repository copy was never committed, so nothing was lost; the feature record stays here as the only repository artefact. Consequences: the `.agents/skills/` directory keeps only the `cutver-*` skills synced from GitHub by `skills-lock.json`, and the global directory keeps the method.
- **L4** (decision, parent): the stack profiles are authored by parallel writers with disjoint surfaces against one `profile-contract.md`, because six independent units each exceeding a subagent start is a writer-rule condition.
- **L5** (requirement, user): «QUE MÁS SE LE PUEDE HACER PARA QUE SEA LA SKILL DEFINITIVA Y NO TRABAJE CON COSAS ANTIGUAS DEL STACK DEL USUARIO, ETC» — the answer is currency as a mechanism, not more prose: `currency.md`, the `## Currency` section per profile, doctrine D15-D18, the `## Provenance` block in the generated contract, `install.md` for agent-independence.
- **L6** (decision, parent): the profile length budget moved from 110-180 to **120-260 lines, skeleton included**. Merit: eleven mandated sections plus a runnable derived-check skeleton do not fit in 180 without deleting mechanism. Written into `profile-contract.md` rule 5 and its checklist before reading the results back, so the number was not fitted to the output.
- **L7** (evidence, parent): the acceptance check was itself defective once — `grep -F "## Gates"` matched a deeper `### …` subheading and reported eight false order failures. Fixed to an anchored `awk` match; a validator that cries wolf is turned off within a week.
- **L8** (evidence, workers): the Go and Python skeletons were extracted and **executed** in scratch modules, not merely read. Go proved both failure modes (a 402-line outlier, a stale allowance entry). Python's execution found a real Windows defect in its own guard — unlinking a still-open temp file raised `PermissionError` — which was fixed and re-verified before delivery.
- **L9** (verification, T7): `bash assets/validate-skill.sh` → PASS. Six profiles at 203-260 lines, twelve sections in order each, 9-10 legacy→successor rows each, every cross-link resolves, no harness term. The repository's affected suites were run and stayed green: `cargo test --test documentation_examples --test ci_workflow_contract --test cli_reference_parity` → 12 passed. Command audit over all six profiles found no invented flag; `npx publint`, `@arethetypeswrong/cli --pack`, `cargo public-api`, `go env GOMOD`, `yarn install --immutable`, `uv lock --check` are real and current.
- **L10** (residual, not verified): the .NET and TypeScript/JavaScript derived-check skeletons were syntax-checked but never compiled or executed — no .NET, Node or ts-morph toolchain in this workspace. `mypy --warn-unused-ignores`, `ignore-without-code`, `pip-audit`, `uv lock --check`, pylint `C0302`, `pytest-socket`, `pytest-randomly`, `dotnet package list` and `dotnet_public_api_analyzer.require_api_files` are named with a `--help` hedge. Prose truth remains `Judgement`: the validator holds structure, not accuracy.
