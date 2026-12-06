//! The deprecation table and the scan that finds a deprecated spelling in `cutver.toml`.
//!
//! `CONTRACT.md` Pillar IV.2 requires deprecated syntax to keep working **and** to warn, and Pillar
//! VII.2 requires a surface to be deprecated before it is removed, with a warning the consumer can
//! act on. One row per deprecated spelling is the whole registry: the sentence a consumer reads is
//! rendered from the row, never written at a call site, so a rename cannot ship without saying what
//! it replaced and which release removes it.
//!
//! **The table is empty in 1.0.0, on purpose.** The six rows it carried were deprecated in v0.22.0
//! (#348) and removed here, three releases later (S9): `[version] source`, the two legacy `[[manifest]]`
//! `kind` values, `[project] name` and the two inert `[version] strategy` values. Their tolerance is
//! gone with them, so the spellings are refused by the loader instead of warned about. What stays is the
//! channel — this table, the sentence rendering, [`crate::warnings::WarningSink`] and `doctor --json`'s
//! `warnings` array — because it is the machinery the next rename needs, and a release that keeps a
//! channel has to keep it honest in both directions: a 1.0.0 that behaved as if a row existed would be
//! the same false sentence in the other direction. The migration lives in
//! `docs/reference/configuration.md` § "Removed in 1.0.0".
//!
//! The scan is structural — it walks the parsed document — so a deprecated spelling is found where
//! it is used, never where it happens to appear in a comment or an unrelated value. With no row in the
//! table there is nothing for it to find, and the tests below say so rather than leaving it implicit.

use toml_edit::DocumentMut;

use super::types::ConfigError;

/// The release that removed the spellings this table used to carry.
///
/// Those rows named it and v1.0.0 shipped their removal, so no row reads this value today. It stays
/// written down because the number belongs here and nowhere else: a row added for a later release
/// carries the release that will remove it in its own `removal`, and that release has to be one still
/// ahead of the reader — naming the version they are running is the sentence this release corrected.
pub const REMOVAL_VERSION: &str = "1.0.0";

/// What a deprecated spelling does instead of what a reader expects.
///
/// The two variants are the two truths a row can report, and they cannot be written as one another:
/// a rename has a replacement to point at, and an inert spelling has none — only a reason. The same
/// shape `GrantEffect` (`src/cli/doctor/plugins.rs`) uses for "applied" and "ignored".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeprecationKind {
    /// A rename: the spelling still parses, and `canonical` is what to write instead.
    Renamed { canonical: &'static str },
    /// Accepted and inert: nothing replaces the spelling, so the row says why nothing happens.
    Ignored { reason: &'static str },
}

/// One deprecated spelling: where it lives, what happens instead, and the release that removes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deprecation {
    /// The table the spelling lives in, as a reader of `cutver.toml` writes it.
    pub surface: &'static str,
    /// The spelling itself: a key, or a key and its value when the value is what changed.
    pub spelling: &'static str,
    /// What the spelling does instead: a replacement, or the reason nothing happens.
    pub kind: DeprecationKind,
    /// The release that removes the deprecated spelling.
    pub removal: &'static str,
}

impl Deprecation {
    /// The one sentence this entry warns with, in one voice for both kinds.
    ///
    /// A rename: `<surface>.<spelling> is deprecated, use <canonical>; it will be removed in <removal>`.
    /// An inert spelling: `<surface>.<spelling> is accepted and has no effect (<reason>); it will be
    /// removed in <removal>` — a warning with no replacement still has to say what happens instead.
    pub fn message(&self) -> String {
        match self.kind {
            DeprecationKind::Renamed { canonical } => format!(
                "{}.{} is deprecated, use {}; it will be removed in {}",
                self.surface, self.spelling, canonical, self.removal
            ),
            DeprecationKind::Ignored { reason } => format!(
                "{}.{} is accepted and has no effect ({}); it will be removed in {}",
                self.surface, self.spelling, reason, self.removal
            ),
        }
    }
}

/// Every spelling the loader still accepts but the contract has deprecated.
///
/// **Empty in 1.0.0.** The six rows this table carried are gone, together with the loader tolerance
/// that made them load: `[version] source`, `[project]`, `[project] name`, `kind = "toml"` and
/// `kind = "pyproject-toml"` are refused as unknown keys
/// (`crates/cutver-core/src/config/validation/keys.rs`), and the two `[version] strategy` *values* are
/// still accepted, because `strategy` is a key and `"manual"`/`"conventional"` were its values.
///
/// A row re-added here is only half the work, which is why the unit test below fails on purpose: the
/// spelling also needs the loader tolerance that keeps it loading and its own branch in the scan inside
/// [`deprecations_in_document`]. A row without them renders a sentence about a spelling nothing can
/// find — the failure this release fixed.
pub const DEPRECATIONS: &[Deprecation] = &[];

/// Finds every deprecated spelling the document carries, in table order.
pub fn deprecations_in(text: &str) -> Result<Vec<&'static Deprecation>, ConfigError> {
    let doc = text.parse::<DocumentMut>()?;
    Ok(deprecations_in_document(&doc))
}

