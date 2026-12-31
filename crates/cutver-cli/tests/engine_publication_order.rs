//! The publication contract `crates/cutver-core` was extracted under — S10, decided in ADR-0007.
//!
//! The engine became a package of its own, published like `cutver-pdk`: its own version, its own
//! schedule, outside this repository's lockstep bump. That decision has two halves that no compiler
//! and no `cargo build` can check, which is why they are here:
//!
//! - **The declaration half.** The root manifest must name the engine with *both* `path` and
//!   `version`, and that version must be the one the engine's own manifest declares. A path-only
//!   dependency — or a `*` that resolves to anything — compiles here, in every test, on every CI leg
//!   that does not publish, and then fails `cargo publish` at release time. `[publish].commands` runs
//!   after the tag and the branch push, so that failure arrives once the release is already a fact on
//!   the remote: the tag exists, the commit is public, and the crate cannot be re-published under the
//!   same version. This is the shape ADR-0007 §2 promised "a test on the root manifest, not by prose",
//!   and the drift it protects against is the quiet one — bump the engine, forget the declaration, and
//!   the binary packages against the *previously published* API while every local check stays green.
//! - **The ordering half.** The engine has to reach crates.io before the first `cutver` release that
//!   depends on it, because `cargo publish` strips the `path` and resolves the declared version from
//!   the registry. The order is real; the question is only where a releaser reads it. ADR-0007 states
//!   it in `## Consequences` for the record, but a decision record is read once, and the page a
//!   releaser opens before dispatching `release.yml` is `CONTRIBUTING.md` — it already owns the rest of
//!   the release procedure (notes committed before the dispatch, the tag being refused by `cutver bump`
//!   itself). So the order is pinned there, and the assertion below fails naming the sentence that is
//!   missing rather than merely that a page changed.
//!
//! Everything here is arithmetic over files already in the tree: no network, no registry, no `cargo`
//! invocation. It is the local half of a guarantee whose loud half is CI's `Publish dry-run` leg.

use std::path::PathBuf;

const MANIFEST: &str = "crates/cutver-cli/Cargo.toml";
/// The page a releaser reads. Chosen deliberately: `docs/adr/0007-…` holds the decision, and
/// `.github/workflows/publish-crate.yml` is the manual backfill for a release whose publication was
/// paused — neither is opened before a dispatch. `CONTRIBUTING.md` is where the release procedure
/// already lives.
const RELEASE_PAGE: &str = "CONTRIBUTING.md";
const ENGINE: &str = "cutver-core";

fn repo_text(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(relative);
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    raw.replace("\r\n", "\n")
}

/// The body of one TOML table: strictly between its header and the next one, trimmed. Anchored on the
/// header line so a same-named key in another table cannot stand in for it.
fn table<'a>(text: &'a str, manifest: &str, header: &str) -> Vec<&'a str> {
    let marker = format!("[{header}]");
    let mut body = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            inside = trimmed == marker;
            continue;
        }
        if inside {
            body.push(trimmed);
        }
    }
    assert!(
        !body.is_empty(),
        "{manifest} must still declare a [{header}] table; the publication contract below reads it"
    );
    body
}

/// The value of `key` inside an inline table such as `{ version = "0.1.0", path = "…" }`, quoted or
/// bare. `None` when the key is absent — which is exactly what a `path`-only declaration, a `*`
/// requirement written as `workspace = true`, or a renamed key looks like from here.
fn value<'a>(declaration: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key} = ");
    let at = declaration
        .match_indices(&needle)
        .map(|(index, _)| index)
        .find(|index| *index == 0 || matches!(declaration.as_bytes()[index - 1], b'{' | b' ' | b',' | b'\t'))?;
    let rest = &declaration[at + needle.len()..];
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let end = rest.find(['"', ',', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim())
}

/// The declaration the root manifest makes, as one line. Panics with the fix rather than a parse error
/// when the engine is not declared at all.
fn engine_declaration() -> String {
    let root = repo_text(MANIFEST);
    let dependencies = table(&root, MANIFEST, "dependencies");
    let declaration = dependencies
        .iter()
        .find(|line| line.starts_with(ENGINE) && line[ENGINE.len()..].trim_start().starts_with('='))
        .unwrap_or_else(|| {
            panic!(
                "{MANIFEST} [dependencies] must declare {ENGINE}: the binary does not build without it, \
                 and a dependency inherited some other way is one this test cannot see"
            )
        });
    (*declaration).to_string()
}

/// S10 (first half): the engine is declared with `path` *and* `version`. The `path` is what makes it
/// build here; the `version` is what `cargo publish` resolves from the registry once the `path` is
/// stripped out of the packaged manifest. Keeping one without the other is the whole defect.
#[test]
fn the_engine_is_declared_with_both_a_path_and_a_version() {
    let declaration = engine_declaration();
    let path = value(&declaration, "path");
    let version = value(&declaration, "version");

    assert!(
        path.is_some(),
        "{MANIFEST} declares {ENGINE} as `{declaration}` with no `path`: without it this workspace \
         resolves the engine from crates.io, so a change to crates/{ENGINE} is tested nowhere and the \
         build silently uses the last published version"
    );
    assert!(
        version.is_some(),
        "{MANIFEST} declares {ENGINE} as `{declaration}` with no `version`. A `path`-only dependency \
         compiles locally and is rejected by `cargo publish`, which strips the `path` and cannot \
         resolve a package with nothing left to resolve — and it does so at release time, after the tag \
         and the push have already landed. Declare the engine's own version beside the path"
    );
}

