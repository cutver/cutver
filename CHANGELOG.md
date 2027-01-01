# Changelog

All notable changes to this project are documented in this file.
Format based on [Keep a Changelog](https://keepachangelog.com).

## cutver-v2.5.0-rc.1 — 2027-01-01

### ✨ Features
- **platform**: hexagonal ports, CutverEngine, xtask codegen, MCP parity, Larimar CLI, and check.v1/publish.v1 in [#569](https://github.com/cutver/cutver/pull/569) ([792eac9](https://github.com/cutver/cutver/commit/792eac92760d5d30ebdab331eedd36beebdaa9b5)) by @Row0902
- **platform**: ship Waves 1-4 core ports, CLI nouns, and workspace API gates in [#568](https://github.com/cutver/cutver/pull/568) ([f6688ed](https://github.com/cutver/cutver/commit/f6688ed77507a1ce825d82cef74bfca34a33ec13)) by @Row0902

### 🐛 Fixes
- **ci**: pin cosign-installer@v4.1.4, pin setup@v1.6.0, and revert unfinished 2.5.0-rc.1 bump in [#572](https://github.com/cutver/cutver/pull/572) ([f83be35](https://github.com/cutver/cutver/commit/f83be35163319c7f8553c9da63ef0c4645cc4c4a)) by @Row0902
- **ci**: fix release-smoke path, enable Ed25519 signed gates, and sync API snapshots in [#571](https://github.com/cutver/cutver/pull/571) ([e91b3bb](https://github.com/cutver/cutver/commit/e91b3bbdb2753e6a1a309661d29b70bc6687dfef)) by @Row0902

### 🔄 Refactoring
- **workspace**: move root CLI crate into crates/cutver-cli in [#567](https://github.com/cutver/cutver/pull/567) ([a34eda0](https://github.com/cutver/cutver/commit/a34eda076000927175e3dd56cd99155217e318b4)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v2.4.0...cutver-v2.5.0-rc.1](https://github.com/cutver/cutver/compare/v2.4.0...cutver-v2.5.0-rc.1)
## v2.4.0 — 2026-12-29

### ✨ Features
- **plugin**: discover registry plugins dynamically via index.json in [#554](https://github.com/cutver/cutver/pull/554) ([2b90e00](https://github.com/cutver/cutver/commit/2b90e004c2cd96b7cb61751c513959ff264e6924)) by @Row0902
- **plugin**: add cutver plugin schema and pin cutver-pdk API signatures in [#553](https://github.com/cutver/cutver/pull/553) ([72b46be](https://github.com/cutver/cutver/commit/72b46be7d425169fc677dabcc1055e5feed81ed2)) by @Row0902
- **hooks**: expand shell hooks and lifecycle.v1 events across the two-phase pipeline in [#552](https://github.com/cutver/cutver/pull/552) ([7d79f4c](https://github.com/cutver/cutver/commit/7d79f4c574dce2e4767180a97b80f21e7973e04f)) by @Row0902
- **release**: add forge.v1 capability, release notes-sync, and Summary.notes (ADR-0014) in [#551](https://github.com/cutver/cutver/pull/551) ([3e75618](https://github.com/cutver/cutver/commit/3e7561804c0ed7f5d0318da08e7fdc80d4959066)) by @Row0902
- **workspace**: add Node, Python, and Go built-in workspace adapters in [#548](https://github.com/cutver/cutver/pull/548) ([8fdda12](https://github.com/cutver/cutver/commit/8fdda12dffc661a9942769757939219ce784a3b4)) by @Row0902
- **workspace**: add ADR-0017 phase 3 independent per-package releases in [#542](https://github.com/cutver/cutver/pull/542) ([1180e05](https://github.com/cutver/cutver/commit/1180e05d8df0273f9258783cb0c30b548b457a12)) by @Row0902
- **workspace**: add ADR-0017 phase 2 atomic dependency cascade in [#541](https://github.com/cutver/cutver/pull/541) ([2bd11f2](https://github.com/cutver/cutver/commit/2bd11f21fb621d44aff28b82755deedc9fe52f0b)) by @Row0902
- **workspace**: add ADR-0017 phase 1 dependency graph and guards in [#540](https://github.com/cutver/cutver/pull/540) ([033fd94](https://github.com/cutver/cutver/commit/033fd9496d20a06d2aec4ab71fb9b914c1f09a1a)) by @Row0902
- **plan**: emit releasable, tag_prefix, and notes_path in plan --json in [#536](https://github.com/cutver/cutver/pull/536) ([0ec67f2](https://github.com/cutver/cutver/commit/0ec67f21b922d06c2ad7464849f10e675c394f82)) by @Row0902
- **mcp**: adopt rmcp 3.17.1 with MCP 2026-07-28 and legacy compatibility in [#532](https://github.com/cutver/cutver/pull/532) ([41396fc](https://github.com/cutver/cutver/commit/41396fcb7cd33723323fc357cf71f533e9880020)) by @Row0902
- **mcp**: enforce cross-process per-root mutation locks via OS file locks in [#530](https://github.com/cutver/cutver/pull/530) ([3deb901](https://github.com/cutver/cutver/commit/3deb901169f1ddaa043183e86811dda467272081)) by @Row0902

### 🐛 Fixes
- **ci**: update cutver-mcp smoke handshake for rmcp 3.17.1 and revert unfinished v2.4.0 bump in [#560](https://github.com/cutver/cutver/pull/560) ([08c9df4](https://github.com/cutver/cutver/commit/08c9df4f158f2ab625a74ed04d0d6cf71a2bccf4)) by @Row0902

### 📚 Documentation
- **readme**: refresh README for v2.4.0 and link governance in [#558](https://github.com/cutver/cutver/pull/558) ([306fbd1](https://github.com/cutver/cutver/commit/306fbd1b49f9a1c862d15fb54485c35451c87ced)) by @Row0902
- **release**: add v2.4.0 release notes in [#557](https://github.com/cutver/cutver/pull/557) ([fe9994b](https://github.com/cutver/cutver/commit/fe9994b10d2b12606bf24779664f596db5ee6f8a)) by @Row0902
- **brand**: align official insignia and README mark with Larimar palette in [#534](https://github.com/cutver/cutver/pull/534) ([36a618b](https://github.com/cutver/cutver/commit/36a618bbb8e9ea2a3ed3200ebde070d9c356ce6c)) by @Row0902
- **reference**: define ecosystem versioning policy in [#533](https://github.com/cutver/cutver/pull/533) ([59069c5](https://github.com/cutver/cutver/commit/59069c5e375390fd6e0bad019660260a4ffead9d)) by @Row0902
- **cutver-mcp**: update mutating tool count doc comment to 11 in [#527](https://github.com/cutver/cutver/pull/527) ([6699ee5](https://github.com/cutver/cutver/commit/6699ee5398a0a361c2704071058c476306c3d818)) by @Row0902

### 🛠️ Maintenance
- **release**: sign release commits and tags with dedicated SSH key in [#559](https://github.com/cutver/cutver/pull/559) ([75cb733](https://github.com/cutver/cutver/commit/75cb733d2fa88df3eb655112ec15592c66b3f02d)) by @Row0902
- **dist**: migrate Scoop and Homebrew distribution to cutver org in [#528](https://github.com/cutver/cutver/pull/528) ([55075ca](https://github.com/cutver/cutver/commit/55075ca3f3dac8437f8736289ac85e59838f1150)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v2.3.0...v2.4.0](https://github.com/cutver/cutver/compare/v2.3.0...v2.4.0)
## v2.3.0 — 2026-12-25

### ✨ Features
- **workspace**: add [workspace] versioning, manifest globs, and Cargo workspace inheritance (ADR-0013) in [#522](https://github.com/cutver/cutver/pull/522) ([33df15b](https://github.com/cutver/cutver/commit/33df15baa7b2d30ce26400fad9385c6c3bc2aa52)) by @Row0902
- **release**: add validated custom prerelease channels and cutver release promote (ADR-0012) in [#520](https://github.com/cutver/cutver/pull/520) ([9d556a1](https://github.com/cutver/cutver/commit/9d556a18f8d1f5f84099de4b8072976343ee8d55)) by @Row0902

### 📚 Documentation
- redesign README and refresh v2.3.0 release notes in [#526](https://github.com/cutver/cutver/pull/526) ([f11999f](https://github.com/cutver/cutver/commit/f11999f9ad8a99d02e42823b26207d37574ab753)) by @Row0902
- **contract**: evolve Pillar VII and add capability ADRs 0014-0019 in [#524](https://github.com/cutver/cutver/pull/524) ([5f7270c](https://github.com/cutver/cutver/commit/5f7270c2e6a67e0803c29a0bf7ae67fb67ae7330)) by @Row0902

### 🛠️ Maintenance
- skip heavy OS runners on docs-only pull requests in [#525](https://github.com/cutver/cutver/pull/525) ([7fe2eb1](https://github.com/cutver/cutver/commit/7fe2eb1e47808c04b9c44cc0fad658d02306d11f)) by @Row0902
- **publish**: verify full workspace in publish dry-run in [#523](https://github.com/cutver/cutver/pull/523) ([f0767f1](https://github.com/cutver/cutver/commit/f0767f136c4ca354c5c4abd78f6b4156cc0233be)) by @Row0902
- **deps**: update workspace dependencies to latest stable versions in [#521](https://github.com/cutver/cutver/pull/521) ([135c1cd](https://github.com/cutver/cutver/commit/135c1cde7888fc19a5898062fc9d3ae3871fb7ff)) by @Row0902
- **rules**: add the deterministic e2e rule suite with source-derived atom coverage in [#519](https://github.com/cutver/cutver/pull/519) ([f14560f](https://github.com/cutver/cutver/commit/f14560f3855572e92a65bfb17957479e073a6a4a)) by @Row0902
- **skills**: sync Cutver 2.2 skills (v1.1.0) and v2.2.0 post-release notes in [#518](https://github.com/cutver/cutver/pull/518) ([0cbd85a](https://github.com/cutver/cutver/commit/0cbd85aa86ac88d0297395e38ebafc858f6026f8)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v2.2.0...v2.3.0](https://github.com/cutver/cutver/compare/v2.2.0...v2.3.0)
## v2.2.0 — 2026-12-17

### ✨ Features
- **mcp**: expose no_push on release_bump and add v2.2.0 release notes in [#517](https://github.com/cutver/cutver/pull/517) ([465bd10](https://github.com/cutver/cutver/commit/465bd10f3150cda4dd7de6384c5cf76c333d0b99)) by @Row0902
- **cli**: add --no-push to release bump --defer-publish in [#514](https://github.com/cutver/cutver/pull/514) ([9776379](https://github.com/cutver/cutver/commit/9776379e431fef950d0f1fe6140fec8853afd01d)) by @Row0902
- **release**: package and smoke cutver-mcp alongside cutver across all targets in [#512](https://github.com/cutver/cutver/pull/512) ([d4cf710](https://github.com/cutver/cutver/commit/d4cf7107346e3219672c6415fd2263abab529b4d)) by @Row0902
- **mcp**: add per-root non-blocking locks and concurrent stdio dispatch in [#511](https://github.com/cutver/cutver/pull/511) ([51b8bdd](https://github.com/cutver/cutver/commit/51b8bdda2a9e5b3b671f78f7f380006ef97f9af6)) by @Row0902
- **mcp**: add mutating tools gated by elicitation/create authorization in [#510](https://github.com/cutver/cutver/pull/510) ([cc08a03](https://github.com/cutver/cutver/commit/cc08a03e68937107703105cbbc57e906f89fa6bb)) by @Row0902
- **mcp**: add read-only cutver-mcp stdio adapter in [#509](https://github.com/cutver/cutver/pull/509) ([e163f43](https://github.com/cutver/cutver/commit/e163f43bba94872fe97eac8f76fa580d8b1bae91)) by @Row0902
- **cli**: isolate child stdout in --json and refuse --notes-file - in publish --json in [#507](https://github.com/cutver/cutver/pull/507) ([61de783](https://github.com/cutver/cutver/commit/61de783e94eb5a62896e29a55d6affe84d173e80)) by @Row0902

### 📚 Documentation
- **release-pr**: add Release PR workflow guide and accept ADR-0011 in [#516](https://github.com/cutver/cutver/pull/516) ([cac7ad7](https://github.com/cutver/cutver/commit/cac7ad7fcbde8d076815960470e2af17b26225b4)) by @Row0902
- **mcp**: document cutver-mcp, accept ADR-0010, and add binary E2E release proof in [#513](https://github.com/cutver/cutver/pull/513) ([c1d2928](https://github.com/cutver/cutver/commit/c1d292825629bec65c805c7e59e29677e7861114)) by @Row0902
- **odd**: design cutver-pr (ADR-0011) and sequence it after cutver-mcp in [#506](https://github.com/cutver/cutver/pull/506) ([e612784](https://github.com/cutver/cutver/commit/e6127849a3f6b180e4be63735e29a8d16b9b04c6)) by @Row0902
- **readme**: reframe overview around cutver 2.x capabilities in [#503](https://github.com/cutver/cutver/pull/503) ([2bbcc46](https://github.com/cutver/cutver/commit/2bbcc4657306e15ee034696883820e4f618b437e)) by @Row0902

### 🛠️ Maintenance
- **release**: pin release_notes seeding and compatibility checks for --no-push in [#515](https://github.com/cutver/cutver/pull/515) ([50e0b5f](https://github.com/cutver/cutver/commit/50e0b5f511969219d85f622f8a804144fc5c1a7f)) by @Row0902
- **engine**: classify the MCP layer in engine_surface and forbid engine/CLI coupling in [#508](https://github.com/cutver/cutver/pull/508) ([923ee10](https://github.com/cutver/cutver/commit/923ee102e2f08a3205e3edb09904d8ac85dddf48)) by @Row0902
- **release**: build macos x86_64 on macos-15-intel to avoid dual arm64 queue in [#504](https://github.com/cutver/cutver/pull/504) ([b0f9002](https://github.com/cutver/cutver/commit/b0f90021b70b90a334bce57bb61b51e70500ac55)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v2.1.0...v2.2.0](https://github.com/cutver/cutver/compare/v2.1.0...v2.2.0)
## v2.1.0 — 2026-12-16

### ✨ Features
- **cli**: let a machine read the release record it would apply in [#497](https://github.com/cutver/cutver/pull/497) ([4d737dc](https://github.com/cutver/cutver/commit/4d737dc8b3078d3453a673a9c5552680f9b58abf)) by @Row0902
- **engine**: pin cutver-core's public surface in a committed snapshot in [#493](https://github.com/cutver/cutver/pull/493) ([8cef9c2](https://github.com/cutver/cutver/commit/8cef9c2fc26630307f60c4800068e28825c70260)) by @Row0902
- **ci**: name the stale lock before any --locked command in [#491](https://github.com/cutver/cutver/pull/491) ([3a3c207](https://github.com/cutver/cutver/commit/3a3c207bde975b1bed11b8e76e996c1750a4d62b)) by @Row0902

### 🐛 Fixes
- **release**: finish a closing phase instead of stranding it in [#495](https://github.com/cutver/cutver/pull/495) ([d518732](https://github.com/cutver/cutver/commit/d518732f44d83deebab3e307861df65da149e0d1)) by @Row0902
- **git**: quote the remote's own words when a push is refused in [#492](https://github.com/cutver/cutver/pull/492) ([43bbb8e](https://github.com/cutver/cutver/commit/43bbb8eb04cb3e3439babe1533ace7d93f316c60)) by @Row0902

### 📚 Documentation
- **release**: write the 2.1.0 release notes in [#502](https://github.com/cutver/cutver/pull/502) ([f40555d](https://github.com/cutver/cutver/commit/f40555ddb6ecb26be355e3a5f61084bbbbf6513d)) by @Row0902
- **mcp**: design the sibling server and plan the work in [#496](https://github.com/cutver/cutver/pull/496) ([347c058](https://github.com/cutver/cutver/commit/347c058cd0101c8f53d5b2b1a0e546ad7cfb51c1)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v2.0.0...v2.1.0](https://github.com/cutver/cutver/compare/v2.0.0...v2.1.0)
## v2.0.0 — 2026-12-09

> [!WARNING]
> **Breaking changes**

> - **cli**: group every first-level command under a noun in [#484](https://github.com/cutver/cutver/pull/484) ([4839f95](https://github.com/cutver/cutver/commit/4839f957d26d56962b9fd210b2967146eb2dd928)) by @Row0902
>   > **Migration**: the first-level commands `bump`, `plan`, `publish`, `init`,

### 🐛 Fixes
- **cli**: spell the new tree in the engine's refusal remedies in [#485](https://github.com/cutver/cutver/pull/485) ([2407160](https://github.com/cutver/cutver/commit/240716023588e806226007874d7c1d006c406577)) by @Row0902
- **plugin**: read a document once per doctor run in [#474](https://github.com/cutver/cutver/pull/474) ([97f2b99](https://github.com/cutver/cutver/commit/97f2b9960c8582c0199892bc91f978e6f93bc869)) by @Row0902
- **bump**: take the release date from the caller instead of the clock in [#472](https://github.com/cutver/cutver/pull/472) ([99b708a](https://github.com/cutver/cutver/commit/99b708accac910260f2f2a9bdbd8710a3d6abfca)) by @Row0902

### 📚 Documentation
- **release**: say the signing is deferred in the 2.0.0 notes in [#488](https://github.com/cutver/cutver/pull/488) ([7592cc1](https://github.com/cutver/cutver/commit/7592cc1a6354c265ae64af47336ba363dec52b97)) by @Row0902
- **adr**: defer ADR-0009 and record what the sigstore spike measured in [#487](https://github.com/cutver/cutver/pull/487) ([e3b3b70](https://github.com/cutver/cutver/commit/e3b3b70f75255125037938357dd1443b74205e9f)) by @Row0902
- **release**: write the 2.0.0 notes for the command taxonomy in [#486](https://github.com/cutver/cutver/pull/486) ([962f6cd](https://github.com/cutver/cutver/commit/962f6cd73323931b4c9564055c40383f49760aba)) by @Row0902
- **adr**: record the command taxonomy and the attestation signing design in [#483](https://github.com/cutver/cutver/pull/483) ([0b8069b](https://github.com/cutver/cutver/commit/0b8069b1fd1bc38b772d6a6d4ba197f05277e20a)) by @Row0902
- **odd**: propose the gates the 1.0.x cycle found missing in [#481](https://github.com/cutver/cutver/pull/481) ([8c0adf0](https://github.com/cutver/cutver/commit/8c0adf099b331987d030681aaf547bace5e0e7df)) by @Row0902
- **release**: write the 1.0.1 notes in [#477](https://github.com/cutver/cutver/pull/477) ([3e02aa7](https://github.com/cutver/cutver/commit/3e02aa7b3310af41f8b7c459794ec76acd95cabb)) by @Row0902
- **odd**: close the 1.0.x stabilization cycle in [#476](https://github.com/cutver/cutver/pull/476) ([239f3ce](https://github.com/cutver/cutver/commit/239f3ce27fa60d48bac34f7322079ada5ac07f45)) by @Row0902

### 🛠️ Maintenance
- **release**: revert v1.0.1 to 1.0.0 in [#482](https://github.com/cutver/cutver/pull/482) ([bfe401a](https://github.com/cutver/cutver/commit/bfe401a743711bc10372826e2d5f0e6045954890)) by @Row0902
- **release**: revert the manual 1.0.1 bump in [#480](https://github.com/cutver/cutver/pull/480) ([f09d8fa](https://github.com/cutver/cutver/commit/f09d8fa7a2de1cf16d40b7e61e09a1bc6b2470b9)) by @Row0902
- **needs**: prove a need unmet with a variable the host cannot export in [#478](https://github.com/cutver/cutver/pull/478) ([d63511b](https://github.com/cutver/cutver/commit/d63511b32bf53525ecdfcd9f0e2d96d09998d342)) by @Row0902
- **changelog**: pin that a plugin-shaped entry is found again in [#475](https://github.com/cutver/cutver/pull/475) ([f44b89a](https://github.com/cutver/cutver/commit/f44b89a51533ec563a63b3963d2606e1eaa925d2)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v1.0.0...v2.0.0](https://github.com/cutver/cutver/compare/v1.0.0...v2.0.0)
## v1.0.0 — 2026-12-06

> [!WARNING]
> **Breaking changes**

> - **config**: execute the announced removal and make the 1.0.0 body true in [#469](https://github.com/cutver/cutver/pull/469) ([8ae53b9](https://github.com/cutver/cutver/commit/8ae53b982ecc8cfe8265af36332676d0e51fcd05)) by @Row0902
>   > **Migration**: execute the announced removal and make the 1.0.0 body true (#469)

> - **release**: stop publishing the lean archive in [#467](https://github.com/cutver/cutver/pull/467) ([70ac04b](https://github.com/cutver/cutver/commit/70ac04b5d05dec7b2e1dc5d6b944332c11527b3b)) by @Row0902
>   > **Migration**: stop publishing the lean archive (#467)

### ✨ Features
- **needs**: declare a phase's needs and refuse before it starts in [#465](https://github.com/cutver/cutver/pull/465) ([adc6efb](https://github.com/cutver/cutver/commit/adc6efb80b77109545895f24d8bf895c765713ef)) by @Row0902
- **cli**: name the repository with --root instead of inheriting it in [#464](https://github.com/cutver/cutver/pull/464) ([39d2133](https://github.com/cutver/cutver/commit/39d2133418e6d9fa0bf69eebffd853b63aa259fa)) by @Row0902

### 🐛 Fixes
- **policy**: send a refusal's remedy to a route that clears it in [#461](https://github.com/cutver/cutver/pull/461) ([412de36](https://github.com/cutver/cutver/commit/412de36d5e94e843d31d0795e7cf664fed783aff)) by @Row0902

### 📚 Documentation
- **release**: name the breaking commit the notes gate found in [#471](https://github.com/cutver/cutver/pull/471) ([e894477](https://github.com/cutver/cutver/commit/e894477fe805f8d3fbf32ceb7cad379531e86e70)) by @Row0902
- **release**: write the 1.0.0 notes in [#468](https://github.com/cutver/cutver/pull/468) ([2e2cd3d](https://github.com/cutver/cutver/commit/2e2cd3d4c7ed26e0587d7068adfda92d3e6309ab)) by @Row0902
- **odd**: hand over an issue with no work left in this tree in [#466](https://github.com/cutver/cutver/pull/466) ([38ee8dd](https://github.com/cutver/cutver/commit/38ee8dd8af07b3019313a88ed3925231ca65da17)) by @Row0902
- **contract**: name the schema pin, and hand over what remains of #346 in [#463](https://github.com/cutver/cutver/pull/463) ([ded054a](https://github.com/cutver/cutver/commit/ded054a68922eaaa1eb7fee1301710a8a72a99ac)) by @Row0902
- **templates**: make every report answer what, why and where, and gate the shape in [#462](https://github.com/cutver/cutver/pull/462) ([8b1046f](https://github.com/cutver/cutver/commit/8b1046f377567bb78071ef90142b271529483da8)) by @Row0902
- **contract**: classify every clause by level, and give the limits table its missing rows in [#460](https://github.com/cutver/cutver/pull/460) ([d5dd542](https://github.com/cutver/cutver/commit/d5dd542a2c5e0418d8e4d6857ff5911e17c05254)) by @Row0902

### 🛠️ Maintenance
- **release**: declare what publish needs in [#470](https://github.com/cutver/cutver/pull/470) ([903ba08](https://github.com/cutver/cutver/commit/903ba08813add97dab029c720acba9b087b276c1)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.23.0...v1.0.0](https://github.com/cutver/cutver/compare/v0.23.0...v1.0.0)
## v0.23.0 — 2026-12-04

### ✨ Features
- **policy**: answer the gate and resume guards through the verdict too in [#456](https://github.com/cutver/cutver/pull/456) ([83b83ee](https://github.com/cutver/cutver/commit/83b83ee989542e52236c4f8df505a9d5ff21eaf8)) by @Row0902
- **policy**: make a release guard's decision one serializable verdict in [#455](https://github.com/cutver/cutver/pull/455) ([4812bdb](https://github.com/cutver/cutver/commit/4812bdbf18508529747145a14eadb163e16adf1c)) by @Row0902
- **attest**: reserve timestamp, artifacts and signature on an attestation in [#454](https://github.com/cutver/cutver/pull/454) ([33613ba](https://github.com/cutver/cutver/commit/33613ba4a45b8b0185b5370505d0beeec4a545c8)) by @Row0902
- **plan**: reserve the optional packages key in plan --json in [#453](https://github.com/cutver/cutver/pull/453) ([d6e6040](https://github.com/cutver/cutver/commit/d6e6040f581da64087b965e14a2c87f2d8fb5789)) by @Row0902

### 🐛 Fixes
- **release**: pin the winget license URL to the release's raw file in [#435](https://github.com/cutver/cutver/pull/435) ([8960e62](https://github.com/cutver/cutver/commit/8960e6281957e1e8bfd199c0615fb8555e4160a5)) by @Row0902

### 🔄 Refactoring
- **engine**: move the release engine into crates/cutver-core ([7008376](https://github.com/cutver/cutver/commit/700837628137c96b27eb644dbf3b3bc9b3a7bc98)) by @Row0902
- **engine**: derive Serialize on every result a consumer reads in [#445](https://github.com/cutver/cutver/pull/445) ([cfd77ba](https://github.com/cutver/cutver/commit/cfd77ba865ff68db30b895da137a63145df2cbc8)) by @Row0902
- **init**: return an InitOutcome instead of printing from the engine in [#444](https://github.com/cutver/cutver/pull/444) ([8b82dfa](https://github.com/cutver/cutver/commit/8b82dfa0dba766063b4b2e56d52bb3d0b5a5b105)) by @Row0902
- **warnings**: give each invocation its own warning sink in [#443](https://github.com/cutver/cutver/pull/443) ([5e25ef7](https://github.com/cutver/cutver/commit/5e25ef7b1e156a80e97ea324845b4f2b6adfbdb7)) by @Row0902
- **bump**: publish the release plan as a library surface in [#442](https://github.com/cutver/cutver/pull/442) ([e4c86c1](https://github.com/cutver/cutver/commit/e4c86c1c2cf8d0775e92dac527d278b79e0ab7c2)) by @Row0902
- **contract**: move the machine contract out of the CLI layer in [#439](https://github.com/cutver/cutver/pull/439) ([93aba65](https://github.com/cutver/cutver/commit/93aba653f2ded3f37739443cfdda01b3257fe1a9)) by @Row0902
- **release**: generate and submit the winget manifest from scripts in [#436](https://github.com/cutver/cutver/pull/436) ([dcf1d6e](https://github.com/cutver/cutver/commit/dcf1d6ec0a96c68f8da378cb89c7a9499c3f6afb)) by @Row0902

### 📚 Documentation
- **release**: write the 0.23.0 notes before the tag exists in [#459](https://github.com/cutver/cutver/pull/459) ([b61923a](https://github.com/cutver/cutver/commit/b61923a92684a1d395a1596e64aa39b4c3a5887c)) by @Row0902
- **odd**: record T3's two slices, its evidence and the two incidents in [#457](https://github.com/cutver/cutver/pull/457) ([f0315de](https://github.com/cutver/cutver/commit/f0315de4c2090871cb5ce26cdae2e3d25529f0d9)) by @Row0902
- **odd**: write the Fase 1 feature document before the first source write ([f721e0a](https://github.com/cutver/cutver/commit/f721e0a539dda48f8f7e4d03f8279efce577f2d5)) by @Row0902
- **adr**: publish the engine as cutver-core, on its own schedule in [#441](https://github.com/cutver/cutver/pull/441) ([db8bbc8](https://github.com/cutver/cutver/commit/db8bbc8284aad0c13b50457a205862f7a90acfbb)) by @Row0902

### 🛠️ Maintenance
- **engine**: cut cutver-core 0.2.0 and forward it from the binary again in [#458](https://github.com/cutver/cutver/pull/458) ([ba67912](https://github.com/cutver/cutver/commit/ba67912b3c49e54c4a243eb399ee9674142845d2)) by @Row0902
- **plugin**: let the variant prove the overrun sequence, not a wall clock ([f4cfa89](https://github.com/cutver/cutver/commit/f4cfa89ec6a4c1a0291057a9f36f3ba6b3006d72)) by @Row0902
- **engine**: pin the engine declaration and the publication order ([5df7ac1](https://github.com/cutver/cutver/commit/5df7ac1d1808c5366e4524c02b7236460214ef0e)) by @Row0902
- **engine**: measure every crate against the 400-line ceiling ([32068a5](https://github.com/cutver/cutver/commit/32068a5518d3bcc4564bea19c8a505a647c6aef8)) by @Row0902
- **release**: retire 0.22 shims, the notes-preflight probe, and stale docs in [#437](https://github.com/cutver/cutver/pull/437) ([39d6428](https://github.com/cutver/cutver/commit/39d64287c4dc852ce0944a6b559a0416a7dc967b)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.22.1...v0.23.0](https://github.com/cutver/cutver/compare/v0.22.1...v0.23.0)
## v0.22.1 — 2026-11-30

### 🐛 Fixes
- **release**: open each winget manifest with its schema header in [#433](https://github.com/cutver/cutver/pull/433) ([7ead309](https://github.com/cutver/cutver/commit/7ead309b3cee5091151fc0d3788c8fa34bce1784)) by @Row0902

### 📚 Documentation
- **releases**: the v0.22.1 notes in [#434](https://github.com/cutver/cutver/pull/434) ([ab246b1](https://github.com/cutver/cutver/commit/ab246b12f0b6871c8f26fd89c1ba2dfabb9bc58d)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.22.0...v0.22.1](https://github.com/cutver/cutver/compare/v0.22.0...v0.22.1)
## v0.22.0 — 2026-11-30

### ✨ Features
- **release**: publish cutver to winget as cutver.cutver in [#430](https://github.com/cutver/cutver/pull/430) ([9933b4f](https://github.com/cutver/cutver/commit/9933b4f29ab748c9018937d38b80f0df69c88d56)) by @Row0902

### 📚 Documentation
- **releases**: the v0.22.0 notes, and the range's compatibility declaration in [#431](https://github.com/cutver/cutver/pull/431) ([7ff5629](https://github.com/cutver/cutver/commit/7ff5629372d9d09027ddcddbcf14f4fb39fcb7da)) by @Row0902

### 🛠️ Maintenance
- **release**: declare the 0.22.0 range compatible in [#432](https://github.com/cutver/cutver/pull/432) ([7128ae7](https://github.com/cutver/cutver/commit/7128ae7b807c1be0214c887ee25d8bff13e9fbf2)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.22.0-rc.2...v0.22.0](https://github.com/cutver/cutver/compare/v0.22.0-rc.2...v0.22.0)
## v0.22.0-rc.2 — 2026-11-30

### ✨ Features
- **release**: publish the gate verdicts with the release in [#427](https://github.com/cutver/cutver/pull/427) ([a3b592b](https://github.com/cutver/cutver/commit/a3b592b89a081666f83e5f7535fad99a06ef9ff7)) by @Row0902
- **gate**: add, remove and list [gates] require (ADR-0006 rules 2-4) in [#426](https://github.com/cutver/cutver/pull/426) ([f181409](https://github.com/cutver/cutver/commit/f18140901176e7929d4166f8d9aa1e091fab429c)) by @Row0902

### 📚 Documentation
- **releases**: the v0.22.0-rc.2 notes in [#428](https://github.com/cutver/cutver/pull/428) ([2241247](https://github.com/cutver/cutver/commit/2241247ae8a588a4ca864b1acf3eac07b2df2422)) by @Row0902

### 🛠️ Maintenance
- **release**: declare the 0.22.0-rc.2 range compatible in [#429](https://github.com/cutver/cutver/pull/429) ([ab3618f](https://github.com/cutver/cutver/commit/ab3618f9e69d3157a11403225f5f3f9231239111)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.22.0-rc.1...v0.22.0-rc.2](https://github.com/cutver/cutver/compare/v0.22.0-rc.1...v0.22.0-rc.2)
## v0.22.0-rc.1 — 2026-11-30

### ✨ Features
- **bump**: gate the notes of the tag it is about to cut in [#424](https://github.com/cutver/cutver/pull/424) ([b832492](https://github.com/cutver/cutver/commit/b832492e24bf7c1bd7b57850ea6deed92df15013)) by @Row0902
- **doctor**: gate release notes before the bump in [#423](https://github.com/cutver/cutver/pull/423) ([893a636](https://github.com/cutver/cutver/commit/893a63685c39920e6fa27538c0108fa15bb1272e)) by @Row0902
- **init**: scaffold only the tables a first release uses in [#421](https://github.com/cutver/cutver/pull/421) ([9bf7ccd](https://github.com/cutver/cutver/commit/9bf7ccdcc8c47cefd92c20b3421edbb60e655886)) by @Row0902
- **config**: mark the keys that do nothing as accepted and inert in [#420](https://github.com/cutver/cutver/pull/420) ([9386063](https://github.com/cutver/cutver/commit/9386063d04844d7f2b459131fa2d17befeb3155d)) by @Row0902
- **init**: let --dry-run rehearse the scaffold before it writes in [#419](https://github.com/cutver/cutver/pull/419) ([ba72fe7](https://github.com/cutver/cutver/commit/ba72fe72ba03de325f57a50e40ef188159c1e332)) by @Row0902

### 📚 Documentation
- **odd**: record the notes gate as delivered in [#425](https://github.com/cutver/cutver/pull/425) ([350d7dd](https://github.com/cutver/cutver/commit/350d7dda213b74ea3d0b686902c491ae771f580c)) by @Row0902
- **odd**: hand off rule 2, the gates guide, #317 and the ladder in [#422](https://github.com/cutver/cutver/pull/422) ([f9c2aa0](https://github.com/cutver/cutver/commit/f9c2aa02101f190750b321145e57ca7bf1f82157)) by @Row0902
- **odd**: hand off #317 and ADR-0006, and record the gate-attestation gaps in [#418](https://github.com/cutver/cutver/pull/418) ([1d14dfc](https://github.com/cutver/cutver/commit/1d14dfc7f11b8324fa4fcf08202f301065f34b33)) by @Row0902
- **releases**: settle the two residuals the beta.1 run answered in [#417](https://github.com/cutver/cutver/pull/417) ([135a34d](https://github.com/cutver/cutver/commit/135a34d46e37612fe447f99354443555c9545c7f)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.22.0-beta.1...v0.22.0-rc.1](https://github.com/cutver/cutver/compare/v0.22.0-beta.1...v0.22.0-rc.1)
## v0.22.0-beta.1 — 2026-11-27

### ✨ Features
- **gates**: open the attestation file with schemaVersion in [#412](https://github.com/cutver/cutver/pull/412) ([c21138f](https://github.com/cutver/cutver/commit/c21138f6958afc6055659bcdfd5a5b4b48cd0108)) by @Row0902
- **cli**: give publish, attest and init a machine surface in [#408](https://github.com/cutver/cutver/pull/408) ([4222127](https://github.com/cutver/cutver/commit/42221273b4e6a6497305892f9f9995e066e038d1)) by @Row0902

### 🔄 Refactoring
- **init**: pin the primary source against the loader with a test in [#413](https://github.com/cutver/cutver/pull/413) ([617303b](https://github.com/cutver/cutver/commit/617303ba25c42d1834ef896202956135a75d68df)) by @Row0902

### 📚 Documentation
- **releases**: record the beta.1 dispatch and declare it compatible in [#416](https://github.com/cutver/cutver/pull/416) ([7e721a3](https://github.com/cutver/cutver/commit/7e721a36ef747490e439841081dcd13beec2d76d)) by @Row0902
- **releases**: write the notes for v0.22.0-beta.1 in [#415](https://github.com/cutver/cutver/pull/415) ([b68ab0d](https://github.com/cutver/cutver/commit/b68ab0d7e34bea4bf5b9f8078e6e974a1edf0aa5)) by @Row0902
- **odd**: close the deferred rows #409, #410 and the four the index forgot in [#414](https://github.com/cutver/cutver/pull/414) ([ddbfaf8](https://github.com/cutver/cutver/commit/ddbfaf8b20e97ed6c3dcd95c20241d25c25b0ad7)) by @Row0902
- **odd**: close #404's handoff and file what it leaves behind in [#411](https://github.com/cutver/cutver/pull/411) ([7e9ace6](https://github.com/cutver/cutver/commit/7e9ace6a2ce770cf23903ea43e4935b73c6ff35f)) by @Row0902
- **adr**: propose progressive onboarding, with the CI file out of the core in [#407](https://github.com/cutver/cutver/pull/407) ([5748d5a](https://github.com/cutver/cutver/commit/5748d5a0b03c9a8c55e816af8215331af755ad24)) by @Row0902
- **releases**: link what the 0.22.0-alpha.1 notes point at in [#403](https://github.com/cutver/cutver/pull/403) ([2dcca4d](https://github.com/cutver/cutver/commit/2dcca4d69214aae59dfe8932e7287fe0a7bd7b33)) by @Row0902
- write in the plainly comprehensible register, as a rule in [#402](https://github.com/cutver/cutver/pull/402) ([fbcc496](https://github.com/cutver/cutver/commit/fbcc49694054b42246bf5f01fb610e7aef87d233)) by @Row0902
- **releases**: say the 0.22.0-alpha.1 notes in plainer English in [#401](https://github.com/cutver/cutver/pull/401) ([6ca156a](https://github.com/cutver/cutver/commit/6ca156a6914d1c5c5de826aa682dbd9c40ee3ffc)) by @Row0902
- **releases**: write the notes for v0.22.0-alpha.1 in [#400](https://github.com/cutver/cutver/pull/400) ([690c2c3](https://github.com/cutver/cutver/commit/690c2c30eb4bc3e92ba43138679baab2dc5fe461)) by @Row0902

### 🛠️ Maintenance
- **release**: attest the smoke verdicts before publishing in [#406](https://github.com/cutver/cutver/pull/406) ([5f61d1e](https://github.com/cutver/cutver/commit/5f61d1e8d52214bae2ae84067785046fadb2fa34)) by @Row0902
- **release**: bound the release hooks and cut the config's comments in [#405](https://github.com/cutver/cutver/pull/405) ([918fe25](https://github.com/cutver/cutver/commit/918fe2548aeeb7bd29512136e2985e5585106c88)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.22.0-alpha.1...v0.22.0-beta.1](https://github.com/cutver/cutver/compare/v0.22.0-alpha.1...v0.22.0-beta.1)
## v0.22.0-alpha.1 — 2026-11-26

> [!WARNING]
> **Breaking changes**

> - **plugin**: name the process child's directory, mark inert grants in [#368](https://github.com/cutver/cutver/pull/368) ([c3b7390](https://github.com/cutver/cutver/commit/c3b7390da41ace1ca28d8d1331ee9653fbf6322c)) by @Row0902
>   > **Migration**: `PluginManager::from_config` and `from_config_with_lookup` gain
a workspace-root parameter, and `ProcessDriver::new` takes the root as its second
argument. Library consumers constructing either type must pass the workspace
root; there is no root-less constructor left.

### ✨ Features
- **release**: let this repository cut its own prereleases, safely in [#399](https://github.com/cutver/cutver/pull/399) ([4779db7](https://github.com/cutver/cutver/commit/4779db73c34f9abce324ddd570c5956fe0354aa5)) by @Row0902
- **publish**: resume a release on evidence, never on a guess ([661ce19](https://github.com/cutver/cutver/commit/661ce19285bbd07207a6410a62d33b5cd0bbb9a2)) by @Row0902
- **semver**: promote a prerelease, and keep the level when the channel is stable ([0a7a3ac](https://github.com/cutver/cutver/commit/0a7a3acf58287597ca75787662df71e5fba6b686)) by @Row0902
- **cli**: let bump and plan release on a prerelease channel ([9c86966](https://github.com/cutver/cutver/commit/9c869660a737b9ce005c89004bac3c9ba7d0c969)) by @Row0902
- **cli**: let publish fill the CI channel the way bump and plan do in [#383](https://github.com/cutver/cutver/pull/383) ([1d1d220](https://github.com/cutver/cutver/commit/1d1d22002c28f721ae8c4151dd21d5cdc147220a)) by @Row0902
- **cli**: forward a process plugin's stderr when --verbose is set in [#380](https://github.com/cutver/cutver/pull/380) ([988751a](https://github.com/cutver/cutver/commit/988751a0b724f15d165389392ca88899b51af2d5)) by @Row0902
- **plugin**: version the invocation envelope so a mismatch is diagnosable in [#371](https://github.com/cutver/cutver/pull/371) ([96e4189](https://github.com/cutver/cutver/commit/96e4189e1984f048c857d42af40860c9e7365b3a)) by @Row0902
- **plugin**: give a process plugin's child a named system environment baseline in [#370](https://github.com/cutver/cutver/pull/370) ([bfeebe1](https://github.com/cutver/cutver/commit/bfeebe162b1b28f9ce33d2df477f23bc98fdafd9)) by @Row0902

### 🐛 Fixes
- **publish**: pay phase 5's debts, starting with the advice a resume refuses in [#398](https://github.com/cutver/cutver/pull/398) ([8fec935](https://github.com/cutver/cutver/commit/8fec93511bca5d2da4627f9d91df4f1b1843c8ad)) by @Row0902
- **test**: name the fixture's branch instead of inheriting the host's ([15a6f37](https://github.com/cutver/cutver/commit/15a6f3730849d27e5a7e0d637876e618b6a45309)) by @Row0902
- **cli**: a no-op does not advertise a push it never makes ([8e5b29a](https://github.com/cutver/cutver/commit/8e5b29a3ab4e2ad951d2128ba0870b34ef2e6efd)) by @Row0902
- **test**: give the six unix bump calls the channel T2 added ([b80282c](https://github.com/cutver/cutver/commit/b80282c26e2a5c8a0dacd1b25687555ff9516614)) by @Row0902
- **cli**: keep bump's call shape inside clippy's seven arguments ([c1a92f2](https://github.com/cutver/cutver/commit/c1a92f2b3872a049919e16a9f20ad093b8cef77e)) by @Row0902
- **proc**: end the plugin's process tree in one kernel call, not a walk in [#388](https://github.com/cutver/cutver/pull/388) ([a5ae78f](https://github.com/cutver/cutver/commit/a5ae78f3f293815be5f3c5f72293b3985aa5a385)) by @Row0902
- **changelog**: let env() take the default this project publishes in [#385](https://github.com/cutver/cutver/pull/385) ([3a67b34](https://github.com/cutver/cutver/commit/3a67b34d2288de45637673f4c699a5c95d89e32b)) by @Row0902
- **cli**: survive a busy external subcommand instead of flaking in [#379](https://github.com/cutver/cutver/pull/379) ([aab0a77](https://github.com/cutver/cutver/commit/aab0a7766291987ac33bb1fead24da7f6a7459c2)) by @Row0902
- **plugin**: bound a plugin's answer so a stray print cannot exhaust memory in [#378](https://github.com/cutver/cutver/pull/378) ([3934da9](https://github.com/cutver/cutver/commit/3934da92b6f1dfa1d3928651f9eeb939881462e6)) by @Row0902
- **plugin**: resolve environment grants at invocation, not while loading the configuration in [#366](https://github.com/cutver/cutver/pull/366) ([82d1843](https://github.com/cutver/cutver/commit/82d1843214973530ae8d12adac87077f579c9944)) by @Row0902
- **cli**: report the grants doctor resolves, and stop reading failures as empty values in [#364](https://github.com/cutver/cutver/pull/364) ([22a409b](https://github.com/cutver/cutver/commit/22a409b5abb2ab565e2d06dcb834ee258f8bfa3a)) by @Row0902
- **plugin**: one supervised spawn authority, and the process driver as its fourth caller in [#363](https://github.com/cutver/cutver/pull/363) ([5050258](https://github.com/cutver/cutver/commit/50502580556660b2129d683d0111657a972eb53a)) by @Row0902

### 🔄 Refactoring
- **plan,tree**: make room under the source ceiling for the channel ([eb87739](https://github.com/cutver/cutver/commit/eb877399d534c428dc68da7943324d0d3703df0b)) by @Row0902

### 📚 Documentation
- **adr**: record ADR-0005 as implemented on main ([fd0e439](https://github.com/cutver/cutver/commit/fd0e4392bfcb2d7a6ad7951d84eaf563966f1816)) by @Row0902
- **odd**: close phase 5 with T5, T6 and the promotion run ([50c39cb](https://github.com/cutver/cutver/commit/50c39cbe54138eb7fd6de3233ad0fae1e1a820ca)) by @Row0902
- **channel**: document the ladder, the promotion and the no-op ([cef59a5](https://github.com/cutver/cutver/commit/cef59a595fa2a80fded145be1ce2cba909bb8b4c)) by @Row0902
- **odd**: record T4, D4-D6 and the third decomposition ([d46cf61](https://github.com/cutver/cutver/commit/d46cf61875dd545c8b208e6502a77945d6cb7d56)) by @Row0902
- **odd**: record T3, D1a and the slice boundary the branch crossed ([4432cb9](https://github.com/cutver/cutver/commit/4432cb92244214298c4ee3fe3bc10c0e37b7b9ce)) by @Row0902
- **odd**: record T2 as landed, and what the ceiling cost ([04953b0](https://github.com/cutver/cutver/commit/04953b057501786ecaa5bce5fc255e9f5e062156)) by @Row0902
- **contributing**: drop the odd/tasks working-record rule in [#390](https://github.com/cutver/cutver/pull/390) ([fe0ff20](https://github.com/cutver/cutver/commit/fe0ff2010ac4df13bbe422ccaa74db1322dacf31)) by @Row0902
- **odd**: plan phase 5 of #326 as the prerelease channel and resume in [#389](https://github.com/cutver/cutver/pull/389) ([28ca3fd](https://github.com/cutver/cutver/commit/28ca3fdb69b65f9ccdb6559d78a094094c81d6fa)) by @Row0902
- **adr**: supersede ADR-0004, name the ladder a channel and qualify the CI one in [#386](https://github.com/cutver/cutver/pull/386) ([550dca9](https://github.com/cutver/cutver/commit/550dca99a24a5b22183e7bcea0e40e3addc02852)) by @Row0902
- **adr**: name the prerelease ladder a stage, and leave "channel" alone in [#382](https://github.com/cutver/cutver/pull/382) ([5548c3a](https://github.com/cutver/cutver/commit/5548c3a5f5e8334e3645e342cebf093aaaf680a3)) by @Row0902
- **plugin**: say what an author in another language must get right in [#376](https://github.com/cutver/cutver/pull/376) ([cccfe7a](https://github.com/cutver/cutver/commit/cccfe7a448aa43bf3fc85f8cece83ad301689f63)) by @Row0902
- **maintenance**: open a security channel, and ask for the RED test in the checklist in [#374](https://github.com/cutver/cutver/pull/374) ([a0dd8c0](https://github.com/cutver/cutver/commit/a0dd8c0ea8d0c50e47cf4ea10baf3426f76b4590)) by @Row0902
- **plugin**: document every capability's request and answer, field by field in [#373](https://github.com/cutver/cutver/pull/373) ([54ac613](https://github.com/cutver/cutver/commit/54ac6132ac4c12bc7f4a310bed1ce3875124e8d1)) by @Row0902
- **tasks**: the plan for a process plugin written in any language in [#369](https://github.com/cutver/cutver/pull/369) ([ce2948c](https://github.com/cutver/cutver/commit/ce2948c8a6190c9e0044eab8299b7e7fc184f224)) by @Row0902
- **audit**: make the audit's status block agree with the code again in [#365](https://github.com/cutver/cutver/pull/365) ([865c6b5](https://github.com/cutver/cutver/commit/865c6b5b10cb3c6c9086b7a5cd6dffe387167a3e)) by @Row0902

### 🛠️ Maintenance
- **gate**: compile without debug symbols and stop growing the tree by tens of gigabytes in [#387](https://github.com/cutver/cutver/pull/387) ([91c05d7](https://github.com/cutver/cutver/commit/91c05d7b39476a7295e887864c786401cda3a8ce)) by @Row0902
- **plugin**: pin every request shape the host writes to a plugin's stdin in [#372](https://github.com/cutver/cutver/pull/372) ([ce8976b](https://github.com/cutver/cutver/commit/ce8976bef83ab64cf5a64fc312858e1b2e744f66)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.21.0...v0.22.0-alpha.1](https://github.com/cutver/cutver/compare/v0.21.0...v0.22.0-alpha.1)
## v0.21.0 — 2026-11-21

> [!WARNING]
> **Breaking changes**

> - **release**: the v0.21.0 notes in [#362](https://github.com/cutver/cutver/pull/362) ([cdea7ec](https://github.com/cutver/cutver/commit/cdea7ec3d92acbf8ec5a9053b26cac978e0b5f3c)) by @Row0902
>   > **Migration**: a `minor` or `major` release now refuses to run when the commits in `<previous_tag>..HEAD` declare nothing about compatibility. Add `BREAKING CHANGE: <migration>` (or `BREAKING-CHANGE:`, or `!` after the type) when the release breaks something, or `NO-BREAKING-CHANGE: <why it stays compatible>` when it does not. `patch` releases need neither.

> - **bump**: a non-patch release declares what it does about compatibility in [#357](https://github.com/cutver/cutver/pull/357) ([486b4ae](https://github.com/cutver/cutver/commit/486b4aebb463e037762191e17eebf9ec1d45f00c)) by @Row0902
>   > **Migration**: `

### ✨ Features
- **config**: the deprecation channel the contract requires in [#348](https://github.com/cutver/cutver/pull/348) ([256a9e8](https://github.com/cutver/cutver/commit/256a9e875206d6d0660f476b86e659959a45cc98)) by @Row0902
- **release**: take the release body from notes in the tree in [#343](https://github.com/cutver/cutver/pull/343) ([1deadea](https://github.com/cutver/cutver/commit/1deadeae9571366c6c92832d4299aebd0222da36)) by @Row0902 — a change to this repository's `release.yml` (the `notes=` input of the render step), not a surface of the binary: the only notes input `cutver` itself accepts is `publish --notes-file`, and no `[release] notes_dir` key exists in the configuration schema

### 🐛 Fixes
- **atomic**: bound the replace-rename retry on Windows in [#361](https://github.com/cutver/cutver/pull/361) ([4324adb](https://github.com/cutver/cutver/commit/4324adb97e970591d94b575cc1c9a538967667cf)) by @Row0902
- **bump**: give the changelog sink the transaction the template sink already had in [#356](https://github.com/cutver/cutver/pull/356) ([7885428](https://github.com/cutver/cutver/commit/78854281a49b0b8fc2f901e3870d80eb4ef09c5e)) by @Row0902

### 📚 Documentation
- **contract**: classify every judgement obligation the 1.0 freeze does not cover in [#355](https://github.com/cutver/cutver/pull/355) ([3731bb8](https://github.com/cutver/cutver/commit/3731bb85c63d344318cfae4147025fea82b79e87)) by @Row0902
- **reference**: enumerate the release context keys a consumer parses in [#350](https://github.com/cutver/cutver/pull/350) ([5481e4c](https://github.com/cutver/cutver/commit/5481e4cb85d8186b2b33881c80b8edd4f7373357)) by @Row0902
- **tasks**: record block 2's merge (256a9e8) in [#349](https://github.com/cutver/cutver/pull/349) ([d4b9bc4](https://github.com/cutver/cutver/commit/d4b9bc44bf13635f758b48370e2b8c78a773b08f)) by @Row0902
- **reference**: give the regex example a capture group and ship a worked cutver.toml in [#345](https://github.com/cutver/cutver/pull/345) ([73fea81](https://github.com/cutver/cutver/commit/73fea811abb2219269b1881e70072a5bb7484820)) by @Row0902

### 🛠️ Maintenance
- **env**: stop mutating the process environment anywhere in the crate in [#354](https://github.com/cutver/cutver/pull/354) ([5a570b7](https://github.com/cutver/cutver/commit/5a570b7bfbc7c5bafde2ec2e726fc7c3dab27228)) by @Row0902
- **plugin**: make the environment a seam instead of a fixture in [#351](https://github.com/cutver/cutver/pull/351) ([3f6b40a](https://github.com/cutver/cutver/commit/3f6b40a4f6ece337c88414217f2b23a0d16a0423)) by @Row0902
- **schema**: pin the required key set of every JSON surface in [#347](https://github.com/cutver/cutver/pull/347) ([84c9c33](https://github.com/cutver/cutver/commit/84c9c336f09bde2403df4c71e2a4b664fa6f7efb)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.20.0...v0.21.0](https://github.com/cutver/cutver/compare/v0.20.0...v0.21.0)
## v0.20.0 — 2026-11-20

> [!WARNING]
> **Breaking changes**

> - **cli**: version every JSON surface and let doctor report drift as data in [#327](https://github.com/cutver/cutver/pull/327) ([ce22249](https://github.com/cutver/cutver/commit/ce22249cead1f313d788b541804dcad51ab60a88)) by @Row0902
>   > **Migration**: `plugin search --json` emits
`{"schemaVersion": 1, "plugins": [...]}` instead of a bare array, so callers
read `.plugins[]` instead of `.[]`. Every other surface keeps its keys, their
order and their values; `schemaVersion` is the only new key and it is first.

### ✨ Features
- **ci**: read the release result from the step outputs, not a parsed report in [#342](https://github.com/cutver/cutver/pull/342) ([ed35ccc](https://github.com/cutver/cutver/commit/ed35cccfe6a5a5a999ceef866923412f90e2ac14)) by @Row0902
- **cli**: speak the CI contract with outputs, a summary and annotations in [#332](https://github.com/cutver/cutver/pull/332) ([e446632](https://github.com/cutver/cutver/commit/e446632c8f0cebac7fc4a398b2367ba04d943526)) by @Row0902
- **cli**: require attested gates before publishing and report them in the plan in [#331](https://github.com/cutver/cutver/pull/331) ([27b4036](https://github.com/cutver/cutver/commit/27b403667b41e51bcef97efb4f4d63bd7cfb31fc)) by @Row0902
- **config**: verify declared release artifacts before publish tags in [#330](https://github.com/cutver/cutver/pull/330) ([72cdedb](https://github.com/cutver/cutver/commit/72cdedba587335ef7e4b4be5ec1c7c92d308b1cd)) by @Row0902
- **cli**: add a read-only plan that turns the release into data in [#329](https://github.com/cutver/cutver/pull/329) ([ed4e7fe](https://github.com/cutver/cutver/commit/ed4e7fe3218bf530b4a49aa39053db4d0fc60019)) by @Row0902
- **cli**: make a machine failure one JSON envelope on stderr in [#328](https://github.com/cutver/cutver/pull/328) ([5219ea7](https://github.com/cutver/cutver/commit/5219ea7465bb609a199c96b09e73136cc8644ded)) by @Row0902
- **changelog**: expose grouped sections to release notes templates in [#311](https://github.com/cutver/cutver/pull/311) ([9467646](https://github.com/cutver/cutver/commit/94676467d5a7375f5c994a201f3d953b52cb6d2c)) by @Row0902
- **publish**: take the release notes from a stream in [#310](https://github.com/cutver/cutver/pull/310) ([fe88de1](https://github.com/cutver/cutver/commit/fe88de1b426faa1b519be781155aeb2bdc0bf08f)) by @Row0902

### 🐛 Fixes
- **setup**: pin the install action by commit and document what it verifies in [#325](https://github.com/cutver/cutver/pull/325) ([80ebf5e](https://github.com/cutver/cutver/commit/80ebf5e7552c4ae00b94f947f9546d8734b98533)) by @Row0902
- **hooks**: bound both hooks with the shared supervised spawn in [#314](https://github.com/cutver/cutver/pull/314) ([c63b635](https://github.com/cutver/cutver/commit/c63b635402f352652afd87d7123085814c14515a)) by @Row0902
- **doctor**: list changelog versions through the tag prefix in [#313](https://github.com/cutver/cutver/pull/313) ([b117673](https://github.com/cutver/cutver/commit/b117673d2f84d466a7a3bb7d4bc34c89ebfaec53)) by @Row0902
- **changelog**: read headings with the configured tag prefix in [#312](https://github.com/cutver/cutver/pull/312) ([3e61c42](https://github.com/cutver/cutver/commit/3e61c42cec3238269a60abe0c7d69ff0d48a3916)) by @Row0902

### 📚 Documentation
- **reference**: split the two pages one fact away from the ceiling in [#340](https://github.com/cutver/cutver/pull/340) ([cc1406d](https://github.com/cutver/cutver/commit/cc1406d5d6b4934e944ba3db8531c0a20eb26850)) by @Row0902
- **guides**: show the plan in the tour and answer for it in the faq in [#339](https://github.com/cutver/cutver/pull/339) ([1f2e335](https://github.com/cutver/cutver/commit/1f2e335d8b0ae09b8b33f25a7cfc8a75a7c188d7)) by @Row0902
- **guides**: teach the two-phase release with real transcripts in [#338](https://github.com/cutver/cutver/pull/338) ([707f8ca](https://github.com/cutver/cutver/commit/707f8ca5d9c0f6732a2b383249586b700305d8f6)) by @Row0902
- **templates**: carry the maintenance criterion into the forms in [#337](https://github.com/cutver/cutver/pull/337) ([f34ada2](https://github.com/cutver/cutver/commit/f34ada2e45bf9a07c4c39af0ff2450dd7959165e)) by @Row0902
- **contract**: make every declaration ship with its check in [#336](https://github.com/cutver/cutver/pull/336) ([00335a8](https://github.com/cutver/cutver/commit/00335a82b20c84e28c5a787ff4b44c88cbaac619)) by @Row0902
- **tasks**: record the pending work that precedes 4B in [#335](https://github.com/cutver/cutver/pull/335) ([1695813](https://github.com/cutver/cutver/commit/1695813258d5808cec9967db86f1cd526c5d85da)) by @Row0902
- lead with the two-phase release and add the contributor entry point in [#334](https://github.com/cutver/cutver/pull/334) ([1b5b7e9](https://github.com/cutver/cutver/commit/1b5b7e96cb67f57a8cf08f46f42fcab83dba835d)) by @Row0902
- **actions**: deprecate cutver/release in favour of the commands in [#323](https://github.com/cutver/cutver/pull/323) ([9f8abaa](https://github.com/cutver/cutver/commit/9f8abaa15fa5b21a1e893538ef5ee8dd9b58bf93)) by @Row0902
- **plugins**: document the reference plugin, and take the CLI page off its ceiling in [#319](https://github.com/cutver/cutver/pull/319) ([4eb2014](https://github.com/cutver/cutver/commit/4eb201498b953d986bb38a5187835006b3ff8662)) by @Row0902
- **plugins**: put the concept before the configuration in [#315](https://github.com/cutver/cutver/pull/315) ([140b3d7](https://github.com/cutver/cutver/commit/140b3d7b1e448f7034552731f40237dd3661c901)) by @Row0902
- **promo**: embed the 57-second film and the accessibility page in [#309](https://github.com/cutver/cutver/pull/309) ([4e07746](https://github.com/cutver/cutver/commit/4e07746a3d01a8bf8bd13304694710da94dfbffc)) by @Row0902

### 🛠️ Maintenance
- **plugin**: read the envelope before answering in the invalid-semver fixture in [#341](https://github.com/cutver/cutver/pull/341) ([53e0227](https://github.com/cutver/cutver/commit/53e02273db37128f1541ce1dffb93bc4d30b5daf)) by @Row0902
- **ci**: add a local gate that mirrors CI and a ratchet for the line ceiling in [#333](https://github.com/cutver/cutver/pull/333) ([a1a3030](https://github.com/cutver/cutver/commit/a1a30309cc2cf6bb40d823ffacdba187656b70a1)) by @Row0902
- **skills**: sync the installed catalog with the corrections in [#320](https://github.com/cutver/cutver/pull/320) ([f748416](https://github.com/cutver/cutver/commit/f748416da5269ba7c0ac594d6e4720ccf0be5d75)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.19.0...v0.20.0](https://github.com/cutver/cutver/compare/v0.19.0...v0.20.0)
## v0.19.0 — 2026-11-14

### 🐛 Fixes
- **ci**: read the release notes from outside the workspace in [#304](https://github.com/cutver/cutver/pull/304) ([7046704](https://github.com/cutver/cutver/commit/70467042473f48649d0f717b79c4dc8c74dce6a3)) by @Row0902
- **publish**: exempt the declared notes file from the clean-tree guard in [#303](https://github.com/cutver/cutver/pull/303) ([a349f7d](https://github.com/cutver/cutver/commit/a349f7debd1c85f5ee1dda2e6eae840e87adfbe0)) by @Row0902
- **ci**: give the two config-loading release steps the declared grant in [#301](https://github.com/cutver/cutver/pull/301) ([9187621](https://github.com/cutver/cutver/commit/91876216a76d9661eda467caec7f5e4dd88a2c47)) by @Row0902
- **config**: resolve a manifest's template path against root_dir in [#298](https://github.com/cutver/cutver/pull/298) ([7009767](https://github.com/cutver/cutver/commit/70097672306f9d6ba8064335ef25c8ed33378f80)) by @Row0902
- **bump,git**: fail closed on an unreadable manifest and an unreachable remote in [#292](https://github.com/cutver/cutver/pull/292) ([f07e04e](https://github.com/cutver/cutver/commit/f07e04e3f2701a623872e70307d3b87d00329656)) by @Row0902
- **container**: give the builder stage the release template it compiles in in [#290](https://github.com/cutver/cutver/pull/290) ([7434c4e](https://github.com/cutver/cutver/commit/7434c4e2aaeb17a40639c63a3d10fd07aa6a6700)) by @Row0902
- **plugin**: zero ambient authority and a bounded exchange for process plugins in [#286](https://github.com/cutver/cutver/pull/286) ([2c1c2b0](https://github.com/cutver/cutver/commit/2c1c2b0b511a07decab3e3ddc18e23689e4ce963)) by @Row0902
- **release**: verify before publishing, with the release split into two phases in [#282](https://github.com/cutver/cutver/pull/282) ([157ea25](https://github.com/cutver/cutver/commit/157ea257993e91bd8fe8c1f443d0993d761bb861)) by @Row0902
- **bump**: validate the release tag before the commit and name the landed state after it in [#280](https://github.com/cutver/cutver/pull/280) ([7019e02](https://github.com/cutver/cutver/commit/7019e0244d6c029c8056bb0749935dbee1fdf16d)) by @Row0902

### 📚 Documentation
- **readme**: decompose the README and enforce the 200-line ceiling in [#293](https://github.com/cutver/cutver/pull/293) ([47f4afe](https://github.com/cutver/cutver/commit/47f4afe30e1bed442708fc8d5a587fe4672b20c0)) by @Row0902
- mark F-03 fixed in the audit status block in [#283](https://github.com/cutver/cutver/pull/283) ([5989f66](https://github.com/cutver/cutver/commit/5989f66312d0cc0d6a6cdef3d4baa5c7611f6bda)) by @Row0902
- mark F-09 fixed in the audit status block in [#281](https://github.com/cutver/cutver/pull/281) ([c3198b7](https://github.com/cutver/cutver/commit/c3198b733243ed67397d6bf4596cc69cb894bb8c)) by @Row0902
- record the 2026-11-13 robustness audit and what has since changed in [#279](https://github.com/cutver/cutver/pull/279) ([5136e1d](https://github.com/cutver/cutver/commit/5136e1dc351f04ba9c13c800d9cd0f65458c8cad)) by @Row0902

### 🛠️ Maintenance
- undo the 0.19.0 bump that was never released in [#305](https://github.com/cutver/cutver/pull/305) ([66913e0](https://github.com/cutver/cutver/commit/66913e05250ca6f56a50be6a6135f59edcfe92b6)) by @Row0902
- isolate the process CWD and inject the render clock in [#299](https://github.com/cutver/cutver/pull/299) ([7f6ff96](https://github.com/cutver/cutver/commit/7f6ff9632dbc00796f0903768372bcbe4db8ff9c)) by @Row0902
- **release**: retire the release-assets backfill in [#296](https://github.com/cutver/cutver/pull/296) ([92384fd](https://github.com/cutver/cutver/commit/92384fdf267d9c77e28336e248703e62ceee2f52)) by @Row0902
- **release**: revert the #259 rehearsal in [#285](https://github.com/cutver/cutver/pull/285) ([8ab6465](https://github.com/cutver/cutver/commit/8ab64653e2b90285faac0125a7b5f0ca90229370)) by @Row0902
- **release**: rehearse a red smoke to prove nothing is published in [#284](https://github.com/cutver/cutver/pull/284) ([616bb6b](https://github.com/cutver/cutver/commit/616bb6b29b09aa1ce711197b663313f6b745283d)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.18.2...v0.19.0](https://github.com/cutver/cutver/compare/v0.18.2...v0.19.0)
## v0.18.2 — 2026-11-13

### 🐛 Fixes
- **git**: push one named ref per publish so a rejected tag cannot roll back the branch in [#278](https://github.com/cutver/cutver/pull/278) ([eb11d06](https://github.com/cutver/cutver/commit/eb11d0602a978e2ac2a341cf1b586eed227bd0e5)) by @Row0902
- **release**: require the release app token instead of falling back silently in [#277](https://github.com/cutver/cutver/pull/277) ([2f3c79d](https://github.com/cutver/cutver/commit/2f3c79d9fd67bd9d16d11cbcc4970d15bd21162a)) by @Row0902
- **release**: push as the release app so the main ruleset lets the bump through in [#275](https://github.com/cutver/cutver/pull/275) ([c796701](https://github.com/cutver/cutver/commit/c7967016dcc2f32beb35e2a62b443a38a49d439c)) by @Row0902

### 🛠️ Maintenance
- scope the release push guard to its job and correct the push ordering in [#276](https://github.com/cutver/cutver/pull/276) ([1831dfc](https://github.com/cutver/cutver/commit/1831dfc9454a5f845620ffd747c63e1f03bf58e2)) by @Row0902
- make the quality gates block a merge with one umbrella check in [#273](https://github.com/cutver/cutver/pull/273) ([6cada5a](https://github.com/cutver/cutver/commit/6cada5aed5a05128f045a439eeed22b6a1ce61d9)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.18.1...v0.18.2](https://github.com/cutver/cutver/compare/v0.18.1...v0.18.2)
## v0.18.1 — 2026-11-13

### 🐛 Fixes
- **release**: cut the release with the CLI built from the released commit in [#256](https://github.com/cutver/cutver/pull/256) ([ccd2fe0](https://github.com/cutver/cutver/commit/ccd2fe0a041d36f5c8279a02b8a88ebd7fae02fe)) by @Row0902
- **release**: restore the github-publish pin now that 0.18.0 ships the fix in [#255](https://github.com/cutver/cutver/pull/255) ([4fd0f05](https://github.com/cutver/cutver/commit/4fd0f0582a607bb531482b6e434c8a6504800b56)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.18.0...v0.18.1](https://github.com/cutver/cutver/compare/v0.18.0...v0.18.1)
## v0.18.0 — 2026-11-13

### ✨ Features
- **release**: bot-free contributors, section grouping and a plugin-owned title in [#247](https://github.com/cutver/cutver/pull/247) ([8533a99](https://github.com/cutver/cutver/commit/8533a9976a552571b307391806894aea4f266616)) by @Row0902

### 🐛 Fixes
- **release**: pin the plugin the published binary can actually run in [#253](https://github.com/cutver/cutver/pull/253) ([368fea4](https://github.com/cutver/cutver/commit/368fea4cf4a09e0e3b4730a7683338ce7f46ebcc)) by @Row0902
- **plugin**: mount declared filesystem grants where the guest looks for them in [#252](https://github.com/cutver/cutver/pull/252) ([8243740](https://github.com/cutver/cutver/commit/82437407186b72b2c569239956cf5b42acc24f49)) by @Row0902
- **ci**: stop the type-label gate from failing on opened in [#250](https://github.com/cutver/cutver/pull/250) ([ff04085](https://github.com/cutver/cutver/commit/ff040856157e3c9017eed93ea94b2c638a538f04)) by @Row0902
- **release**: stop the promotion from replacing the body the plugin published in [#249](https://github.com/cutver/cutver/pull/249) ([83a5789](https://github.com/cutver/cutver/commit/83a5789341c2729f353ed15a380ccbb4b2153a34)) by @Row0902
- **changelog**: drop the bot from the v0.17.0 contributor line in [#248](https://github.com/cutver/cutver/pull/248) ([80992f3](https://github.com/cutver/cutver/commit/80992f33a2204fef76173ff9a984c43b6aa16aa3)) by @Row0902
- **changelog**: restore the entries the 0.16.0 renderer filtered from v0.17.0 in [#245](https://github.com/cutver/cutver/pull/245) ([90b9ca4](https://github.com/cutver/cutver/commit/90b9ca49be611d670983e395bbae090ca54c613d)) by @Row0902

### 🛠️ Maintenance
- **release**: pin github-publish 0.2.1 now that the releasing binary sends notes in [#246](https://github.com/cutver/cutver/pull/246) ([f2f7d97](https://github.com/cutver/cutver/commit/f2f7d9733ef7bad54875137d842d56951d2a921f)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.17.0...v0.18.0](https://github.com/cutver/cutver/compare/v0.17.0...v0.18.0)
## v0.17.0 — 2026-11-12

### ✨ Features
- **render**: add group_by_section so a heading is emitted once in [#242](https://github.com/cutver/cutver/pull/242) ([ac421fd](https://github.com/cutver/cutver/commit/ac421fdea7fad1d804ea5e50b6534d0221fc2848)) by @Row0902
- **release**: redesign the release entry for the way people read it now in [#239](https://github.com/cutver/cutver/pull/239) ([0e17737](https://github.com/cutver/cutver/commit/0e17737cccc4c6f802d53f7403671d75842f09c8)) by @Row0902
- **plugin**: hand the rendered release entry to on_post_release plugins in [#235](https://github.com/cutver/cutver/pull/235) ([6cb2b3e](https://github.com/cutver/cutver/commit/6cb2b3e7f5296a44b867e4545666197a2faa2edd)) by @Row0902

### 🐛 Fixes
- **release**: pin the plugin to the version the releasing binary speaks in [#241](https://github.com/cutver/cutver/pull/241) ([c9c4d17](https://github.com/cutver/cutver/commit/c9c4d17ff94f1fc16ce3e7b3012e6f69b428a726)) by @Row0902
- **release**: name the compare link and stop emitting build noise in [#238](https://github.com/cutver/cutver/pull/238) ([35a16f8](https://github.com/cutver/cutver/commit/35a16f8de5a1b6ab31d0d81fd2222ee1ef6e1fed)) by @Row0902
- **changelog**: keep release-scoped commits that carry content in [#237](https://github.com/cutver/cutver/pull/237) ([935fb51](https://github.com/cutver/cutver/commit/935fb516baa74b1a00c6cc53aa48662832f6ea93)) by @Row0902
- **changelog**: restore the v0.16.0 entry the release filter erased in [#234](https://github.com/cutver/cutver/pull/234) ([1e2f0cb](https://github.com/cutver/cutver/commit/1e2f0cb17b8da3826db785b0f163f705fd9d1bc4)) by @Row0902
- **release**: attribute the plugin's release to cutver-release[bot] in [#232](https://github.com/cutver/cutver/pull/232) ([6704936](https://github.com/cutver/cutver/commit/670493641c5d71c4aa8cda89d8a663213b9447d9)) by @Row0902

### 🛠️ Maintenance
- **release**: publish the crate again, and record why 0.16.0 never did in [#244](https://github.com/cutver/cutver/pull/244) ([b6ad841](https://github.com/cutver/cutver/commit/b6ad841727154d461670ed443481bc7e1898500b)) by @Row0902
- **release**: add a tag-scoped workflow to publish the crate in [#243](https://github.com/cutver/cutver/pull/243) ([42784bd](https://github.com/cutver/cutver/commit/42784bdfa41c91b691766f7695a5688beb20957f)) by @Row0902
- **release**: gate the bump on formatting and name the release in [#240](https://github.com/cutver/cutver/pull/240) ([e733514](https://github.com/cutver/cutver/commit/e733514dcfbb7bc1fab42f30cbf8ba0523999957)) by @Row0902
- **release**: pin the github-publish plugin to v0.2.1 in [#236](https://github.com/cutver/cutver/pull/236) ([67f0913](https://github.com/cutver/cutver/commit/67f0913aec9a3edd66d908ee7b252d7e8942a153)) by @Row0902

### 👥 Contributors
@Row0902

[Compare v0.16.0...v0.17.0](https://github.com/cutver/cutver/compare/v0.16.0...v0.17.0)
## [v0.16.0] - 2026-11-12
### 🚀 Features & Enhancements
- **plugin**: let the github-publish plugin own the release and publish its draft in [#230](https://github.com/cutver/cutver/pull/230) ([10c851e](https://github.com/cutver/cutver/commit/10c851e))
- **plugin**: load the github-publish plugin in the release workflow and add a dry-run rehearsal in [#229](https://github.com/cutver/cutver/pull/229) ([28c0d3d](https://github.com/cutver/cutver/commit/28c0d3d))

### 🛠️ Maintenance & Dependencies
- **release**: pause crates.io publication until the GitHub path is proven in [#231](https://github.com/cutver/cutver/pull/231) ([54d34c0](https://github.com/cutver/cutver/commit/54d34c0))

### 👥 Contributors
- @Row0902


---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.15.0...v0.16.0
## [v0.15.0] - 2026-11-12
### 🚀 Features & Enhancements
- **init**: teach the scaffold the template sink and first-time contributors in [#228](https://github.com/cutver/cutver/pull/228) ([7785834](https://github.com/cutver/cutver/commit/7785834c9d417b01f764b62eb97aa6842db4ade8)) by @Row0902

### 📚 Documentation
- **cli**: list every plugin subcommand the binary ships in [#227](https://github.com/cutver/cutver/pull/227) ([dcb4794](https://github.com/cutver/cutver/commit/dcb47944d89d792f2d79bbc4fe14c418c3e7699a)) by @Row0902
- **config**: state how cutver-pdk is versioned and published in [#226](https://github.com/cutver/cutver/pull/226) ([1d1e5b2](https://github.com/cutver/cutver/commit/1d1e5b2db6c9477ff0471e539aec675fa48cbe9f)) by @Row0902
- **guides**: add a public plugin authoring guide in [#225](https://github.com/cutver/cutver/pull/225) ([e67b636](https://github.com/cutver/cutver/commit/e67b6362d13f2485196987394bf08a0f30a32c1e)) by @Row0902

### 👥 Contributors
- @Row0902


---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.14.0...v0.15.0 • *CI Build #21*
## [v0.14.0] - 2026-11-12
### 🚀 Features & Enhancements
- **manifest**: kind = "template" for AST-safe source generation in [#224](https://github.com/cutver/cutver/pull/224) ([517f556](https://github.com/cutver/cutver/commit/517f5567faf6b07d3842f310657e5b453241da91)) by @Row0902
- **changelog**: render context-derived sections such as first-time contributors in [#215](https://github.com/cutver/cutver/pull/215) ([8ef1a88](https://github.com/cutver/cutver/commit/8ef1a88fd26b601166f264fc050028f80749dac5)) by @Row0902
- **plugin**: add restore, update, search, info and preserve subtables in [#209](https://github.com/cutver/cutver/pull/209) ([864c918](https://github.com/cutver/cutver/commit/864c918f42b826b23aa8175f0fa1b77a7dc5ad85)) by @Row0902
- **changelog**: render one section per declared package ([feaf057](https://github.com/cutver/cutver/commit/feaf057657c12669a9ed02b2bc2b19c9e3e13a58)) by @Row0902
- **git**: select commits per declared package path ([92e702f](https://github.com/cutver/cutver/commit/92e702f18cd1640098fbdf2831b6a0e4cd59aac6)) by @Row0902
- **config**: add an optional package identity to manifest entries ([97b8102](https://github.com/cutver/cutver/commit/97b810249d476aa5a4c4aed36b0b81e48555ac2b)) by @Row0902
- **skills**: add the docs-voice claim-sweep skill ([e5d6179](https://github.com/cutver/cutver/commit/e5d6179adc9795624efc6ea5bd0513aa0e6275a9)) by @Row0902

### 🔄 Code Refactoring
- make the manifest, changelog and git module roots pure facades in [#223](https://github.com/cutver/cutver/pull/223) ([ad3d4d9](https://github.com/cutver/cutver/commit/ad3d4d9069507677b79455143d82214de3d20025)) by @Row0902
- **manifest**: replace the legacy src/manifest/mod.rs with a sibling module in [#221](https://github.com/cutver/cutver/pull/221) ([59278f0](https://github.com/cutver/cutver/commit/59278f0b7ffe8dc57b162c78240b84a3e094d499)) by @Row0902
- **git**: decompose log.rs into a facade over focused submodules in [#219](https://github.com/cutver/cutver/pull/219) ([6187651](https://github.com/cutver/cutver/commit/6187651d8fc52904b69a9a532c5f2c1b2de943d1)) by @Row0902
- **changelog**: remove duplicated render, filter and heading paths in [#218](https://github.com/cutver/cutver/pull/218) ([de1739e](https://github.com/cutver/cutver/commit/de1739e553ec5cb832ea705f15b0d1c3c4c8b311)) by @Row0902
- **plugin**: bring manager.rs production code back under the Pillar V.4 target in [#210](https://github.com/cutver/cutver/pull/210) ([032577a](https://github.com/cutver/cutver/commit/032577a8fb54783a1a58320e73b33d2c53ceb841)) by @Row0902

### 🐛 Bug Fixes
- **bump**: remove cli::BumpLevel dependency from domain layer in [#217](https://github.com/cutver/cutver/pull/217) ([91d22da](https://github.com/cutver/cutver/commit/91d22dad6b1abda28d8e9993abaf780ea82db1d8)) by @Row0902
- **changelog**: insert a blank line between header and new entry in [#216](https://github.com/cutver/cutver/pull/216) ([807bb4e](https://github.com/cutver/cutver/commit/807bb4eaf3b29240b72ec2c9d91a614ef3033bf4)) by @Row0902
- **cli**: align --help strings for --first-release and plugin add --dry-run with behavior in [#214](https://github.com/cutver/cutver/pull/214) ([93a8d08](https://github.com/cutver/cutver/commit/93a8d081439bb0abca0981f8b38d67b6c6ebd07c)) by @Row0902
- **ci**: validate PR type labels against defined set in [#213](https://github.com/cutver/cutver/pull/213) ([d775ff5](https://github.com/cutver/cutver/commit/d775ff53a2ad670fe433cfaff35491e31a9c9637)) by @Row0902
- **hooks**: execute pre_bump hook before manifest mutations in [#211](https://github.com/cutver/cutver/pull/211) ([589f888](https://github.com/cutver/cutver/commit/589f888a0161d6ad70366087067bf7443e05c1e4)) by @Row0902
- **pipeline**: execute publish push before running on_post_release plugins in [#207](https://github.com/cutver/cutver/pull/207) ([5e38935](https://github.com/cutver/cutver/commit/5e38935431260ccfa7a29b38e8599ae30fa8c732)) by @Row0902
- **git**: gate the symlink test on unix and keep the guard diagnostic canonical ([5b38a33](https://github.com/cutver/cutver/commit/5b38a33a4b1befada1167b0f7e861229fbe65566)) by @Row0902
- **git**: normalize declared paths against the repository on every platform ([ad2ba2a](https://github.com/cutver/cutver/commit/ad2ba2a128b7eca1c41b5ce27c11d1b6862a02b5)) by @Row0902
- **git**: anchor package pathspecs and never drop range commits ([c86a3c2](https://github.com/cutver/cutver/commit/c86a3c2d4f098a0c64a6870bc46fa018955e10d3)) by @Row0902
- **git**: place a mixed commit only in its package, never twice ([86c2a66](https://github.com/cutver/cutver/commit/86c2a666c604162e0672543660fef4e9526d20e3)) by @Row0902
- **git**: keep merge commits in per-package selection ([a526bd2](https://github.com/cutver/cutver/commit/a526bd261718f9d666fafc5c841afb95eaa5f72b)) by @Row0902
- **config**: name the offending table when an unknown nested table is empty ([377f0fa](https://github.com/cutver/cutver/commit/377f0fae00e4dbe424454a9d20c388cbcfa9b94b)) by @Row0902
- **config**: reject unknown cutver.toml keys with a hard error ([b2a37a2](https://github.com/cutver/cutver/commit/b2a37a238f92c588107f6172c40be1ef54ef729c)) by @Row0902
- **odd**: scope the feature to unknown keys only ([30526c3](https://github.com/cutver/cutver/commit/30526c3be2f397fae3f929782356c0fb989bec06)) by @Row0902
- **odd**: open the unknown-config-keys feature ([86ea7e0](https://github.com/cutver/cutver/commit/86ea7e0e3d718ecfc5d2e79d916790c3e5014429)) by @Row0902
- **container**: keep `latest` on the lean image ([2018391](https://github.com/cutver/cutver/commit/2018391b1fd1902efe401089a4a8aef4bf6675e1)) by @Row0902

### 📚 Documentation
- **internals**: bring references.md and design.md within Pillar IV.5 line budget in [#212](https://github.com/cutver/cutver/pull/212) ([4d9f526](https://github.com/cutver/cutver/commit/4d9f5263a8257abbb5a118e142b13307bff94436)) by @Row0902
- update plugin showcase gallery asset with github-publish ([a4195c0](https://github.com/cutver/cutver/commit/a4195c0ea63b2c00c7aa9e3bbd7e586f576c8dbd)) by @Row0902
- **readme**: standardize on modern client-id for create-github-app-token action ([33a6781](https://github.com/cutver/cutver/commit/33a678101a35efaf4b630f2d24ccf281d9294923)) by @Row0902
- **readme**: align release workflow snippet with CUTVER_APP_ID secret ([98b6b0c](https://github.com/cutver/cutver/commit/98b6b0c6d70f4b71cc7060e7f5b2e83dc84a7580)) by @Row0902
- **readme**: add official brand identity, accessibility metadata, accordions, and FAQ ([48b333d](https://github.com/cutver/cutver/commit/48b333dd71ceb10781064ca3190d6eb6197a2fd7)) by @Row0902
- **readme**: replace ASCII architecture diagram with adaptive SVG diagrams ([c51bee6](https://github.com/cutver/cutver/commit/c51bee6815f57f51b8ef692876beb1a7e963f163)) by @Row0902
- **readme**: simplify gallery lead text and focus alt-text strictly on cutver output ([6d79c91](https://github.com/cutver/cutver/commit/6d79c914d99faaf9480baae0ebdffc3c4dc999e5)) by @Row0902
- **readme**: add visual gallery with modern terminal showcases and refine language ([4fc9ae2](https://github.com/cutver/cutver/commit/4fc9ae2e5afc0bf3fde38613f47825a3fc0a9078)) by @Row0902
- **readme**: redesign with cognitive architecture, official insignia, and interactive sections ([46854b9](https://github.com/cutver/cutver/commit/46854b955ff8516b607ae78c1a2760739da8eb9c)) by @Row0902
- **odd**: drop T6 and reclassify its finding as a review false positive ([f8bea88](https://github.com/cutver/cutver/commit/f8bea889e05604e71d5a4db8e673306dea7f9234)) by @Row0902
- **adr**: mark ADR-0002 implemented and correct the roadmap row ([6bf7076](https://github.com/cutver/cutver/commit/6bf70769482bf39a12c1ffe4a449f5d206dd307f)) by @Row0902
- **odd**: track workspace package identity with a changelog rendering baseline ([e514511](https://github.com/cutver/cutver/commit/e5145110b3e423b8822d6ecd0c3e7a873e1b4774)) by @Row0902
- point the roadmap and the monorepo guide at the decision log ([0a5e90b](https://github.com/cutver/cutver/commit/0a5e90be8dc4e0538c6513a6e48cec7e854398e0)) by @Row0902
- **adr**: open the decision log with ADR-0001 and ADR-0002 ([6fb0e8d](https://github.com/cutver/cutver/commit/6fb0e8d0c656a7f6504aeee8168c6d5b9cecdf97)) by @Row0902
- **rfc**: align both RFCs with the rfc-authoring skill ([a0aab17](https://github.com/cutver/cutver/commit/a0aab1733126adb6a6e98d51ef07af8d6d2a94b0)) by @Row0902
- **guides**: point the monorepo guide at the decision record ([d0f8070](https://github.com/cutver/cutver/commit/d0f8070b372c2ee2a3af6ffbbbf59c4aa7a86bc9)) by @Row0902
- **rfc**: record the workspace releases decision ([f219183](https://github.com/cutver/cutver/commit/f219183d4deb10655a8275abd68329bdef7031be)) by @Row0902
- **rfc**: propose per-package release units for monorepos ([8e4da10](https://github.com/cutver/cutver/commit/8e4da1078f5c07d1d34974f576311d6ef7962fff)) by @Row0902
- **odd**: open the workspace support RFC feature ([95be9b2](https://github.com/cutver/cutver/commit/95be9b21861fd0389f6df1167af90abd4953f883)) by @Row0902
- **config**: scope the accepted-key claim and bring the reference under the ceiling ([65ad33a](https://github.com/cutver/cutver/commit/65ad33a6c279a2df6bc103e5da8e1444a5e13108)) by @Row0902
- **internals**: repair the design document citations and split the doctor row ([fe8b920](https://github.com/cutver/cutver/commit/fe8b9206d10919ac862e9ba7483f8176f056551d)) by @Row0902
- **odd**: record the design evolution evidence and the roadmap classifications ([99b1827](https://github.com/cutver/cutver/commit/99b182729e7fd1640d103d7861c6eec89dcdb9aa)) by @Row0902
- **internals**: evolve the design document with explicit capability status ([184e5d3](https://github.com/cutver/cutver/commit/184e5d383836b87548a22332c9da59fd61e7b1f7)) by @Row0902
- **odd**: open the design document evolution feature ([7fff633](https://github.com/cutver/cutver/commit/7fff6332f9f804f09bbe9c130428dcab58c12d59)) by @Row0902
- **odd**: record the round 5 findings, the verification and the residual ([5f7ca5e](https://github.com/cutver/cutver/commit/5f7ca5e7d241594fa5e0d2e16c6f63cffcbcf6df)) by @Row0902
- correct the pyproject table key and scope the legacy reference title ([6f0581b](https://github.com/cutver/cutver/commit/6f0581bc374146baf0ea58b9cc5600021a0320e4)) by @Row0902
- scope the versioning strategy claim to its one implemented value ([ec08155](https://github.com/cutver/cutver/commit/ec08155ac7a05cd65e1a46f5ebd47fa640f08e93)) by @Row0902
- **odd**: record the round 4 findings ([9e77b4e](https://github.com/cutver/cutver/commit/9e77b4ec85bdfb7ba58f907c2ecf8205b8839bd0)) by @Row0902
- correct the documented defaults and fill the reference gaps ([7c6d215](https://github.com/cutver/cutver/commit/7c6d2158876098a0eb8a778f0c4cae78b161de9c)) by @Row0902
- **odd**: record the round 3 findings and the method change ([84c311d](https://github.com/cutver/cutver/commit/84c311d161e567551549d2cc20aa5480d360e7d8)) by @Row0902
- document the real workspace behaviour and the plugin manifest kind ([dd39702](https://github.com/cutver/cutver/commit/dd3970270be9599615370068c29ba83c859eef59)) by @Row0902
- **odd**: record the round 2 findings and their evidence ([e826a1b](https://github.com/cutver/cutver/commit/e826a1b1d63a3d26747723f84b5bedea84ad88ea)) by @Row0902
- scope the last two repeats of already-fixed claims ([a82bd0e](https://github.com/cutver/cutver/commit/a82bd0ed0c97354baf10b4d5cf2725269f9a0bb5)) by @Row0902
- correct the integration guides and the remaining overstatements ([1b9a6e3](https://github.com/cutver/cutver/commit/1b9a6e317c5e5d1d357ce915d8dc1b32b81b41b7)) by @Row0902
- **odd**: record the claim fixes and the cli help follow-up ([5287074](https://github.com/cutver/cutver/commit/5287074ff4484cc0a23cbde910a513219477d0c0)) by @Row0902
- scope the dry-run, staging and format-preservation claims to the code ([89c6546](https://github.com/cutver/cutver/commit/89c65461afbf7bc09e3fe197668ddcb752819829)) by @Row0902
- **bump**: drop the mix.lock staging claim the code does not honour ([9c5b8c0](https://github.com/cutver/cutver/commit/9c5b8c05d9ecf98d74ff61b70bad5ec34324da6c)) by @Row0902
- **odd**: open the documentation claim-accuracy closure feature ([f9dd3d2](https://github.com/cutver/cutver/commit/f9dd3d2f4897caaec124794c7d7f13a1d87bd78e)) by @Row0902
- **internals**: two core principles claimed more than the code does ([8f35fc0](https://github.com/cutver/cutver/commit/8f35fc09929ee5e07f2b7058f1afe3035f821344)) by @Row0902
- **readme**: the Gradle and regex editors can touch more than the version ([0aa792b](https://github.com/cutver/cutver/commit/0aa792b43289bb6d8c12dccd5db76a0bb65abf1b)) by @Row0902
- scope the documented guarantees to what the code does ([8e3be1f](https://github.com/cutver/cutver/commit/8e3be1f2341ebf0b3617325c6de14983c2d1f9e1)) by @Row0902
- fix the overstatements the verification found ([52eda4d](https://github.com/cutver/cutver/commit/52eda4d1c2d03d5d071c381a8d8a82872087c290)) by @Row0902
- document the plugin dispatch switch and the optional hash ([c0d65c8](https://github.com/cutver/cutver/commit/c0d65c82a6ec1a69e6a326501be86db0ca21d6af)) by @Row0902
- **readme**: lead with the microkernel and first-class plugins ([1e9fd75](https://github.com/cutver/cutver/commit/1e9fd758f09fc6d7136e0dcd88e6f4d30ffa4b14)) by @Row0902

### 📦 Assets
- **avatar**: optimize avatar with full-bleed background and generous safe-area padding ([422a204](https://github.com/cutver/cutver/commit/422a204b760b6f5ff3ccc2b2a9cc693e9c34b7d9)) by @Row0902
- add official GitHub Open Graph social preview card (1280x640) ([ce6770d](https://github.com/cutver/cutver/commit/ce6770d5a97cde440ccd1daad1254a9db3eca329)) by @Row0902
- add high-resolution PNG renders for avatar, brand marks, and architecture ([9b08836](https://github.com/cutver/cutver/commit/9b08836d966c5cef120522f45945bb32b6a4686c)) by @Row0902

### 🛠️ Maintenance & Dependencies
- require exactly one type label on every pull request ([d31c6c8](https://github.com/cutver/cutver/commit/d31c6c8d1a13c8001dff39f15230e2936bfe0ac2)) by @Row0902

### 👥 Contributors
- @Row0902


---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.13.0...v0.14.0 • *CI Build #20*
## [v0.13.0] - 2026-10-11
### 📚 Documentation
- **odd**: record slice 5 as delivered and close the task list ([e9afa4a](https://github.com/cutver/cutver/commit/e9afa4ad48c6d69f1b16d9f4f034229a17d35c4f)) by @Row0902
- **plugin**: add the plugin reference and wire it into the docs ([4daa4b6](https://github.com/cutver/cutver/commit/4daa4b6f4408cedb7a4a948bb47fd947f8e546b4)) by @Row0902
- **odd**: record slice 3b, D20-D22, and what verification caught ([4148a82](https://github.com/cutver/cutver/commit/4148a82ba04fd2d9bc8e7a65075cba645153c6d2)) by @Row0902
- **odd**: record slice 3a, D13, and what verification rejected ([0bd3c49](https://github.com/cutver/cutver/commit/0bd3c49b79f4bd6a7e03cd7025167e9094943288)) by @Row0902
- **odd**: record slice 2 and the design decisions its verification produced ([94bdaa8](https://github.com/cutver/cutver/commit/94bdaa82821c70a6d210c24d071468228e9beec1)) by @Row0902
- **odd**: record the plugin install CLI plan and slice 1 evidence ([aa3f85e](https://github.com/cutver/cutver/commit/aa3f85ebde97928c1b996bed39d64bbb5ebe6afe)) by @Row0902
- **odd**: record the runner proof and close the #174 tasks ([c9599e4](https://github.com/cutver/cutver/commit/c9599e4abb7f533079bcf1e375bfaf6af9fc17eb)) by @Row0902
- **odd**: require a noise-aware protocol before timing the size profile ([21cdfd2](https://github.com/cutver/cutver/commit/21cdfd250242acaf207428a45cc8afb12f9bd651)) by @Row0902
- **odd**: close the size spike with its outcome and recommendation ([c07d49b](https://github.com/cutver/cutver/commit/c07d49bb8eb49a9a34bdfcb1e636dea784635c6f)) by @Row0902
- **odd**: record the plugin-feature size spike ([c6a04eb](https://github.com/cutver/cutver/commit/c6a04eb09f747a0f6ca31b2153064e39d3845e68)) by @Row0902
- **odd**: record the plugins-feature CI coverage evidence ([dc86be7](https://github.com/cutver/cutver/commit/dc86be7d4b71ea7bbbb1ebf62987a680562e601e)) by @Row0902

### 🐛 Bug Fixes
- **plugin**: keep the [plugins] parent implicit on add and remove ([32e881e](https://github.com/cutver/cutver/commit/32e881e37a2148a908d21f9fd7fccebef900f51f)) by @Row0902
- **ci**: pass -f Containerfile to the alpine build in the verification workflow ([3c20072](https://github.com/cutver/cutver/commit/3c20072b41e09a3f7df8d4ca29cb632dac0e89ef)) by @Row0902
- **plugin**: tell the user of a lean binary how to get plugin support ([7f0f6d6](https://github.com/cutver/cutver/commit/7f0f6d67ccebceaee6cbd68916a934ed59b771e9)) by @Row0902
- **container**: touch every workspace member's sources before the real build ([d3a6849](https://github.com/cutver/cutver/commit/d3a6849520c365f85f0cab5df15e2ca8d638b57f)) by @Row0902
- **container**: copy the workspace member manifest into the image ([bb33b4e](https://github.com/cutver/cutver/commit/bb33b4e163760191576b88c3d596f82e2d6411af)) by @Row0902

### 🚀 Features & Enhancements
- **plugin**: add `cutver plugin add` with a verified digest gate ([988d7fa](https://github.com/cutver/cutver/commit/988d7faea08cd393edffb4cb6c4e454e2404791b)) by @Row0902
- **plugin**: add plugin list and a surgical plugin remove ([1203692](https://github.com/cutver/cutver/commit/12036922384f7ffe299ea40766c787627a41c959)) by @Row0902
- **plugin**: add a typed registry client behind the plugins feature ([0f96632](https://github.com/cutver/cutver/commit/0f96632be92e8f110a0fb617093d714aa601c4b3)) by @Row0902
- **plugin**: fail closed on an unresolvable plugin cache root ([d42b625](https://github.com/cutver/cutver/commit/d42b625f28f4f180709088c161d08592d06a9eb2)) by @Row0902

### 🛠️ Maintenance & Dependencies
- **ci**: record the lean-image guard and remove the throwaway workflow ([f2ad074](https://github.com/cutver/cutver/commit/f2ad074405e9dcab65b5c636dcd788d7db77d030)) by @Row0902
- **ci**: record the musl/Alpine run and guard the Containerfile knob's default ([0af7dc5](https://github.com/cutver/cutver/commit/0af7dc510179dbc3bbe2522c0c0305dd25dde685)) by @Row0902
- **ci**: verify the plugins feature on the musl targets and the Alpine image ([096fa8a](https://github.com/cutver/cutver/commit/096fa8ad8ffabb2258876aacfad9574d5ba37a95)) by @Row0902

### 🛠️ Maintenance & Dependencies
- cover the plugins feature on every target OS ([18e514d](https://github.com/cutver/cutver/commit/18e514d7e173a8692c740c6748e20e12f09d8889)) by @Row0902

### 👥 Contributors
- @Row0902


---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.12.0...v0.13.0 • *CI Build #19*
## [v0.12.0] - 2026-10-09
### ⚠️ Breaking Changes
- **plugin**: type the invocation operation and couple it to the capability ([763c244](https://github.com/cutver/cutver/commit/763c2444f5beb69ba1a069e48c20bc177f31f155)) by @Row0902
  > ⚠️ **Migration**: the plugin invocation carries typed fields. The JSON wire
- **plugin**: replace capability-as-export ABI with an explicit invocation envelope ([3710632](https://github.com/cutver/cutver/commit/371063249b990c9a9c0faebbe63b4cb33e9a8ed4)) by @Row0902
  > ⚠️ **Migration**: plugins must export `invoke` instead of an export named after

### 🐛 Bug Fixes
- **test**: tolerate CRLF when reading the byte-significant wire fixture ([01e8dba](https://github.com/cutver/cutver/commit/01e8dba5afad8fd57d0ed02f3e546b7a17a1c108)) by @Row0902
- **contract**: surface swallowed degradations and restore domain boundary purity ([fe249d7](https://github.com/cutver/cutver/commit/fe249d70d6d2f240837c9b1d718665cae239460d)) by @Row0902
- **ci**: escape changelog heading match in release notes extraction ([d9c8979](https://github.com/cutver/cutver/commit/d9c8979c984a1f89a0a5c0f390809f736d624898)) by @Row0902

### 📚 Documentation
- **odd**: index the deferred findings and point them at their issues ([963fde9](https://github.com/cutver/cutver/commit/963fde961b8b7077b6c145d40a050033dc762ff2)) by @Row0902
- **odd**: record the cutver-pdk extraction evidence ([6458522](https://github.com/cutver/cutver/commit/6458522fe7954d75b622aa591148528e71925691)) by @Row0902
- **rfc**: document the plugin invocation contract ([328a0b3](https://github.com/cutver/cutver/commit/328a0b3c1ab2a368df7842d2d30aef272744c6ba)) by @Row0902
- **odd**: record contract-compliance-hardening evidence and the RDD false positive ([680636f](https://github.com/cutver/cutver/commit/680636fd8611b31d6dd53e6dd100f90b208a7384)) by @Row0902

### 🔄 Code Refactoring
- **plugin**: move the wire contract into a shared cutver-pdk crate ([c08fb2a](https://github.com/cutver/cutver/commit/c08fb2a4606b931152a0fd9bfe9b7db4708633bd)) by @Row0902

### 🛠️ Maintenance & Dependencies
- **plugin**: pin the plugin wire contract with a golden fixture ([61c2720](https://github.com/cutver/cutver/commit/61c27204f1bff189222874e1b22906f9f9c0c01d)) by @Row0902

### 🚀 Features & Enhancements
- **changelog**: compute first-time contributors and expose release context to plugins ([fab9c1c](https://github.com/cutver/cutver/commit/fab9c1cc4dd1e37a346f105c0a222441c2dd4b3b)) by @Row0902

### 👥 Contributors
- @Row0902


---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.11.0...v0.12.0 • *CI Build #17*
## [v0.11.0] - 2026-10-08
### 🚀 Features & Enhancements
- **plugin**: introduce versioning.v1 DTOs and pluggable bump strategy engine in [#158](https://github.com/cutver/cutver/pull/158) ([d4d8660](https://github.com/cutver/cutver/commit/d4d86607e873d94dab3af7a3c578a57dd67fb6d9)) by @Row0902
- **plugin**: wire changelog.v1 capability into release notes formatting pipeline in [#157](https://github.com/cutver/cutver/pull/157) ([7a5954e](https://github.com/cutver/cutver/commit/7a5954e04580b84302be759447e61c0db69b98f0)) by @Row0902
- **plugin**: wire manifest.v1 capability into manifest discovery and mutation pipeline in [#156](https://github.com/cutver/cutver/pull/156) ([3627049](https://github.com/cutver/cutver/commit/36270491b78ad643c20040b87cac64606df97a05)) by @Row0902
- **cli**: add Git-style external subcommand dispatch for cutver-* executables in [#151](https://github.com/cutver/cutver/pull/151) ([ae76fb5](https://github.com/cutver/cutver/commit/ae76fb55be130d9690a84a6f118b4e746d6a85a6)) by @Row0902
- **plugin**: implement WasmDriver with Extism runtime behind feature flag in [#150](https://github.com/cutver/cutver/pull/150) ([89fc2b3](https://github.com/cutver/cutver/commit/89fc2b3e2742edda12f897925a689d5c9766eabf)) by @Row0902
- **plugin**: wire lifecycle hooks into two-phase mutation pipeline in [#149](https://github.com/cutver/cutver/pull/149) ([542efed](https://github.com/cutver/cutver/commit/542efed04f9ab047f410b9dee29e9119a2d02f00)) by @Row0902
- **plugin**: implement PluginManager and declarative config orchestration in [#148](https://github.com/cutver/cutver/pull/148) ([cca7e26](https://github.com/cutver/cutver/commit/cca7e267da59ee87cc72bb11416994159800bd6b)) by @Row0902
- **plugin**: implement ProcessDriver with JSON IPC and timeout isolation in [#144](https://github.com/cutver/cutver/pull/144) ([7200c24](https://github.com/cutver/cutver/commit/7200c2417abb7ae37f91317237d44671b55aeac8)) by @Row0902
- **plugin**: introduce microkernel types, DTOs, and Pillar VI contract in [#32](https://github.com/cutver/cutver/pull/32) ([447e322](https://github.com/cutver/cutver/commit/447e322f0818479a7459afeef5b2dfa87241b6e3)) by @Row0902
- **skills**: track cutver project skills and symlinks ([c02f265](https://github.com/cutver/cutver/commit/c02f265f7d149670a296e0341c60edde8ed3156e)) by @Row0902
- **container**: official OCI container packaging and GHCR publishing workflow in [#128](https://github.com/cutver/cutver/pull/128) ([d12e918](https://github.com/cutver/cutver/commit/d12e918e8f2cdc79b40e24bfc4466ebcabc56c14)) by @Row0902

### 🔄 Code Refactoring
- **plugin**: eliminate unwrap in wasm loader by propagating PluginName ([bac7fae](https://github.com/cutver/cutver/commit/bac7faec4fb403d85516d9a8f2c815cb103f0ce1)) by @Row0902

### 🐛 Bug Fixes
- **cli**: resolve batch files and PATHEXT extensions on Windows for external subcommands in [#152](https://github.com/cutver/cutver/pull/152) ([b721007](https://github.com/cutver/cutver/commit/b721007b6f2cbd831e44d23e760e0303d22800e3)) by @Row0902

### 📚 Documentation
- **rfc**: evolve RFC 0001 to Microkernel & Unified Plugin Engine in [#32](https://github.com/cutver/cutver/pull/32) ([d4812e4](https://github.com/cutver/cutver/commit/d4812e4db9353e6559e8f1722e675c20a0cc701c)) by @Row0902
- **rfc**: fix target versions to v0.11.0 / v0.12.0 in RFC 0001 ([5ded749](https://github.com/cutver/cutver/commit/5ded7497900e035b2631e2894fc78c381ddae5a9)) by @Row0902
- **rfc**: add RFC 0001 for Extism WebAssembly plugin architecture in [#32](https://github.com/cutver/cutver/pull/32) ([c174ea5](https://github.com/cutver/cutver/commit/c174ea5db0f2007a8fea9d6ffa1a0451e2b56f26)) by @Row0902
- **readme**: reflect expanded 8-skill catalog from cutver/skills in [#143](https://github.com/cutver/cutver/pull/143) ([f9c6ffb](https://github.com/cutver/cutver/commit/f9c6ffb334d0df1a7d74391f9c493219528d01d6)) by @Row0902
- **odd**: record commit hash and PR evidence for WSLC guide ([5e87910](https://github.com/cutver/cutver/commit/5e87910bfdf8b2a64e7e0eedbe69fcae1478d9b9)) by @Row0902
- **integrations**: add WSL Containers (wslc) execution guide in [#138](https://github.com/cutver/cutver/pull/138) ([2bc66f5](https://github.com/cutver/cutver/commit/2bc66f5f1871448fea22c05947c47ee8ad62ad2f)) by @Row0902
- **contract**: formalize cognitive doc design and transversal skill governance in Pillar IV in [#134](https://github.com/cutver/cutver/pull/134) ([de75eab](https://github.com/cutver/cutver/commit/de75eab97644d869d059f6a209056a4fee6e96ad)) by @Row0902
- restructure documentation into modular subfolders and cognitive line budgets in [#132](https://github.com/cutver/cutver/pull/132) ([097be2e](https://github.com/cutver/cutver/commit/097be2e2e7884e757fcbcbdc33be4808b8b3d6ac)) by @Row0902
- **readme**: apply cognitive doc design, new dogfooding hook, and v0.10.0 feature guides ([270191c](https://github.com/cutver/cutver/commit/270191c18a3c2b0fb2bd8177af5bb933d85b464e)) by @Row0902

### 🛠️ Maintenance & Dependencies
- **container**: enable latest tag when building on main branch in [#136](https://github.com/cutver/cutver/pull/136) ([4252ae6](https://github.com/cutver/cutver/commit/4252ae6ddb0496b08ce4139bb75d9e9ca08d11f1)) by @Row0902

### 👥 Contributors
- @Row0902


---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.10.0...v0.11.0 • *CI Build #16*
## [v0.10.0] - 2026-10-04
### 🔄 Code Refactoring
- **changelog**: upgrade release template with group_by_type, breaking migration details, and env helpers ([fcf00b5](https://github.com/cutver/cutver/commit/fcf00b58e7681f884e0997db3a2548c703fd916f)) by @Row0902
- **cli**: drop release.toml, workspace-relative diagnostics, dry-run polish, and WSL browser support in [#124](https://github.com/cutver/cutver/pull/124) ([44d0860](https://github.com/cutver/cutver/commit/44d0860f94aa55b5bd7b113561c5ccdf8131db83)) by @Row0902
- **domain**: introduce ManifestPath domain newtype and enforce forward-slash normalization in [#122](https://github.com/cutver/cutver/pull/122) ([27e89cb](https://github.com/cutver/cutver/commit/27e89cb48125c1c5ed2d735612f7693408206144)) by @Row0902
- **changelog**: modularize template evaluation, body rendering, and tests in [#120](https://github.com/cutver/cutver/pull/120) ([7b88787](https://github.com/cutver/cutver/commit/7b887872727a4240ab45361d60be375055b34a98)) by @Row0902
- **bump**: modularize bump domain types, errors, and test suite in [#118](https://github.com/cutver/cutver/pull/118) ([559c073](https://github.com/cutver/cutver/commit/559c07303ddff1bdcbcf54a956bb92eb00c3c8e6)) by @Row0902
- **init**: modularize configuration scaffolding, templates, and runner in [#116](https://github.com/cutver/cutver/pull/116) ([59ddf23](https://github.com/cutver/cutver/commit/59ddf2391c8cc62b10eedaf8c5919d4630682a2d)) by @Row0902
- **cli**: modularize CLI args definitions and normalization in [#114](https://github.com/cutver/cutver/pull/114) ([d12f0be](https://github.com/cutver/cutver/commit/d12f0be3afb710e2c6c149554cd8263e5195ceca)) by @Row0902
- **changelog**: modularize historical extraction engine and tests in [#112](https://github.com/cutver/cutver/pull/112) ([3dc55d6](https://github.com/cutver/cutver/commit/3dc55d6b0eeb4802f7107f5e60c4be397dba56bf)) by @Row0902
- **conventional**: modularize commit parser, types, and bump deduction in [#110](https://github.com/cutver/cutver/pull/110) ([f1fe45b](https://github.com/cutver/cutver/commit/f1fe45b537f195fa86428eb9b1b43eaa48b44b55)) by @Row0902
- **bump**: modularize mutation execution engine and doctor checks in [#108](https://github.com/cutver/cutver/pull/108) ([6386dc1](https://github.com/cutver/cutver/commit/6386dc1fb04a4d0961a74706c5a85e2b9bc061b1)) by @Row0902
- **cli**: modularize runner orchestration into focused handlers in [#106](https://github.com/cutver/cutver/pull/106) ([93d6118](https://github.com/cutver/cutver/commit/93d6118f25db09b2301951d99ee7de285ffc8182)) by @Row0902
- **git**: modularize git engine and introduce CommitSha newtype in [#104](https://github.com/cutver/cutver/pull/104) ([d90c423](https://github.com/cutver/cutver/commit/d90c423781da5a840bfab48c8818060320a6e662)) by @Row0902
- **changelog**: modularize context module and deduplicate chained PR references in [#102](https://github.com/cutver/cutver/pull/102) ([6cf1498](https://github.com/cutver/cutver/commit/6cf1498fb77de6636c6951bb1ce5976344dee34f)) by @Row0902
- **bump**: implement RAII MutationTransaction guard and eliminate procedural rollbacks in [#98](https://github.com/cutver/cutver/pull/98) ([e452998](https://github.com/cutver/cutver/commit/e45299856260335569bd4eb6a9bc8c6a59533552)) by @Row0902
- **changelog**: centralize ReleaseContext resolution and primary manifest version lookup in [#96](https://github.com/cutver/cutver/pull/96) ([154e176](https://github.com/cutver/cutver/commit/154e176b0d0681ba3a21e1cb15b8f5d688e6ba70)) by @Row0902
- **domain**: introduce TagName and TagPrefix newtypes and unify tag normalization in [#94](https://github.com/cutver/cutver/pull/94) ([d3915b8](https://github.com/cutver/cutver/commit/d3915b832d9d89332aee56f6350552b39504ed4d)) by @Row0902
- **bump**: compute changelog update in memory during phase 1 before disk mutation in [#89](https://github.com/cutver/cutver/pull/89) ([7d64178](https://github.com/cutver/cutver/commit/7d64178091ce7056fa0cfa87071cd2c4fe6af5f4)) by @Row0902

### 🚀 Features & Enhancements
- **changelog**: template resolution against root_dir, fail-fast template errors, commit body/breaking details, and MiniJinja helpers in [#126](https://github.com/cutver/cutver/pull/126) ([84b67f1](https://github.com/cutver/cutver/commit/84b67f18a60ae284dee3945dff7fe4fb833c7a93)) by @Row0902
- **cli**: terminal UX & accessibility: workspace-relative paths, OSC 8 hyperlinks, and 'cutver open' command in [#90](https://github.com/cutver/cutver/pull/90) ([b02b081](https://github.com/cutver/cutver/commit/b02b08142fbddcb6094b86cd2eb8a3a5a1ef496e)) by @Row0902

### 📚 Documentation
- **contract**: align quantitative line budgets with rust-craft global skill ([286154a](https://github.com/cutver/cutver/commit/286154a6b0ab024e4b04e0c3b0316912fdeeb0b2)) by @Row0902
- **contract**: formalize concurrency boundaries, RAII rollback, newtypes, and single-source-of-truth invariants ([1646ee8](https://github.com/cutver/cutver/commit/1646ee8d4f336bc45ac4ff8a3d744f82001073e3)) by @Row0902

### ⚡ Performance Improvements
- **engine**: parallelize read-only manifest compute, drift checks, and directory discovery with rayon in [#100](https://github.com/cutver/cutver/pull/100) ([3a20844](https://github.com/cutver/cutver/commit/3a208443e8d92cd8065193e50820a48abfe0f4dc)) by @Row0902
- **git**: adopt Rust 1.99 in-place zero-allocation string conversions and set MSRV in [#92](https://github.com/cutver/cutver/pull/92) ([3fd2000](https://github.com/cutver/cutver/commit/3fd20002d80f267169923e1b315da6d9228dac6a)) by @Row0902

### 🐛 Bug Fixes
- **git**: check remote tag collisions in preflight before mutating workspace in [#88](https://github.com/cutver/cutver/pull/88) ([bbe7e4d](https://github.com/cutver/cutver/commit/bbe7e4d2ddb94244b99aa57a8cc264ca22a9d7e3)) by @Row0902
- **changelog**: preserve original file line endings (LF vs CRLF) in changelog updates in [#87](https://github.com/cutver/cutver/pull/87) ([3cd1bf3](https://github.com/cutver/cutver/commit/3cd1bf37ab4c819ed12abcf7786ae45c8c8a4f6a)) by @Row0902
- **manifest**: eliminate expect() in production code for GradleEditor in [#86](https://github.com/cutver/cutver/pull/86) ([9e35a95](https://github.com/cutver/cutver/commit/9e35a95d085729d9bfbdc8e80c52a8ab29aba36a)) by @Row0902

### 👥 Contributors
- @Row0902


---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.9.1...v0.10.0 • *CI Build #14*
## [v0.9.1] - 2026-09-28
### 🐛 Bug Fixes
- **cli**: enrich raw git commits in changelog commands and build release binary from source (#84) in [#84](https://github.com/cutver/cutver/pull/84) ([36e7e16](https://github.com/cutver/cutver/commit/36e7e16e47a877b894b8221592daea3306b39040)) by @Row0902

### 📚 Documentation
- **odd**: record completion evidence for cli raw commits fix ([74a83d3](https://github.com/cutver/cutver/commit/74a83d3ab11e6ab8b041a3cbdc2625df9d6a39d3)) by @Row0902
- **changelog**: hydrate v0.9.0 release notes and guard release workflow tag detection [skip ci] ([5ddab07](https://github.com/cutver/cutver/commit/5ddab073ac460e6d075005b7cd8b10884ee81266)) by @Row0902

### 👥 Contributors
- @Row0902

---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.9.0...v0.9.1
## [v0.9.0] - 2026-09-28
### 🚀 Features & Enhancements
- **config**: add [project] table and expose project_name in release context (#82) in [#83](https://github.com/cutver/cutver/pull/83) ([2375d5c](https://github.com/cutver/cutver/commit/2375d5cda502aadb9363db3006b1f8d6475801a0)) by @Row0902
- **changelog**: declarative commit line formatting (c.line) and rich category pre-rendering (#80) in [#81](https://github.com/cutver/cutver/pull/81) ([40b1aab](https://github.com/cutver/cutver/commit/40b1aab5f7ca639e5c6ae25149ae1e008acba524)) by @Row0902
- **cli**: structured JSON export for release context (--json flag) (#66) in [#78](https://github.com/cutver/cutver/pull/78) ([0c8511d](https://github.com/cutver/cutver/commit/0c8511d89d24aa9be3e7b28e635aaf7c5bd6c279)) by @Row0902
- **changelog**: ANSI-styled terminal rendering for changelog commands in interactive TTY (#72) in [#77](https://github.com/cutver/cutver/pull/77) ([8fdd65a](https://github.com/cutver/cutver/commit/8fdd65a708f7fbc83bd1800c13d4361aa6524986)) by @Row0902
- **doctor**: structured status grid dashboard for 'cutver doctor' (#71) in [#76](https://github.com/cutver/cutver/pull/76) ([946bd38](https://github.com/cutver/cutver/commit/946bd38aad466aad1c38270e6b0dd1868c341210)) by @Row0902
- **cli**: tree-structured release plan layout and simulation banner for 'cutver bump' (#69) in [#75](https://github.com/cutver/cutver/pull/75) ([e7a89e9](https://github.com/cutver/cutver/commit/e7a89e983447116bb10fb4d30f0fbe5d526019d0)) by @Row0902
- **bump**: explain SemVer deduction rationale in 'cutver bump auto' (#70) in [#74](https://github.com/cutver/cutver/pull/74) ([b8494c5](https://github.com/cutver/cutver/commit/b8494c5f9f05ee86a9abf4ed8b1694fa494b70a6)) by @Row0902
- **cli**: terminal color hierarchy and TTY/NO_COLOR auto-detection (#68) in [#73](https://github.com/cutver/cutver/pull/73) ([8bbbc22](https://github.com/cutver/cutver/commit/8bbbc22ab3ad1dfb7443f77443af1e5a5452dc44)) by @Row0902
- **templating**: universal MiniJinja interpolation in git messages and publish hooks (#43) in [#67](https://github.com/cutver/cutver/pull/67) ([4e8c1a3](https://github.com/cutver/cutver/commit/4e8c1a3e1b1d8bc229406e9aff471793b5f6c264)) by @Row0902
- **template**: include both PR link and commit hash in release template in [#61](https://github.com/cutver/cutver/pull/61) ([d7bf008](https://github.com/cutver/cutver/commit/d7bf008574077c43c8bfd2f91400e56e3ae096a9)) by @Row0902

### 📚 Documentation
- **readme**: add visual CLI showcase screenshots and fix emojis ([c587af8](https://github.com/cutver/cutver/commit/c587af8ec78bfa012060891319f72bfd16fb6fd8)) by @Row0902
- **readme**: clarify homebrew 6.0+ tap trust syntax in [#64](https://github.com/cutver/cutver/pull/64) ([02fc599](https://github.com/cutver/cutver/commit/02fc599418cbddaa1da8d766e3de9714391ac3a0)) by @Row0902
- **readme**: add homebrew installation guide for macos and linux in [#63](https://github.com/cutver/cutver/pull/63) ([b93afdd](https://github.com/cutver/cutver/commit/b93afddf859de5344d387cab98339f56d5d0a159)) by @Row0902
- **readme**: add scoop installation guide for windows in [#62](https://github.com/cutver/cutver/pull/62) ([9a330e6](https://github.com/cutver/cutver/commit/9a330e6890600a8c362d27b389d8d492b584efe5)) by @Row0902
- **changelog**: deduplicate v0.8.0 heading line [skip ci] ([f846947](https://github.com/cutver/cutver/commit/f84694788f5d31373dd04c9df309a6371a3b66a9)) by @Row0902

### 🛠️ Maintenance & Dependencies
- **config**: dogfood floating major tag and MiniJinja release template in [#79](https://github.com/cutver/cutver/pull/79) ([a8eb347](https://github.com/cutver/cutver/commit/a8eb34762462429d75c625120c220431829b9f80)) by @Row0902
- **git**: ignore local linkedin post draft ([2149124](https://github.com/cutver/cutver/commit/21491247d097ce7e8efd0cd16321622b10ffdc95)) by @Row0902
- **git**: ignore local discord post drafts ([3c941aa](https://github.com/cutver/cutver/commit/3c941aa687a7e10df73f59b72b7c0d38d2ea1f44)) by @Row0902

### 👥 Contributors
- @github-actions[bot]
- @Row0902

---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.8.0...v0.9.0

## [v0.8.0] - 2026-09-26

### 🚀 Features & Enhancements
- **changelog**: support clean_description and adopt flagship release template (#57)
- **init**: scaffold rich MiniJinja release template by default and support full templates (#46) (#56)
- **git**: native floating major tags support (v1, v2) in bump, doctor, and publish (#50) (#55)
- **bump**: support first release flag --first-release and -fr (#49) (#54)

### 🐛 Bug Fixes
- **changelog**: filter non-version headings in list_versions and clean duplicate headers (#58)

### ⚡ Performance Improvements
- **cargo**: configure production release profile with fat LTO, strip, and panic abort (#60)

### 🛠️ Maintenance & Dependencies
- remove floating tag prune workaround and enable check-changelog in release workflow (#59)

### 👥 Contributors
- @Row0902

---
**Full Changelog**: https://github.com/cutver/cutver/compare/v0.7.0...v0.8.0
## [v0.7.0] - 2026-09-26

**✨ What's Changed in v0.7.0**

### 🚀 Features & Enhancements
- **init**: align starter cutver.toml template and wire cargo token in ci release (#53)

### 👥 Contributors
- @Row0902

---
**Full Diff**: https://github.com/cutver/cutver/compare/v0.6.0...v0.7.0
## [v0.6.0] - 2026-09-26

**✨ What's Changed in v0.6.0**

### 🚀 Features & Enhancements
- **changelog**: filter out self-referential release commits and ignored scopes (#51) (#52)

### 👥 Contributors
- @Row0902

---
**Full Diff**: https://github.com/cutver/cutver/compare/v0.5.3...v0.6.0
## [v0.5.3] - 2026-09-26

**✨ What's Changed in v0.5.3**

### 📚 Documentation
- **readme**: add ai coding agent skills section and install guide (#48)

### 👥 Contributors
- @Row0902

---
**Full Diff**: https://github.com/cutver/cutver/compare/v0.5.2...v0.5.3
## [v0.5.2] - 2026-09-26

**✨ What's Changed in v0.5.2**

### 📚 Documentation
- update org urls, showcase github actions, and overhaul readme (#47)

### 🛠️ Maintenance & Dependencies
- **config**: add [skip ci] to release commit message

### 👥 Contributors
- @Row0902

---
**Full Diff**: https://github.com/cutver/cutver/compare/v0.5.1...v0.5.2
## [v0.5.1] - 2026-09-25

### 🐛 Bug Fixes
- **changelog**: only break release extraction on versioned headings (#45)

### 🛠️ Maintenance & Dependencies
- automate release pipeline using cutver actions and conditional build matrix

### 📦 Other Changes
- **template**: add sparkle emoji to release notes header
- **template**: restore contributors section in release notes template
- **template**: remove redundant contributors section from release notes template

### 👥 Contributors
- @Row0902

---
**Full Diff**: https://github.com/cutver/cutver/compare/v0.5.0...v0.5.1
## [v0.5.0] - 2026-09-21

### 🚀 Features & Enhancements
- **git**: respect .mailmap and resolve GitHub handles from noreply emails
- **changelog**: dynamic release notes templating with MiniJinja (#42) (#44)

### 🛠️ Maintenance & Dependencies
- **config**: adopt MiniJinja release notes template in cutver.toml and release.yml
- **release**: prepend 'What's Changed' header and append full changelog link in release.yml (#41)

### 📦 Other Changes
- **template**: trim whitespace on release notes template blocks

### 👥 Contributors
- @Row0902

---
**Full Diff**: https://github.com/Row0902/cutver/compare/v0.4.0...v0.5.0
## [v0.4.0] - 2026-09-21

### Features
- **cli**: add cutver init for manifest discovery and cutver.toml generation (#38) (#39)
- **manifest**: native pyproject.toml and modern lockfiles (bun.lock, uv.lock) (#35)
- **doctor**: validate changelog consistency across git tags (#34)
- **cli**: add 'cutver changelog show <version>' primitive (#33)
- **cli**: add 'changelog latest' primitive to extract recent release notes (#26)

### Bug Fixes
- **git**: annotate init_test_repo with #[cfg(test)] to exclude from release builds (#37)

### Refactoring
- **cli**: polish diagnostics, error guidance, and dry-run banner with companion tone (#40)
- **arch**: modularize config, changelog, main, and e2e test suites (#36)

### Documentation
- **odd**: mark all refactoring tasks completed
- **odd**: complete tasks for issue #30
- **odd**: mark PR task as completed in cutver-ci-automate-release-notes.md

### Maintenance
- **release**: extract notes via cutver changelog latest in release.yml (#27)
## [v0.3.1] - 2026-09-20

### Bug Fixes
- **publish**: enforce publish.default_timeout and migrate e2e test fixtures (#24)

### Documentation
- modernize README with freeze SVG demo and author docs/references.md

### Maintenance
- **config**: configure publish.default_timeout in cutver.toml
- **config**: automate cargo publish in cutver.toml publish table
## [v0.3.0] - 2026-09-20

### Features
- **phase1**: adopt cutver.toml, conventional auto bump, and lifecycle hooks (#23)

### Bug Fixes
- unstage git index and restore changelog on stage/commit rollback (#11)
- resolve review findings for Windows types, post-commit tag rollback, and checksum globbing
- cross-platform process tree termination for preflight timeouts (#14)
- halt config discovery at repository boundary and canonicalize symlinks (#13)
- rollback manifests on post-write git errors and check tag in dry-run (#11, #12)
- atomic.rs tempfile collision resilience, fsync, and error cleanup (#10)

### Refactoring
- deduplicate init_git test helper into git::init_test_repo (#16)
- initialize TempFileGuard as active and document cleanup invariants (#15)

### Documentation
- record completed RDD review outcome in task log
- record follow-up tasks evidence for issues #9-#14

### Maintenance
- **config**: enable automated git push in cutver.toml publish table
- match source file name in config defaults test for cross-platform canonical paths
- compare manifest file name in drift test to support macOS and Windows canonical paths
- generate SHA256SUMS and sign release assets using Cosign (#9)

### Other Changes
- cargo fmt atomic.rs
- integrate issue #13 (config discovery boundary and symlinks)
- integrate issues #11 and #12 (bump rollback and dry-run tag check)
## [v0.2.0] - 2026-09-19

- **Format-preserving JSON editor**: Custom byte-span scanner replaces only the version value, preserving key order, indentation, comments, and trailing newlines (#4).
- **Atomic manifest mutations**: Two-phase release pipeline computes all edits in memory before writing with temp-and-rename atomic writes and automatic rollback on failure (#1).
- **Early tag collision abort**: Aborts pre-mutation with actionable guidance when the target release tag already exists (#3).
- **Config-relative paths**: `release.toml` paths and Git root resolve relative to the configuration directory, enabling invocation from any subdirectory (#5).
- **Preflight timeouts**: Optional per-step and global `default_timeout` with Unix process-group kill (`SIGKILL`) prevents hanging verification commands (#2).
- **Semantic changelog idempotency**: Section detection by version key decouples idempotency from the date heading, preventing duplicate entries across re-runs (#6).
- **Type-driven ManifestKind**: Strongly typed enum with serde validation replaces string-based kinds and eliminates silent defaults (#7).
- **Cross-platform CI & binaries**: GitHub Actions test matrix across Ubuntu, macOS, and Windows with automated binary releases for 5 architectures on `v*` tags.
- **Detailed CLI documentation**: Comprehensive help text and argument descriptions for `cutver --help`, `bump`, and `doctor`.

## [v0.1.0] - 2026-09-17

- Initial release: `cutver bump patch|minor|major` and `cutver doctor`,
  driven by `release.toml` with JSON, Cargo.toml, Gradle, and regex manifest editors;
  fail-fast preflight; annotated tags; published to crates.io.