/// Scans a document and answers what it found, so the loader can keep the answer.
///
/// The scan is the whole of the engine's part: the loader stores the result on the configuration
/// (`Config::deprecations`), and the CLI layer hands it to that invocation's
/// [`crate::warnings::WarningSink`] once the document has loaded (#438, S7). Nothing is rendered
/// here, which is why a document that does not load prints no deprecation to go with its error.
pub fn report(text: &str) -> Result<Vec<&'static Deprecation>, ConfigError> {
    deprecations_in(text)
}

/// The same scan for a caller that already parsed the document, so nothing can fail twice.
pub fn deprecations_in_document(doc: &DocumentMut) -> Vec<&'static Deprecation> {
    in_document(doc)
}

/// The scan itself: every row of [`DEPRECATIONS`] the document carries, in table order.
///
/// The table is empty in 1.0.0, so no document carries a row and this answers nothing for every input.
/// A document that still writes one of the removed spellings never reaches it either — the loader
/// refuses it first, which is the point of the removal — and that is why the answer being empty here is
/// a fact about the release and not a silenced warning.
///
/// A future row needs its own branch below, next to the row in the table. With the row alone the scan
/// would find nothing and the spelling would be tolerated and silent again, so the two changes travel
/// together — as they did for the six rows this release retired.
fn in_document(_doc: &DocumentMut) -> Vec<&'static Deprecation> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tripwire for the empty table, in both directions.
    ///
    /// A row added back here turns 1.0.0's removal into a promise again, and a sentence it renders
    /// would name a release that has already shipped. The assertion failing is the reminder that the
    /// row also needs the loader tolerance and the scan branch; the message says which.
    #[test]
    fn the_table_carries_no_row_in_this_release() {
        assert!(
            DEPRECATIONS.is_empty(),
            "1.0.0 removed the six spellings this table carried. A row added back needs three things at \
             once: the loader tolerance that keeps it loading, its branch in `in_document`, and a \
             removal version still ahead of the reader. Rows: {DEPRECATIONS:?}"
        );
    }

    /// The rename sentence, byte for byte as the channel rendered it while a row existed.
    #[test]
    fn a_rename_sentence_names_the_spelling_its_replacement_and_the_release() {
        let rename = Deprecation {
            surface: "[version]",
            spelling: "source",
            kind: DeprecationKind::Renamed {
                canonical: "current_source",
            },
            removal: REMOVAL_VERSION,
        };

        assert_eq!(
            rename.message(),
            "[version].source is deprecated, use current_source; it will be removed in 1.0.0"
        );
    }

    /// The inert sentence, which has no replacement to name and therefore says why nothing happens.
    #[test]
    fn an_inert_sentence_names_the_spelling_why_nothing_happens_and_the_release() {
        let inert = Deprecation {
            surface: "[project]",
            spelling: "name",
            kind: DeprecationKind::Ignored {
                reason: "the project name comes from the repository",
            },
            removal: REMOVAL_VERSION,
        };

        let message = inert.message();
        assert_eq!(
            message,
            "[project].name is accepted and has no effect (the project name comes from the repository); it will be removed in 1.0.0"
        );
        assert!(
            !message.contains(" is deprecated, use "),
            "an inert spelling has no replacement to name: {message}"
        );
    }

    /// The two kinds stay distinguishable, which is the whole reason there are two: a reader has to be
    /// able to tell a rename to act on from a spelling with nothing to do about it.
    #[test]
    fn the_two_kinds_do_not_render_as_one_another() {
        let rename = Deprecation {
            surface: "[version]",
            spelling: "source",
            kind: DeprecationKind::Renamed {
                canonical: "current_source",
            },
            removal: REMOVAL_VERSION,
        };
        let inert = Deprecation {
            surface: "[version]",
            spelling: "source",
            kind: DeprecationKind::Ignored {
                reason: "nothing reads it",
            },
            removal: REMOVAL_VERSION,
        };

        assert_ne!(rename.message(), inert.message());
        assert!(rename.message().contains(" is deprecated, use "));
        assert!(!inert.message().contains(" is deprecated, use "));
    }

    /// A document that writes a removed spelling scans to nothing: no row matches it, and the loader
    /// refuses the document before any warning could be printed about it.
    #[test]
    fn every_removed_spelling_scans_to_no_deprecation() {
        for document in [
            "[version]\nsource = \"package.json\"\n",
            "version = { source = \"package.json\" }\n",
            "[project]\nname = \"probe\"\n",
            "[version]\nstrategy = \"manual\"\n",
            "[version]\nstrategy = \"conventional\"\n",
            "[version]\ncurrent_source = \"Cargo.toml\"\n\n[[manifest]]\npath = \"Cargo.toml\"\nkind = \"toml\"\n",
            "manifest = [{ path = \"pyproject.toml\", kind = \"pyproject-toml\" }]\n",
        ] {
            assert!(
                deprecations_in(document)
                    .expect("a well-formed document scans")
                    .is_empty(),
                "no row of an empty table can be found in: {document}"
            );
        }
    }

    /// A spelling named only in a comment is not a deprecation, and a document that is not TOML is still
    /// the parse error it always was: the scan reads the document, not the text on a line.
    #[test]
    fn a_comment_is_not_a_deprecation_and_a_broken_document_is_still_a_parse_error() {
        let commented = r#"# source = "package.json" is the old spelling
[version]
current_source = "package.json"
"#;
        assert!(deprecations_in(commented).unwrap().is_empty());
        assert!(matches!(
            deprecations_in("[version\n"),
            Err(ConfigError::DocumentParse(_))
        ));
    }
}
