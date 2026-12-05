//! Unit tests for `[needs.<phase>]` resolution and its schema pass.
//!
//! A sibling file so `needs.rs` stays inside the 400-line production ceiling of `CONTRACT.md`
//! Pillar V.4 (`tests/source_line_budget.rs`), which governs production source only.

use super::*;

fn lookup_from<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |key| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| (*v).to_string())
}

fn phase(env: &[&str], path: &[&str]) -> PhaseNeeds {
    PhaseNeeds {
        env: env.iter().map(|value| (*value).to_string()).collect(),
        path: path.iter().map(|value| (*value).to_string()).collect(),
    }
}

#[test]
fn needs_are_reported_by_phase_then_env_before_path() {
    let needs = Needs {
        bump: phase(&["B"], &[]),
        push: phase(&[], &["p"]),
        publish: phase(&["P1", "P2"], &["q"]),
    };

    let resolved = needs.resolved(Path::new("/repo"), lookup_from(&[("B", "b"), ("P1", "p1")]));

    let reported: Vec<(&str, NeedKind, &str, NeedStatus)> = resolved
        .iter()
        .map(|need| (need.phase, need.kind, need.name.as_str(), need.status))
        .collect();
    assert_eq!(
        reported,
        vec![
            ("bump", NeedKind::Env, "B", NeedStatus::Applied),
            ("push", NeedKind::Path, "p", NeedStatus::Unmet),
            ("publish", NeedKind::Env, "P1", NeedStatus::Applied),
            ("publish", NeedKind::Env, "P2", NeedStatus::Unmet),
            ("publish", NeedKind::Path, "q", NeedStatus::Unmet),
        ]
    );
}

#[test]
fn a_blank_variable_is_unmet() {
    let needs = Needs {
        publish: phase(&["SET", "BLANK", "UNSET"], &[]),
        ..Default::default()
    };

    let statuses: Vec<NeedStatus> = needs
        .resolved(Path::new("/repo"), lookup_from(&[("SET", "value"), ("BLANK", "")]))
        .into_iter()
        .map(|need| need.status)
        .collect();

    assert_eq!(
        statuses,
        vec![NeedStatus::Applied, NeedStatus::Unmet, NeedStatus::Unmet]
    );
}

#[test]
fn a_document_that_declares_nothing_is_empty() {
    assert!(Needs::default().is_empty());
    assert!(
        !Needs {
            push: phase(&["K"], &[]),
            ..Default::default()
        }
        .is_empty()
    );
}

/// The need is met through the injected lookup, never through the host: a key this process may
/// well carry (`HOME`) is absent from the lookup here.
#[test]
fn resolution_reads_only_the_injected_lookup() {
    let needs = Needs {
        push: phase(&["HOME"], &[]),
        ..Default::default()
    };

    let reported = needs.resolved(Path::new("/repo"), |_| None);

    assert_eq!(reported[0].status, NeedStatus::Unmet);
}

#[test]
fn a_tilde_expands_to_the_home_from_the_lookup() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("token"), "x").unwrap();
    let home = dir.path().to_string_lossy().to_string();

    let needs = Needs {
        push: phase(&[], &["~/token"]),
        ..Default::default()
    };

    assert_eq!(
        needs.resolved(Path::new("/elsewhere"), lookup_from(&[("HOME", &home)]))[0].status,
        NeedStatus::Applied
    );
    // No home to expand: unmet, never a guess.
    assert_eq!(
        needs.resolved(Path::new("/elsewhere"), lookup_from(&[]))[0].status,
        NeedStatus::Unmet
    );
}

#[test]
fn a_relative_path_resolves_against_the_workspace_root() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("secrets")).unwrap();
    std::fs::write(dir.path().join("secrets/token"), "x").unwrap();

    let needs = Needs {
        push: phase(&[], &["secrets/token", "secrets/absent"]),
        ..Default::default()
    };

    let statuses: Vec<NeedStatus> = needs
        .resolved(dir.path(), lookup_from(&[]))
        .into_iter()
        .map(|need| need.status)
        .collect();

    assert_eq!(statuses, vec![NeedStatus::Applied, NeedStatus::Unmet]);
}

/// `~someone` is somebody else's home, not this tool's syntax.
#[test]
fn a_tilde_name_stays_a_literal_relative_path() {
    assert_eq!(home_relative("~"), Some(""));
    assert_eq!(home_relative("~/a"), Some("a"));
    assert_eq!(home_relative("~alice/a"), None);
    assert_eq!(home_relative("a/~/b"), None);
}

#[test]
fn a_need_serializes_as_the_documented_four_keys() {
    let need = Need {
        phase: "publish",
        kind: NeedKind::Env,
        name: "CARGO_REGISTRY_TOKEN".to_string(),
        status: NeedStatus::Unmet,
    };

    assert_eq!(
        serde_json::to_string(&need).unwrap(),
        r#"{"phase":"publish","kind":"env","name":"CARGO_REGISTRY_TOKEN","status":"unmet"}"#
    );
}

/// The schema pass over the `[needs]` item, so both table forms are exercised without a full load.
fn check_document(text: &str) -> Result<(), ConfigError> {
    let document = text.parse::<toml_edit::DocumentMut>().expect("a TOML document");
    match document.get("needs") {
        Some(item) => check(item),
        None => Ok(()),
    }
}

#[test]
fn both_spellings_of_a_phase_table_are_accepted() {
    check_document("[needs.publish]\nenv = [\"A\"]\npath = [\"p\"]\n").expect("the table form");
    check_document("needs = { publish = { env = [\"A\"], path = [\"p\"] } }").expect("the inline form");
    check_document("[needs]\n").expect("an empty table declares nothing");
}

#[test]
fn the_schema_pass_names_the_spelling_it_refuses() {
    for (text, table, key) in [
        ("[needs.deploy]\nenv = [\"A\"]\n", "", "deploy"),
        ("[needs.publish]\nnetwork = true\n", "needs.publish", "network"),
        ("[needs]\npublish = { network = true }\n", "needs.publish", "network"),
        ("needs = { push = { registry = \"x\" } }", "needs.push", "registry"),
    ] {
        match check_document(text) {
            Err(ConfigError::NeedsUnknownPhase { phase }) => {
                assert_eq!(table, "", "a phase is refused as a phase: {text}");
                assert_eq!(phase, key);
            }
            Err(ConfigError::UnknownKey {
                table: reported_table,
                key: reported_key,
            }) => {
                assert_eq!((reported_table.as_str(), reported_key.as_str()), (table, key), "{text}");
            }
            other => panic!("expected {text:?} to be refused, got {other:?}"),
        }
    }
}

#[test]
fn an_inline_unknown_phase_is_refused() {
    // Serde ignores an unknown field inside `[needs]`, so the schema pass is the only thing that can
    // name these — and it has to name them whatever shape the value has, table or not.
    for text in [
        "needs = { deploy = { env = [\"A\"] } }",
        "needs = { deploy = \"x\" }",
        "needs = { deploy = [\"x\"] }",
    ] {
        match check_document(text) {
            Err(ConfigError::NeedsUnknownPhase { phase }) => assert_eq!(phase, "deploy", "{text}"),
            other => panic!("expected the inline phase to be refused, got {other:?}"),
        }
    }
}
