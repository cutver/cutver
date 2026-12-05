use crate::changelog::build_context;
use crate::changelog::context::InterpolationContext;
use crate::changelog::render::body::{render_body, render_body_with_context};
use crate::changelog::render::template::{interpolate_string, normalize_legacy_tokens, render_template};
use crate::config::Changelog;
use crate::conventional::ConventionalCommit;

#[test]
fn test_render_template_basic() {
    let commits = vec![
        ConventionalCommit::parse("feat(ui): cool button").unwrap(),
        ConventionalCommit::parse("fix: crash on start").unwrap(),
    ];
    let ctx = build_context(
        "1.0.0",
        None,
        "v1.0.0",
        None,
        "2026-03-30",
        None,
        &commits,
        vec!["Alice".into()],
        true,
        "Maintenance and updates.",
    );

    let tpl = "Release {{ version }} ({{ date }}):\n{{ features }}\n{{ fixes }}";
    let res = render_template(tpl, &ctx).unwrap();
    assert_eq!(
        res,
        "Release 1.0.0 (2026-03-30):\n- **ui**: cool button\n- crash on start"
    );
}

#[test]
fn test_render_template_no_html_escape() {
    let commits = vec![ConventionalCommit::parse("feat: add <script> & *markdown* tags").unwrap()];
    let ctx = build_context(
        "1.0.0",
        None,
        "v1.0.0",
        None,
        "2026-03-30",
        Some("https://github.com/Row0902/cutver".into()),
        &commits,
        vec![],
        true,
        "Maintenance and updates.",
    );

    let tpl = "Changes:\n{{ features }}\nCompare: <{{ repository }}>";
    let res = render_template(tpl, &ctx).unwrap();
    // Crucial invariant: characters must not be HTML escaped (< > &)
    assert!(res.contains("<script>"));
    assert!(res.contains('&'));
    assert!(res.contains("<https://github.com/Row0902/cutver>"));
}

#[test]
fn test_render_body_template_mode() {
    let config = Changelog {
        mode: "template".into(),
        entry_template: "Static release notes template.\n".into(),
        ..Default::default()
    };
    let commits = vec![ConventionalCommit::parse("feat: something").unwrap()];
    let body = render_body(&config, &commits, None).unwrap();
    assert_eq!(body, "Static release notes template.");
}

#[test]
fn test_render_body_inline_template() {
    let config = Changelog {
        template: Some("Version {{ version }}:\n{{ features }}".into()),
        ..Default::default()
    };
    let commits = vec![ConventionalCommit::parse("feat: new cool thing").unwrap()];
    let ctx = build_context(
        "1.0.0",
        None,
        "v1.0.0",
        None,
        "2026-03-30",
        None,
        &commits,
        vec![],
        true,
        "Maintenance and updates.",
    );
    let body = render_body(&config, &commits, Some(&ctx)).unwrap();
    assert!(body.starts_with("Version 1.0.0"));
    assert!(body.contains("- new cool thing"));
}

#[test]
fn test_render_body_with_context_helper() {
    let config = Changelog {
        template: Some("Version {{ version }}:\n{{ features }}".into()),
        ..Default::default()
    };
    let commits = vec![ConventionalCommit::parse("feat: helper feature").unwrap()];
    let ctx = build_context(
        "2.5.0",
        None,
        "v2.5.0",
        None,
        "2026-03-30",
        None,
        &commits,
        vec![],
        true,
        "Maintenance and updates.",
    );
    let body = render_body_with_context(&config, &commits, &ctx).unwrap();
    assert!(body.starts_with("Version 2.5.0"));
    assert!(body.contains("- helper feature"));
}

#[test]
fn test_render_body_conventional_groups() {
    let config = Changelog::default();
    let commits = vec![
        ConventionalCommit::parse("feat: new feature").unwrap(),
        ConventionalCommit::parse("fix: bug fix").unwrap(),
        ConventionalCommit::parse("perf: speedup").unwrap(),
        ConventionalCommit::parse("refactor: cleanup").unwrap(),
        ConventionalCommit::parse("docs: update guide").unwrap(),
        ConventionalCommit::parse("chore: bump deps").unwrap(),
        ConventionalCommit::parse("custom: something else").unwrap(),
        ConventionalCommit::parse("feat!: breaking change").unwrap(),
    ];
    let body = render_body(&config, &commits, None).unwrap();
    let expected = "\
### ⚠️ Breaking Changes
- breaking change

### Features
- new feature

### Bug Fixes
- bug fix

### Performance Improvements
- speedup

### Refactoring
- cleanup

### Documentation
- update guide

### Maintenance
- bump deps

### Other Changes
- something else";
    assert_eq!(body, expected);
}

