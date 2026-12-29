use super::*;

fn parse_hooks(toml_str: &str) -> Hooks {
    #[derive(Deserialize)]
    struct Wrapper {
        hooks: Hooks,
    }
    toml::from_str::<Wrapper>(toml_str).expect("parse hooks").hooks
}

#[test]
fn parses_string_list_and_table_hook_forms() {
    let hooks = parse_hooks(
        r#"
[hooks]
pre_bump = "cargo fmt --check"
post_bump = ["cargo check", "echo done"]
default_timeout = 30
stage_paths = ["schema/api.json"]

[hooks.post_tag]
commands = ["echo tag {tag}"]
when = "stable_only"
channels = ["stable", "rc"]
timeout_seconds = 10
env = { FOO = "bar" }
"#,
    );
    assert!(hooks.validate().is_ok());
    assert_eq!(
        hooks.pre_bump.as_ref().and_then(HookSpec::first_command),
        Some("cargo fmt --check")
    );
    assert_eq!(
        hooks.post_bump.as_ref().map(HookSpec::commands),
        Some(&["cargo check".to_string(), "echo done".to_string()][..])
    );
    let post_tag = hooks.post_tag.as_ref().expect("post_tag");
    assert_eq!(post_tag.when, HookWhen::StableOnly);
    assert!(post_tag.matches_channel("stable"));
    assert!(!post_tag.matches_channel("rc"));
    assert_eq!(post_tag.env.get("FOO").map(String::as_str), Some("bar"));
    assert_eq!(hooks.post_bump_stage_paths(), vec!["schema/api.json"]);
}

#[test]
fn rejects_zero_timeout_escaping_stage_paths_and_stage_paths_on_other_hooks() {
    let bad_timeout = parse_hooks("[hooks]\n[hooks.post_tag]\ncommand = \"echo\"\ntimeout_seconds = 0\n");
    assert!(matches!(
        bad_timeout.validate(),
        Err(ConfigError::HooksInvalidTimeout(ref name)) if name == "post_tag"
    ));

    let bad_path = parse_hooks("[hooks]\nstage_paths = [\"../outside.txt\"]\n");
    assert!(matches!(
        bad_path.validate(),
        Err(ConfigError::TemplatePathInvalid { .. })
    ));

    let wrong_slot = parse_hooks("[hooks.post_commit]\ncommand = \"echo\"\nstage_paths = [\"a.txt\"]\n");
    assert!(matches!(
        wrong_slot.validate(),
        Err(ConfigError::UnknownKey { ref table, ref key }) if table == "hooks.post_commit" && key == "stage_paths"
    ));
}
