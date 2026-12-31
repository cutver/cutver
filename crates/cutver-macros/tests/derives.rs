use cutver_macros::{CutverDomainType, CutverError, CutverEvent, cutver_capability, cutver_op};

#[derive(Debug, Clone, PartialEq, Eq, CutverDomainType)]
struct SampleSlug(String);

impl SampleSlug {
    fn parse(raw: &str) -> Result<Self, &'static str> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.contains(' ') {
            return Err("invalid slug");
        }
        Ok(Self(trimmed.to_string()))
    }
}

#[derive(Debug, CutverError)]
enum SampleError {
    #[cutver(code = "missing_file", exit = 1, fix = "create the file")]
    Unit,
    #[cutver(code = "bad_input", exit = 2, fix = "fix the input")]
    Tuple(#[allow(dead_code)] String),
    #[cutver(code = "drift_found", exit = 2, fix = "re-run doctor")]
    Named {
        #[allow(dead_code)]
        detail: String,
    },
}

#[derive(Debug, CutverEvent)]
enum SampleEvent {
    #[cutver(tier = "lifecycle", phase = "load_config")]
    Started,
    #[cutver(tier = "stream", phase = "hooks")]
    Output(#[allow(dead_code)] String),
    #[cutver(tier = "lifecycle", phase = "finished")]
    Done {
        #[allow(dead_code)]
        ok: bool,
    },
}

#[test]
fn domain_type_derives_display_deref_and_validated_serde() {
    let slug = SampleSlug::parse("release-1").expect("valid slug");
    assert_eq!(slug.to_string(), "release-1");
    assert_eq!(slug.as_ref(), "release-1");
    assert_eq!(&*slug, "release-1");

    let json = serde_json::to_string(&slug).expect("serialize");
    assert_eq!(json, "\"release-1\"");

    let decoded: SampleSlug = serde_json::from_str("\"  ok-2  \"").expect("deserialize");
    assert_eq!(decoded, SampleSlug("ok-2".to_string()));

    assert!(serde_json::from_str::<SampleSlug>("\"bad slug\"").is_err());
    assert!(serde_json::from_str::<SampleSlug>("\"   \"").is_err());
}

#[test]
fn error_derive_covers_unit_tuple_and_named_variants() {
    let unit = SampleError::Unit;
    assert_eq!(unit.code(), "missing_file");
    assert_eq!(unit.exit_code(), 1);
    assert_eq!(unit.fix(), "create the file");

    let tuple = SampleError::Tuple("boom".to_string());
    assert_eq!(tuple.code(), "bad_input");
    assert_eq!(tuple.exit_code(), 2);
    assert_eq!(tuple.fix(), "fix the input");

    let named = SampleError::Named {
        detail: "mismatch".to_string(),
    };
    assert_eq!(named.code(), "drift_found");
    assert_eq!(named.exit_code(), 2);
    assert_eq!(named.fix(), "re-run doctor");
}

#[test]
fn event_derive_covers_unit_tuple_and_named_variants() {
    let started = SampleEvent::Started;
    assert_eq!(started.tier_str(), "lifecycle");
    assert_eq!(started.phase_str(), "load_config");

    let output = SampleEvent::Output("line".to_string());
    assert_eq!(output.tier_str(), "stream");
    assert_eq!(output.phase_str(), "hooks");

    let done = SampleEvent::Done { ok: true };
    assert_eq!(done.tier_str(), "lifecycle");
    assert_eq!(done.phase_str(), "finished");
}

#[cutver_op(
    id = "release.apply",
    noun = "release",
    verb = "apply",
    mutating = true,
    requires_authorization = true,
    feature_gate = "plugins"
)]
fn sample_apply() -> &'static str {
    "ok"
}

#[test]
fn cutver_op_emits_sibling_metadata_const_and_preserves_fn() {
    assert_eq!(sample_apply(), "ok");
    assert_eq!(
        SAMPLE_APPLY_META,
        ("release.apply", "release", "apply", true, true, Some("plugins"))
    );
}

#[cutver_capability(id = "check.v1", operations = ["check_run", "check_describe"])]
struct SampleCheckCapability;

#[test]
fn cutver_capability_emits_sibling_metadata_const_and_preserves_item() {
    let _marker = SampleCheckCapability;
    assert_eq!(
        SAMPLECHECKCAPABILITY_CAPABILITY,
        ("check.v1", "cutver.plugin.v1", &["check_run", "check_describe"][..])
    );
}
