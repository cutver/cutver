//! The surgical edit behind `cutver gate add|remove`: `[gates] require` and nothing else.
//!
//! The standard is the one `CONTRACT.md:72` requires of every edit and the manifest editors already
//! meet, so the document goes through `toml_edit`: every comment, key order, blank line and byte the
//! key does not own survives. A file whose `require` is spelled single-line, multi-line or with a
//! trailing comma is edited around that key, and a rehearsal ([`Edit::new_text`] without [`apply`])
//! touches nothing at all.
//!
//! [`plan_add`] creates `[gates]` and its key only when the file has neither, because a table nobody
//! declared is not a table a project asked for. [`plan_remove`] keeps the key when the last gate goes:
//! an empty `require = []` is the honest statement that a release requires no gate, and deleting the
//! table would also delete whatever else the project declared in it.
//!
//! Two refusals live here, and they are refusals rather than silent no-ops: a gate that is already
//! declared, and one that is not. Each names the gate and the file, because a mutator that quietly
//! did nothing is a mutator a script cannot trust.

use std::fmt;
use std::fs;
use std::path::Path;

use thiserror::Error;
use toml_edit::{Array, DocumentMut, Item, Table, Value};

use super::GateName;
use crate::atomic::write_atomic;
use crate::config::Config;

/// Which mutator planned an edit. It selects the refusal wording and the verb of the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Add,
    Remove,
}

impl Action {
    /// The subcommand that plans this action, as a message spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
        }
    }

    /// The verb a rehearsal uses: `add` declares a gate, `remove` drops one.
    pub fn verb(self) -> &'static str {
        match self {
            Self::Add => "declare",
            Self::Remove => "remove",
        }
    }

    /// The verb the success line uses, in the past tense this run earned.
    pub fn done(self) -> &'static str {
        match self {
            Self::Add => "declared",
            Self::Remove => "removed",
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A planned edit: the bytes [`apply`] would write, and what the file declares afterwards.
#[derive(Debug, Clone)]
pub struct Edit {
    pub action: Action,
    pub gate: GateName,
    /// The config file, spelled relative to the workspace root with forward slashes.
    pub path: String,
    /// `[gates] require` as the edited document spells it, in declaration order.
    pub require: Vec<GateName>,
    /// The bytes `apply` writes. Nothing else in the file changed.
    pub new_text: String,
}

/// Why a `cutver gate` edit could not be planned or written.
///
/// Every message carries the project's three lines — what happened, `Where:` the moment in the run,
/// and `Fix:` what resolves it — and ends by saying that nothing was written, which is what a mutator
/// owes a caller that may re-run it.
///
/// Every one of them is reported as `FailureCode::Config`, and none of them is a failure class of its
/// own: a gate declared twice, or not declared at all, is a `cutver.toml` problem. The machine
/// contract's codes are stable values every consumer already handles, so a fifth spelling of
/// "the configuration says something the command cannot do" would buy no information and cost a
/// documented surface in every place the codes are enumerated (ADR-0006 rule 4).
#[derive(Debug, Error)]
pub enum EditError {
    #[error(
        "gate '{gate}' is already declared in [gates] require of '{path}'\n  Where: `cutver gate add {gate}`, before anything is written\n  Fix: the gate is already required, so there is nothing to add: `cutver gate list` prints the declaration in its order, and `cutver gate add` takes a gate the file does not declare yet. If you meant to restate it, drop it first (`cutver gate remove {gate}`). Nothing was written."
    )]
    Duplicate { gate: String, path: String },
    #[error(
        "gate '{gate}' is not declared in [gates] require of '{path}'\n  Where: `cutver gate remove {gate}`, before anything is written\n  Fix: `cutver gate remove` drops a gate the file declares, and this one is not there: check the spelling and the case against `cutver gate list`, then name one it reports. Nothing was written."
    )]
    Absent { gate: String, path: String },
    #[error(
        "gate '{gate}' cannot be a gate name: {reason}\n  Where: `cutver gate {action}`, before '{path}' is read\n  Fix: a gate name is letters, digits, '-' and '_', with '.' allowed inside, because it becomes the file name in `[gates] dir`. Rename the gate and re-run. Nothing was written."
    )]
    Name {
        action: Action,
        gate: String,
        reason: String,
        path: String,
    },
    #[error(
        "failed to read '{path}': {reason}\n  Where: `cutver gate {action}`, before anything is written\n  Fix: make '{path}' readable — it is the `cutver.toml` this run resolved — and re-run. Nothing was written."
    )]
    Read {
        action: Action,
        path: String,
        reason: String,
    },
    #[error(
        "failed to parse '{path}': {reason}\n  Where: `cutver gate {action}`, before anything is written\n  Fix: correct the TOML in '{path}' — `cutver doctor` reports what the loader rejects — and re-run. Nothing was written."
    )]
    Parse {
        action: Action,
        path: String,
        reason: String,
    },
    #[error(
        "'{surface}' in '{path}' is not the shape `cutver gate {action}` can edit: {reason}\n  Where: `cutver gate {action}`, before anything is written\n  Fix: write '[gates]' as a table and 'require' as an array of gate names, or delete the key and let `cutver gate add` create it. Nothing was written."
    )]
    Shape {
        action: Action,
        path: String,
        surface: &'static str,
        reason: String,
    },
    #[error(
        "failed to write '{path}': {reason}\n  Where: `cutver gate {action}`, while replacing the file\n  Fix: make '{path}' writable and re-run. The write is atomic, so the file still holds exactly what it held before this run: no partial edit was left behind."
    )]
    Write {
        action: Action,
        path: String,
        reason: String,
    },
}

