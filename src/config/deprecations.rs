//! The deprecation table and the scan that finds a deprecated spelling in `cutver.toml`.
//!
//! `CONTRACT.md` Pillar IV.2 requires deprecated syntax to keep working **and** to warn, and Pillar
//! VII.2 requires a surface to be deprecated before it is removed, with a warning the consumer can
//! act on. One row per deprecated spelling is the whole registry: the sentence a consumer reads is
//! rendered from the row, never written at a call site, so a rename cannot ship without saying what
//! it replaced and which release removes it.
//!
//! The scan is structural — it walks the parsed document — so a deprecated spelling is found where
//! it is used, never where it happens to appear in a comment or an unrelated value.

use toml_edit::{DocumentMut, Item, Table, Value};

use super::types::ConfigError;

/// The release that removes every spelling this table has deprecated.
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
/// The first three are `#[serde(alias)]` renames that used to resolve silently, which is exactly the
/// shape Pillar IV.2 forbids: they keep working, and now they say so.
///
/// The last three are accepted and inert (ADR-0006 rule 4's honesty pass): the host parses them and
/// reads neither, so they are marked rather than removed and rather than made effective. The rows are
/// listed in the order the scan reports them.
pub const DEPRECATIONS: &[Deprecation] = &[
    Deprecation {
        surface: "[version]",
        spelling: "source",
        kind: DeprecationKind::Renamed {
            canonical: "current_source",
        },
        removal: REMOVAL_VERSION,
    },
    Deprecation {
        surface: "[[manifest]]",
        spelling: "kind = \"toml\"",
        kind: DeprecationKind::Renamed {
            canonical: "\"cargo-package\"",
        },
        removal: REMOVAL_VERSION,
    },
    Deprecation {
        surface: "[[manifest]]",
        spelling: "kind = \"pyproject-toml\"",
        kind: DeprecationKind::Renamed {
            canonical: "\"pyproject\"",
        },
        removal: REMOVAL_VERSION,
    },
    Deprecation {
        surface: "[project]",
        spelling: "name",
        kind: DeprecationKind::Ignored {
            reason: "the project name comes from the repository",
        },
        removal: REMOVAL_VERSION,
    },
    Deprecation {
        surface: "[version]",
        spelling: "strategy = \"manual\"",
        kind: DeprecationKind::Ignored {
            reason: "the bump level comes from the command line",
        },
        removal: REMOVAL_VERSION,
    },
    Deprecation {
        surface: "[version]",
        spelling: "strategy = \"conventional\"",
        kind: DeprecationKind::Ignored {
            reason: "the bump level comes from the command line",
        },
        removal: REMOVAL_VERSION,
    },
];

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

/// The table entry for one exact spelling, or nothing when the table stopped carrying it.
fn entry(surface: &str, spelling: &str) -> Option<&'static Deprecation> {
    DEPRECATIONS
        .iter()
        .find(|entry| entry.surface == surface && entry.spelling == spelling)
}

fn in_document(doc: &DocumentMut) -> Vec<&'static Deprecation> {
    let mut present = Vec::new();
    if declares_key(doc.get("version"), "source") {
        note(&mut present, "[version]", "source");
    }
    if declares_key(doc.get("project"), "name") {
        note(&mut present, "[project]", "name");
    }
    if let Some(strategy) = string_value(doc.get("version"), "strategy") {
        note(&mut present, "[version]", &format!("strategy = \"{strategy}\""));
    }
    for kind in manifest_kinds(doc.get("manifest")) {
        note(&mut present, "[[manifest]]", &format!("kind = \"{kind}\""));
    }
    // Table order, so two documents carrying the same spellings read the same way, and a spelling
    // declared twice — an inline `[[manifest]]` array may repeat a `kind` — is reported once.
    DEPRECATIONS.iter().filter(|row| present.contains(row)).collect()
}

/// Records the table entry for one spelling, when the table still carries it.
fn note(found: &mut Vec<&'static Deprecation>, surface: &str, spelling: &str) {
    if let Some(deprecation) = entry(surface, spelling) {
        found.push(deprecation);
    }
}

/// True when a table declares `key`, in either table form.
fn declares_key(item: Option<&Item>, key: &str) -> bool {
    match item {
        Some(Item::Table(table)) => table.contains_key(key),
        Some(Item::Value(Value::InlineTable(table))) => table.contains_key(key),
        _ => false,
    }
}

/// The string a table declares for `key`, in either table form, when it declares one.
fn string_value(item: Option<&Item>, key: &str) -> Option<String> {
    let value = match item {
        Some(Item::Table(table)) => table.get(key)?.as_value()?,
        Some(Item::Value(Value::InlineTable(table))) => table.get(key)?,
        _ => return None,
    };
    value.as_str().map(str::to_owned)
}

/// Every `kind` value the document declares, for both `[[manifest]]` tables and the inline array.
fn manifest_kinds(item: Option<&Item>) -> Vec<String> {
    match item {
        Some(Item::ArrayOfTables(tables)) => tables.iter().filter_map(kind_of_table).collect(),
        Some(Item::Value(Value::Array(entries))) => entries.iter().filter_map(kind_of_value).collect(),
        Some(Item::Value(Value::InlineTable(single))) => {
            single.get("kind").and_then(kind_of_value).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

fn kind_of_table(table: &Table) -> Option<String> {
    match table.get("kind")? {
        Item::Value(value) => kind_of_value(value),
        _ => None,
    }
}

fn kind_of_value(value: &Value) -> Option<String> {
    match value {
        Value::String(kind) => Some(kind.value().to_string()),
        Value::InlineTable(table) => table.get("kind").and_then(kind_of_value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_names_its_surface_what_happens_instead_and_the_removal() {
        for deprecation in DEPRECATIONS {
            let message = deprecation.message();
            assert!(message.starts_with(deprecation.surface), "{message}");
            assert!(message.contains(deprecation.spelling), "{message}");
            assert!(
                message.ends_with(deprecation.removal),
                "a deprecation without a removal version is a warning nobody can act on: {message}"
            );
            match deprecation.kind {
                DeprecationKind::Renamed { canonical } => {
                    assert!(message.contains(canonical), "{message}");
                    assert!(message.contains(" is deprecated, use "), "{message}");
                }
                DeprecationKind::Ignored { reason } => {
                    assert!(message.contains(reason), "{message}");
                    assert!(message.contains("is accepted and has no effect"), "{message}");
                    assert!(
                        !message.contains(" is deprecated, use "),
                        "an inert spelling has no replacement to name: {message}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_rename_sentence_reads_exactly_as_it_did_before_the_inert_rows_existed() {
        let rename = DEPRECATIONS
            .iter()
            .find(|deprecation| deprecation.spelling == "source")
            .expect("the rename row is still in the table");
        assert_eq!(
            rename.message(),
            "[version].source is deprecated, use current_source; it will be removed in 1.0.0"
        );
    }

    #[test]
    fn a_strategy_value_the_host_honours_is_not_a_deprecation() {
        assert!(
            deprecations_in("[version]\nstrategy = \"plugin\"\n")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_spelling_mentioned_only_in_a_comment_is_not_a_deprecation() {
        let document = r#"# source = "package.json" is the old spelling
[version]
current_source = "package.json"
"#;
        assert!(deprecations_in(document).unwrap().is_empty());
    }
}