// The version must also equal the engine's own, and that half is deliberately **not** a test here.
// Measured, twice, before this comment replaced a fourth assertion: with `path` present, cargo refuses
// a mismatch before any test runs — `error: failed to select a version for the requirement
// cutver-core = "^0.0.9"` while `crates/cutver-core/Cargo.toml` declares `0.1.0`. A ratchet that
// cannot fail claims coverage it does not have, and the toolchain's own refusal is both earlier and
// better worded. What cargo does not refuse is a *range*, which is the next test.

/// S10: a plain exact version, because this declaration is a republishing contract rather than a
/// preference. `*`, `^0.1`, `>=0.1, <0.2` and `0.1` all *resolve* here; the first two also resolve on
/// crates.io to whatever exists at release time, so the version a release was tested against is not the
/// version it ships against — the drift the exact pin exists to remove.
#[test]
fn the_declared_version_is_an_exact_version() {
    let declaration = engine_declaration();
    let declared = value(&declaration, "version")
        .unwrap_or_else(|| panic!("{MANIFEST} must declare a `version` for {ENGINE}; it reads `{declaration}`"));

    for wildcard in ["*", "^", "~", ">", "<", "=", ",", " "] {
        assert!(
            !declared.contains(wildcard),
            "{MANIFEST} declares {ENGINE} with the requirement \"{declared}\" (contains {wildcard:?}). \
             This is a republishing contract: `cargo publish` resolves it from crates.io, so a range lets \
             a release ship against an engine version nobody tested. Pin the exact version"
        );
    }

    // An exact version is `major.minor.patch`, optionally followed by a prerelease or build suffix. The
    // suffix is allowed because crates.io versions carry one; it is the *shape* of the requirement that
    // must be unambiguous, not the absence of a suffix.
    let core = declared.split(['-', '+']).next().unwrap_or(declared);
    let parts: Vec<&str> = core.split('.').collect();
    assert!(
        parts.len() == 3
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())),
        "{MANIFEST} declares {ENGINE} version \"{declared}\", which is not a plain `major.minor.patch`. \
         A partial version (`0.1`) is a caret requirement in disguise, so it resolves to a version this \
         repository never chose"
    );
}

/// One page, one order. Prose collapsed to single spaces so a rewrapped paragraph still reads: a test
/// that fails when a sentence changes lines teaches the next author to delete the assertion.
fn prose(page: &str) -> String {
    page.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// ADR-0007 §1 states the order for the record; this states it where a releaser reads it. Each phrase
/// below is one claim of the contract, asserted separately so the failure names the sentence that is
/// missing instead of reporting a page that "changed".
#[test]
fn the_release_page_states_the_engine_publication_order() {
    let page = repo_text(RELEASE_PAGE);

    // The page under test must still be the release page. If the procedure moves, this test must move
    // with it rather than pass against a page nobody opens.
    assert!(
        page.contains("release.yml"),
        "{RELEASE_PAGE} no longer names `release.yml`, so it is no longer the page that documents how a \
         release is cut. Point RELEASE_PAGE at whichever page owns the procedure now"
    );

    // The order itself, from the two commands as lines: the engine first, the binary's own publish step
    // after it. Line positions, not a substring offset, because `cargo publish -p cutver` is a prefix of
    // `cargo publish -p cutver-core`.
    let engine_step = page
        .lines()
        .position(|line| line.contains("cargo publish -p cutver-core"))
        .unwrap_or_else(|| {
            panic!(
                "{RELEASE_PAGE} must name the engine's own publication command, `cargo publish -p \
                 cutver-core`: it is a manual step outside this repository's release, so a page that does \
                 not print it leaves the releaser to discover it from a failed release"
            )
        });
    let binary_step = page
        .lines()
        .position(|line| line.contains("cargo publish -p cutver") && !line.contains("cutver-core"))
        .unwrap_or_else(|| {
            panic!(
                "{RELEASE_PAGE} must name the binary's own publish step next to the engine's, or the order \
                 it states has nothing to be after. It should say `cargo publish -p cutver` and name \
                 `[publish].commands` as the step that runs it"
            )
        });
    assert!(
        engine_step < binary_step,
        "{RELEASE_PAGE}:{} prints `cargo publish -p cutver` before `cargo publish -p cutver-core` \
         (line {}). The order is the other way round: `cargo publish` strips the `path` and resolves the \
         declared version from crates.io, so a binary released first fails on an engine the registry does \
         not have yet — after the tag exists",
        binary_step + 1,
        engine_step + 1
    );

    let page = prose(&page);
    for (claim, why) in [
        (
            "published from its own version on its own schedule",
            "the engine is not bumped in lockstep with the binary (ADR-0007), so a releaser who assumes one \
             version for the whole repository will skip the step entirely",
        ),
        (
            "only when its API changed",
            "without the trigger, the step reads as part of every release and the engine's version gets \
             bumped for changes it never had",
        ),
        (
            "resolves the declared version from the registry",
            "this is *why* the order exists; without it the order reads as a preference that a busy \
             release can reorder",
        ),
        (
            "after the tag and the push have landed",
            "the failure is late by construction — `[publish].commands` runs after the tag — and a reader \
             who expects an early failure plans the wrong recovery",
        ),
        (
            "Fix the registry state and resume",
            "the recovery is the one the release guards already name for a failed publish step",
        ),
        (
            "never re-tag",
            "a re-cut tag names a different commit, which is a different release",
        ),
    ] {
        assert!(
            page.contains(claim),
            "{RELEASE_PAGE} documents the engine's publication but never says \"{claim}\": {why}. Add the \
             sentence rather than the word"
        );
    }
}