/// Plans the edit that declares `gate`, refusing one the file already declares.
pub fn plan_add(config: &Config, path: &Path, gate: &GateName) -> Result<Edit, EditError> {
    plan(config, path, gate, Action::Add)
}

/// Plans the edit that drops `gate`, refusing one the file does not declare.
pub fn plan_remove(config: &Config, path: &Path, gate: &GateName) -> Result<Edit, EditError> {
    plan(config, path, gate, Action::Remove)
}

/// Writes a planned edit, atomically.
pub fn apply(edit: &Edit, path: &Path) -> Result<(), EditError> {
    write_atomic(path, edit.new_text.as_bytes()).map_err(|error| EditError::Write {
        action: edit.action,
        path: edit.path.clone(),
        reason: error.to_string(),
    })
}

/// `[gates] dir` exactly as the file declares it, or `None` when the table does not declare one.
///
/// The loader defaults the key, so a loaded [`Config`] cannot tell "declared" from "defaulted", and
/// `cutver gate list --commit` has to: it reports an attestation only for a directory the project
/// named, and says the key is absent instead of quietly reading the default one.
pub fn declared_dir(text: &str) -> Option<String> {
    let document: DocumentMut = text.parse().ok()?;
    document
        .get("gates")?
        .as_table()?
        .get("dir")?
        .as_str()
        .map(str::to_string)
}

/// Plans one edit: read, refuse what must be refused, mutate the one key, render the whole document.
fn plan(config: &Config, path: &Path, gate: &GateName, action: Action) -> Result<Edit, EditError> {
    let label = super::relative(config, path);
    let text = fs::read_to_string(path).map_err(|error| EditError::Read {
        action,
        path: label.clone(),
        reason: error.to_string(),
    })?;
    let mut document = text.parse::<DocumentMut>().map_err(|error| EditError::Parse {
        action,
        path: label.clone(),
        reason: error.to_string(),
    })?;
    let mut require = require_of(&document, action, &label)?;
    match action {
        Action::Add if require.contains(gate) => {
            return Err(EditError::Duplicate {
                gate: gate.to_string(),
                path: label,
            });
        }
        Action::Remove if !require.contains(gate) => {
            return Err(EditError::Absent {
                gate: gate.to_string(),
                path: label,
            });
        }
        _ => {}
    }
    let index = require.iter().position(|declared| declared == gate);
    let array = require_array(&mut document, action, &label)?;
    match action {
        Action::Add => {
            array.push(gate.as_str());
            require.push(gate.clone());
        }
        Action::Remove => {
            array.remove(index.expect("a declared gate has its position"));
            require.retain(|declared| declared != gate);
            // An empty `require = []` is the honest record; a multi-line array that loses its last
            // element would otherwise render as an empty pair of brackets spanning two lines.
            if require.is_empty() {
                *array = Array::new();
            }
        }
    }
    Ok(Edit {
        action,
        gate: gate.clone(),
        path: label,
        require,
        new_text: document.to_string(),
    })
}

/// `[gates] require` as the document declares it. Absent means empty, which is what `add` appends to.
fn require_of(document: &DocumentMut, action: Action, path: &str) -> Result<Vec<GateName>, EditError> {
    let Some(item) = document.get("gates").and_then(|gates| gates.get("require")) else {
        return Ok(Vec::new());
    };
    let array = item.as_array().ok_or_else(|| EditError::Shape {
        action,
        path: path.to_string(),
        surface: "[gates] require",
        reason: "it is not an array".to_string(),
    })?;
    array
        .iter()
        .map(|value| {
            let text = value.as_str().ok_or_else(|| EditError::Shape {
                action,
                path: path.to_string(),
                surface: "[gates] require",
                reason: format!("it holds {}", value.type_name()),
            })?;
            GateName::parse(text).map_err(|error| EditError::Shape {
                action,
                path: path.to_string(),
                surface: "[gates] require",
                reason: error.to_string(),
            })
        })
        .collect()
}

/// The array `add` appends to and `remove` drops from, creating `[gates]` and its key when the file
/// declares neither.
fn require_array<'a>(document: &'a mut DocumentMut, action: Action, path: &str) -> Result<&'a mut Array, EditError> {
    let gates = document.entry("gates").or_insert_with(|| {
        // An explicit table, so the created key renders as `[gates]` instead of a dotted key.
        let mut table = Table::new();
        table.set_implicit(false);
        Item::Table(table)
    });
    let table = gates.as_table_mut().ok_or_else(|| EditError::Shape {
        action,
        path: path.to_string(),
        surface: "[gates]",
        reason: "it is not a table".to_string(),
    })?;
    table
        .entry("require")
        .or_insert_with(|| Item::Value(Value::Array(Array::new())))
        .as_array_mut()
        .ok_or_else(|| EditError::Shape {
            action,
            path: path.to_string(),
            surface: "[gates] require",
            reason: "it is not an array".to_string(),
        })
}