#[test]
fn test_render_body_scopes() {
    let commits = vec![
        ConventionalCommit::parse("feat(core): parser rewrite").unwrap(),
        ConventionalCommit::parse("fix: general fix").unwrap(),
    ];

    let config_with_scopes = Changelog {
        include_scopes: true,
        ..Default::default()
    };
    let body_with_scopes = render_body(&config_with_scopes, &commits, None).unwrap();
    assert!(body_with_scopes.contains("- **core**: parser rewrite"));
    assert!(body_with_scopes.contains("- general fix"));

    let config_without_scopes = Changelog {
        include_scopes: false,
        ..Default::default()
    };
    let body_without_scopes = render_body(&config_without_scopes, &commits, None).unwrap();
    assert!(body_without_scopes.contains("- parser rewrite"));
    assert!(!body_without_scopes.contains("**core**"));
}

#[test]
fn test_render_body_fallback_when_empty() {
    let config = Changelog {
        fallback_entry: "Custom fallback notes.".into(),
        ..Default::default()
    };
    let body = render_body(&config, &[], None).unwrap();
    assert_eq!(body, "- Custom fallback notes.");
}

#[test]
fn test_render_template_with_semver_and_forge() {
    let ctx = build_context(
        "3.14.15-rc.1+exp.sha.5114f85",
        None,
        "v3.14.15-rc.1+exp.sha.5114f85",
        None,
        "2026-03-30",
        Some("https://gitlab.com/awesome-org/subgroup/super-tool".to_string()),
        &[],
        vec![],
        true,
        "None",
    );

    // Test semver components, aliases owner/repo and repo_owner/repo_name, forge
    let tpl = "Release: {{ major }}.{{ minor }}.{{ patch }} (pre: {{ prerelease }}, build: {{ build }}, is_pre: {{ is_prerelease }})\n\
               Forge: {{ forge }}, Owner: {{ owner }} ({{ repo_owner }}), Repo: {{ repo }} ({{ repo_name }})";

    let rendered = render_template(tpl, &ctx).unwrap();
    let expected = "Release: 3.14.15 (pre: rc.1, build: exp.sha.5114f85, is_pre: True)\n\
                    Forge: gitlab, Owner: awesome-org/subgroup (awesome-org/subgroup), Repo: super-tool (super-tool)";
    assert_eq!(rendered, expected);
}

#[test]
fn test_normalize_legacy_tokens() {
    assert_eq!(
        normalize_legacy_tokens("chore(release): v{version}"),
        "chore(release): v{{ version }}"
    );
    assert_eq!(
        normalize_legacy_tokens("release {tag} ({version})"),
        "release {{ tag }} ({{ version }})"
    );
    assert_eq!(
        normalize_legacy_tokens("chore(release): v{{ version }}"),
        "chore(release): v{{ version }}"
    );
    assert_eq!(
        normalize_legacy_tokens("{other} stay intact: {version}"),
        "{other} stay intact: {{ version }}"
    );
}

#[test]
fn test_interpolate_string_with_legacy_and_minijinja() {
    let ctx = InterpolationContext::build(
        "1.2.3-rc.1",
        Some("1.2.2"),
        "v1.2.3-rc.1",
        Some("v1.2.2"),
        "minor",
        "2026-03-30",
        Some("main"),
        Some("https://github.com/my-org/my-repo"),
    );

    // Legacy single brace
    let legacy = "chore: v{version} tag {tag}";
    assert_eq!(
        interpolate_string(legacy, &ctx).unwrap(),
        "chore: v1.2.3-rc.1 tag v1.2.3-rc.1"
    );

    // Modern MiniJinja variables, forge, semver parts
    let modern = "release: {{ tag }} (prev: {{ previous_tag }}) [{{ repo }} by {{ owner }}] on {{ branch }} - bump: {{ bump_level }} - major: {{ major }}, minor: {{ minor }}, patch: {{ patch }}{% if is_prerelease %} (pre: {{ prerelease }}){% endif %}";
    assert_eq!(
        interpolate_string(modern, &ctx).unwrap(),
        "release: v1.2.3-rc.1 (prev: v1.2.2) [my-repo by my-org] on main - bump: minor - major: 1, minor: 2, patch: 3 (pre: rc.1)"
    );

    // Fails fast on malformed template syntax without swallowing error
    let malformed = "release: {{ tag [unclosed";
    assert!(interpolate_string(malformed, &ctx).is_err());
}

#[test]
fn test_minijinja_filters() {
    let commits = vec![
        ConventionalCommit::parse("feat(api): add endpoint\n\nBody details.").unwrap(),
        ConventionalCommit::parse("fix: patch bug").unwrap(),
        ConventionalCommit::parse("feat(core): core engine\n\nBREAKING CHANGE: broke api").unwrap(),
        ConventionalCommit::parse("fix(api): fix endpoint typo").unwrap(),
    ];

    let ctx = build_context(
        "2.0.0",
        None,
        "v2.0.0",
        None,
        "2026-04-01",
        None,
        &commits,
        vec![],
        true,
        "fallback",
    );

    let tpl = r#"
Date: {{ year }}-{{ month }}-{{ day }}
{% for scope, scoped_commits in commits | group_by_scope %}
Scope: [{{ scope }}]
{% for c in scoped_commits %}
  - {{ c.type }}: {{ c.description }} | body: {{ c.body }} | breaking: {{ c.breaking_description }}
{% endfor %}
{% endfor %}
{% for type, typed_commits in commits | group_by_type %}
Type: [{{ type }}]
{% for c in typed_commits %}
  - {{ c.description }}
{% endfor %}
{% endfor %}
"#;

    let res = render_template(tpl, &ctx).unwrap();
    assert!(res.contains("Date: 2026-4-1"));

    // Scopes should be ordered: "api", "core", then "" (other)
    let pos_api = res.find("Scope: [api]").unwrap();
    let pos_core = res.find("Scope: [core]").unwrap();
    let pos_empty = res.find("Scope: []").unwrap();
    assert!(pos_api < pos_core);
    assert!(pos_core < pos_empty);

    // Check body and breaking_description in rendered output
    assert!(res.contains("body: Body details."));
    assert!(res.contains("breaking: broke api"));

    // Types follow the canonical section order, not the order they appear in
    let pos_feat = res.find("Type: [feat]").unwrap();
    let pos_fix = res.find("Type: [fix]").unwrap();
    assert!(pos_feat < pos_fix);
}

#[derive(Debug)]
struct MockChangelogDriver {
    name: crate::plugin::types::PluginName,
    output_body: String,
    /// The `root_dir` of the last request, so a test can hold the advertised workspace root.
    advertised_root: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl crate::plugin::driver::PluginDriver for MockChangelogDriver {
    fn name(&self) -> &crate::plugin::types::PluginName {
        &self.name
    }

    fn invoke(&self, invocation: &crate::plugin::dto::PluginInvocation) -> Result<Vec<u8>, crate::plugin::PluginError> {
        assert_eq!(invocation.capability, crate::plugin::types::Capability::ChangelogV1);
        assert_eq!(invocation.operation, crate::plugin::types::PluginOperation::Render);
        let req: crate::plugin::dto::ChangelogRenderRequest =
            serde_json::from_value(invocation.payload.clone()).expect("valid changelog request payload");
        assert_eq!(req.version, "1.0.0");
        *self.advertised_root.lock().expect("the observed root lock poisoned") = Some(req.root_dir.clone());
        let res = crate::plugin::dto::ChangelogRenderResponse {
            body: self.output_body.clone(),
        };
        Ok(serde_json::to_vec(&res).unwrap())
    }
}

#[test]
fn test_render_body_with_plugin_mock() {
    use crate::changelog::render::body::render_body_with_plugin;
    use crate::plugin::PluginManager;
    use crate::plugin::types::{Capability, PluginConfig, PluginName, RuntimeKind};
    use std::collections::HashMap;

    let p_name = PluginName::new("mock-formatter").unwrap();
    let driver = Box::new(MockChangelogDriver {
        name: p_name.clone(),
        output_body: "### Custom Notes\n* Handled by mock plugin".into(),
        advertised_root: std::sync::Arc::new(std::sync::Mutex::new(None)),
    });

    let config_plugin = PluginConfig {
        runtime: RuntimeKind::Process,
        source: None,
        hash: None,
        command: Some("mock".into()),
        capabilities: vec![Capability::ChangelogV1],
        events: vec![],
        manifest_match: vec![],
        permissions: Default::default(),
        timeout_seconds: None,
        config: None,
    };

    let mut drivers = HashMap::new();
    drivers.insert(p_name.clone(), driver as Box<dyn crate::plugin::driver::PluginDriver>);
    let mut configs = HashMap::new();
    configs.insert(p_name.clone(), config_plugin);

    let manager = PluginManager::new(drivers, configs);

    let changelog_cfg = Changelog {
        format: "plugin".into(),
        plugin: Some("mock-formatter".into()),
        ..Default::default()
    };

    let commits = vec![ConventionalCommit::parse("feat: add mock feature").unwrap()];
    let ctx = build_context(
        "1.0.0",
        None,
        "v1.0.0",
        None,
        "2026-04-10",
        None,
        &commits,
        vec![],
        true,
        "fallback",
    );

    // 1. Explicit plugin name
    let body = render_body_with_plugin(&changelog_cfg, &commits, Some(&ctx), Some(&manager)).unwrap();
    assert_eq!(body, "### Custom Notes\n* Handled by mock plugin");

    // 2. Automatic plugin resolution
    let changelog_auto_cfg = Changelog {
        format: "plugin".into(),
        plugin: None,
        ..Default::default()
    };
    let body_auto = render_body_with_plugin(&changelog_auto_cfg, &commits, Some(&ctx), Some(&manager)).unwrap();
    assert_eq!(body_auto, "### Custom Notes\n* Handled by mock plugin");

    // 3. Missing plugin manager returns Error::PluginManagerRequired
    let err = render_body_with_plugin(&changelog_cfg, &commits, Some(&ctx), None).unwrap_err();
    assert!(matches!(err, crate::changelog::Error::PluginManagerRequired));
}

#[test]
fn a_plugin_render_advertises_the_root_it_was_given_instead_of_the_process_directory() {
    use crate::changelog::render::body::{render_body_with_plugin, render_body_with_plugin_at};
    use crate::plugin::PluginManager;
    use crate::plugin::types::{Capability, PluginConfig, PluginName, RuntimeKind};
    use std::collections::HashMap;
    use std::path::PathBuf;

    // `--root <PATH>` (#346 block 3) names the repository the invocation answers about. The plugin
    // request advertises that root, and the sandbox mounts come from the same `Config::root_dir`, so
    // a render from elsewhere must not describe a workspace the plugin cannot see.
    let named_root = if cfg!(windows) {
        PathBuf::from(r"C:\work\repo")
    } else {
        PathBuf::from("/work/repo")
    };
    let process_dir = std::env::current_dir().expect("this test needs a working directory");
    assert_ne!(
        named_root, process_dir,
        "the fixture root must differ from the process directory, or this test proves nothing"
    );

    let p_name = PluginName::new("mock-formatter").unwrap();
    let advertised = std::sync::Arc::new(std::sync::Mutex::new(None));
    let driver = Box::new(MockChangelogDriver {
        name: p_name.clone(),
        output_body: "### Custom Notes\n* Handled by mock plugin".into(),
        advertised_root: advertised.clone(),
    });
    let mut drivers = HashMap::new();
    drivers.insert(p_name.clone(), driver as Box<dyn crate::plugin::driver::PluginDriver>);
    let mut configs = HashMap::new();
    configs.insert(
        p_name.clone(),
        PluginConfig {
            runtime: RuntimeKind::Process,
            source: None,
            hash: None,
            command: Some("mock".into()),
            capabilities: vec![Capability::ChangelogV1],
            events: vec![],
            manifest_match: vec![],
            permissions: Default::default(),
            timeout_seconds: None,
            config: None,
        },
    );
    let manager = PluginManager::new(drivers, configs);

    let changelog_cfg = Changelog {
        format: "plugin".into(),
        plugin: Some("mock-formatter".into()),
        ..Default::default()
    };
    let commits = vec![ConventionalCommit::parse("feat: add mock feature").unwrap()];
    let ctx = build_context(
        "1.0.0",
        None,
        "v1.0.0",
        None,
        "2026-04-10",
        None,
        &commits,
        vec![],
        true,
        "fallback",
    );

    let body = render_body_with_plugin_at(&changelog_cfg, &commits, Some(&ctx), Some(&manager), &named_root)
        .expect("the mock plugin renders");
    assert_eq!(body, "### Custom Notes\n* Handled by mock plugin");
    assert_eq!(
        advertised.lock().unwrap().clone(),
        Some(named_root.to_string_lossy().to_string()),
        "the request must advertise the root the caller named"
    );

    // The entry point that names no root keeps the behaviour it always had: the process directory.
    render_body_with_plugin(&changelog_cfg, &commits, Some(&ctx), Some(&manager)).expect("the mock plugin renders");
    assert_eq!(
        advertised.lock().unwrap().clone(),
        Some(process_dir.to_string_lossy().to_string()),
        "without a named root, the advertised root stays the process directory"
    );
}

#[test]
fn test_render_new_contributors_disabled_by_default() {
    let config = Changelog::default(); // new_contributors = false
    let commits = vec![ConventionalCommit::parse("feat: shiny feature").unwrap()];
    let ctx = crate::changelog::assemble_release_context(crate::changelog::AssembleContextParams {
        version: "1.0.0",
        prev_version: None,
        tag: "v1.0.0",
        prev_tag: None,
        date: "2026-11-12",
        repository: None,
        parsed_commits: &commits,
        raw_commits: None,
        contributors: vec!["Alice".into(), "Bob".into()],
        first_time_contributors: vec!["Bob".into()],
        changelog_config: &config,
    });

    let body = render_body(&config, &commits, Some(&ctx)).unwrap();
    assert_eq!(body, "### Features\n- shiny feature");
    assert!(!body.contains("New Contributors"));
}

#[test]
fn test_render_new_contributors_enabled() {
    let config = Changelog {
        new_contributors: true,
        ..Default::default()
    };
    let commits = vec![ConventionalCommit::parse("feat: shiny feature").unwrap()];
    let ctx = crate::changelog::assemble_release_context(crate::changelog::AssembleContextParams {
        version: "1.0.0",
        prev_version: None,
        tag: "v1.0.0",
        prev_tag: None,
        date: "2026-11-12",
        repository: None,
        parsed_commits: &commits,
        raw_commits: None,
        contributors: vec!["Alice".into(), "octocat".into(), "Jane Doe".into()],
        first_time_contributors: vec!["octocat".into(), "Jane Doe".into()],
        changelog_config: &config,
    });

    let body = render_body(&config, &commits, Some(&ctx)).unwrap();
    assert!(body.starts_with("### Features\n- shiny feature\n\n### New Contributors\n"));
    assert!(body.contains("- @octocat"));
    assert!(body.contains("- Jane Doe"));
}

#[test]
fn test_render_new_contributors_empty_list_omitted() {
    let config = Changelog {
        new_contributors: true,
        ..Default::default()
    };
    let commits = vec![ConventionalCommit::parse("fix: small fix").unwrap()];
    let ctx = crate::changelog::assemble_release_context(crate::changelog::AssembleContextParams {
        version: "1.0.0",
        prev_version: None,
        tag: "v1.0.0",
        prev_tag: None,
        date: "2026-11-12",
        repository: None,
        parsed_commits: &commits,
        raw_commits: None,
        contributors: vec!["Alice".into()],
        first_time_contributors: vec![],
        changelog_config: &config,
    });

    let body = render_body(&config, &commits, Some(&ctx)).unwrap();
    assert_eq!(body, "### Bug Fixes\n- small fix");
    assert!(!body.contains("New Contributors"));
}

#[test]
fn test_format_contributor_bullet() {
    use crate::changelog::render::body::format_contributor_bullet;
    assert_eq!(format_contributor_bullet("octocat"), "- @octocat");
    assert_eq!(format_contributor_bullet("@octocat"), "- @octocat");
    assert_eq!(format_contributor_bullet("Jane Doe"), "- Jane Doe");
    assert_eq!(format_contributor_bullet("  Alice  "), "- @Alice");
}

#[test]
fn default_release_template_renders_markdown_only() {
    use crate::init::scaffold::templates::DEFAULT_RELEASE_TEMPLATE;

    let commits = vec![
        ConventionalCommit::parse("feat(plugin): hand the entry to plugins").unwrap(),
        ConventionalCommit::parse("fix(api): stop dropping scoped commits").unwrap(),
        ConventionalCommit::parse("chore(deps): bump serde").unwrap(),
        ConventionalCommit::parse("refactor(core): split the filter\n\nBREAKING CHANGE: shape changed").unwrap(),
    ];
    let ctx = build_context(
        "0.17.0",
        Some("0.16.0"),
        "v0.17.0",
        Some("v0.16.0"),
        "2026-11-12",
        Some("https://example.test".to_string()),
        &commits,
        vec!["ana".to_string()],
        false,
        "1.99",
    );

    let out = render_template(DEFAULT_RELEASE_TEMPLATE, &ctx).expect("the default template must render");
    println!("---RENDER---\n{out}\n---END---");

    assert!(out.contains("## v0.17.0 — 2026-11-12"));
    assert!(out.contains("### ✨ Features"));
    assert!(out.contains("### 🐛 Fixes"));
    assert!(out.contains("### 🛠️ Maintenance"));
    assert!(out.contains("> [!WARNING]"));
    assert!(
        out.contains("[Compare v0.16.0...v0.17.0](https://example.test/compare/v0.16.0...v0.17.0)"),
        "the compare link must carry anchor text: {out}"
    );
    assert!(
        !out.contains('<'),
        "the default template must stay markdown-only: {out}"
    );
    assert!(
        !out.to_lowercase().contains("cutver"),
        "the default template must not brand the tool: {out}"
    );
}

#[test]
fn group_by_type_orders_sections_canonically() {
    // Deliberately scrambled: the rendered order must not depend on it.
    let commits = vec![
        ConventionalCommit::parse("chore(deps): bump serde").unwrap(),
        ConventionalCommit::parse("docs(readme): explain the flag").unwrap(),
        ConventionalCommit::parse("fix(api): stop dropping commits").unwrap(),
        ConventionalCommit::parse("build(cargo): bump the toolchain").unwrap(),
        ConventionalCommit::parse("feat(cli): add the flag").unwrap(),
    ];
    let ctx = build_context(
        "0.1.0",
        None,
        "v0.1.0",
        None,
        "2026-11-12",
        None,
        &commits,
        vec![],
        false,
        "1.99",
    );

    let out = render_template(
        "{% for type, cs in commits | group_by_type %}{{ type }},{% endfor %}",
        &ctx,
    )
    .unwrap();

    assert_eq!(out.trim(), "feat,fix,docs,chore,build,");
}

#[test]
fn group_by_section_merges_every_maintenance_type_into_one_heading() {
    let commits = vec![
        ConventionalCommit::parse("revert(cli): undo the rename").unwrap(),
        ConventionalCommit::parse("test(parser): cover the empty entry").unwrap(),
        ConventionalCommit::parse("build(cargo): pin the toolchain").unwrap(),
        ConventionalCommit::parse("chore(deps): bump serde").unwrap(),
        ConventionalCommit::parse("style(fmt): normalise imports").unwrap(),
        ConventionalCommit::parse("ci(release): rehearse the canary").unwrap(),
        ConventionalCommit::parse("feat(api): add the widget endpoint").unwrap(),
        ConventionalCommit::parse("fix(cli): stop dropping scoped commits").unwrap(),
    ];
    let ctx = build_context(
        "0.3.0",
        None,
        "v0.3.0",
        None,
        "2026-11-12",
        None,
        &commits,
        vec![],
        false,
        "1.99",
    );

    let out = render_template(
        "{% for section, cs in commits | group_by_section %}{{ section }}({{ cs | length }});{% endfor %}",
        &ctx,
    )
    .unwrap();

    assert_eq!(
        out.matches("Maintenance(").count(),
        1,
        "six maintenance types must produce one heading: {out}"
    );
    assert!(out.contains("Maintenance(6)"), "{out}");
    assert!(
        out.starts_with("✨ Features(1)"),
        "canonical order starts with features: {out}"
    );
    assert!(
        out.find("Features").unwrap() < out.find("Fixes").unwrap(),
        "features precede fixes: {out}"
    );
}

fn flagship_context() -> crate::changelog::ReleaseContext {
    use crate::changelog::context::build_context_with_raw_and_filter;

    let commits = vec![
        ConventionalCommit::parse("feat(api)!: rewrite the parser\n\nBREAKING CHANGE: the AST shape changed").unwrap(),
        ConventionalCommit::parse("feat(cli): add the sections flag").unwrap(),
        ConventionalCommit::parse("fix(api)!: rename the flag").unwrap(),
        ConventionalCommit::parse("fix(api): stop dropping scoped commits").unwrap(),
        ConventionalCommit::parse("perf(core): drop an allocation").unwrap(),
        ConventionalCommit::parse("refactor(core): split the filter\n\nBREAKING CHANGE: it takes a slice now").unwrap(),
        ConventionalCommit::parse("docs: explain sections").unwrap(),
        ConventionalCommit::parse("chore(deps): bump serde").unwrap(),
        ConventionalCommit::parse("build(cargo): pin the toolchain").unwrap(),
        ConventionalCommit::parse("style(fmt): normalise imports").unwrap(),
        ConventionalCommit::parse("wip(api): experiment").unwrap(),
    ];

    build_context_with_raw_and_filter(
        "0.19.0",
        Some("0.18.0"),
        "v0.19.0",
        Some("v0.18.0"),
        "2026-11-12",
        Some("https://example.test/acme/demo".to_string()),
        &commits,
        None,
        vec!["ana".to_string(), "bo".to_string()],
        vec!["bo".to_string()],
        true,
        "1.99",
        true,
        &[],
    )
}
#[test]
fn flagship_template_renders_the_same_body_it_always_rendered() {
    use crate::init::scaffold::templates::DEFAULT_RELEASE_TEMPLATE;

    let ctx = flagship_context();
    // `include_str!` bakes the checkout's line endings into the template, so a Windows checkout with
    // `autocrlf` hands over CRLF and the body would differ only in newline spelling. What this test
    // pins is the body, not the newline convention of whoever checked the file out.
    let out = render_template(DEFAULT_RELEASE_TEMPLATE, &ctx)
        .expect("the default template must render")
        .replace("\r\n", "\n");

    // Captured from the pre-`sections` template over this exact context: replacing the hand-rolled
    // `group_by_section` + `rejectattr("is_breaking")` loop must not move a single byte.
    let expected = [
        "## v0.19.0 — 2026-11-12",
        "",
        "> [!WARNING]",
        "> **Breaking changes**",
        "",
        "> - **api**: rewrite the parser",
        ">   > **Migration**: the AST shape changed",
        "",
        "> - **api**: rename the flag",
        ">   > **Migration**: rename the flag",
        "",
        "> - **core**: split the filter",
        ">   > **Migration**: it takes a slice now",
        "",
        "### ✨ Features",
        "- **cli**: add the sections flag",
        "",
        "### 🐛 Fixes",
        "- **api**: stop dropping scoped commits",
        "",
        "### ⚡ Performance",
        "- **core**: drop an allocation",
        "",
        "### 📚 Documentation",
        "- explain sections",
        "",
        "### 🛠️ Maintenance",
        "- **deps**: bump serde",
        "- **cargo**: pin the toolchain",
        "- **fmt**: normalise imports",
        "",
        "### Wip",
        "- **api**: experiment",
        "",
        "### 🌱 First-time contributors",
        "@bo",
        "",
        "### 👥 Contributors",
        "@ana \u{00b7} ",
        "@bo",
        "",
        "[Compare v0.18.0...v0.19.0](https://example.test/acme/demo/compare/v0.18.0...v0.19.0)",
    ]
    .join("\n");

    assert_eq!(out, expected);
}

#[test]
fn sections_reproduce_the_hand_rolled_breaking_exclusion() {
    let ctx = flagship_context();

    let via_sections = render_template(
        "{% for section in sections if not section.is_breaking %}{{ section.heading }};{% endfor %}",
        &ctx,
    )
    .unwrap();
    let via_filter = render_template(
        "{% for section, cs in commits | group_by_section if cs | rejectattr('is_breaking') | length %}{{ section }};{% endfor %}",
        &ctx,
    )
    .unwrap();

    assert_eq!(
        via_sections, via_filter,
        "sections must carry the same headings, in the same order, as the hand-rolled grouping"
    );
}
