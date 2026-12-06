use super::*;
use std::time::Duration;

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn tmp_file(name: &str) -> std::path::PathBuf {
    let n = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    std::env::temp_dir().join(format!("{}-{}-{}.md", name, std::process::id(), n))
}

/// The date every test in this module supplies (#288 S5): the heading is asserted by equality
/// against this value, never against a second reading of the wall clock.
const SUPPLIED_DATE: &str = "2031-07-04";

fn supplied_context() -> super::super::context::ReleaseContext {
    super::super::context::ReleaseContext {
        date: SUPPLIED_DATE.to_string(),
        ..Default::default()
    }
}

fn update_file(path: &Path, content: &str, version: &str, template: &str) -> String {
    fs::write(path, content).unwrap();
    update(path, version, template, &supplied_context()).unwrap();
    fs::read_to_string(path).unwrap()
}

#[test]
fn update_crlf_changelog_preserves_crlf_endings() {
    let path = tmp_file("cutver-cl-crlf");
    let base = "# Changelog\r\n\r\n## [1.0.0] - 2022-01-01\r\n\r\n- First release\r\n";
    let out = update_file(&path, base, "v1.1.0", "Maintenance and updates.\nSecond line.");

    assert!(out.contains("\r\n"));
    // Every \n must be preceded by \r (no bare \n)
    let bytes = out.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            assert!(i > 0 && bytes[i - 1] == b'\r', "Bare LF found at byte index {}", i);
        }
    }
}

#[test]
fn update_lf_changelog_preserves_lf_endings() {
    let path = tmp_file("cutver-cl-lf");
    let base = "# Changelog\n\n## [1.0.0] - 2022-01-01\n\n- First release\n";
    let out = update_file(&path, base, "v1.1.0", "Maintenance and updates.");

    assert!(!out.contains("\r\n"));
    assert!(out.contains('\n'));
}

#[test]
fn an_empty_release_date_is_refused_instead_of_rendered() {
    let path = tmp_file("cutver-cl-empty-date");
    fs::write(&path, "# Changelog\n").unwrap();
    let context = super::super::context::ReleaseContext::default();

    let error = update(&path, "v1.1.0", "Maintenance and updates.", &context)
        .expect_err("an empty release date must be refused, not rendered as a dangling dash");
    assert!(
        error.to_string().contains("release date"),
        "the refusal must name what is missing: {error}"
    );

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# Changelog\n",
        "a refused update must leave the file untouched"
    );
}

#[test]
fn date_helper_known_values() {
    let epoch = SystemTime::UNIX_EPOCH;
    assert_eq!(format_date(epoch), "1970-01-01");
    assert_eq!(format_date(epoch + Duration::from_secs(86_400)), "1970-01-02");
    assert_eq!(format_date(epoch - Duration::from_secs(1)), "1969-12-31");
    assert_eq!(format_date(epoch + Duration::from_secs(18_993 * 86_400)), "2022-01-01");
}

#[test]
fn insert_into_file_with_existing_entries() {
    let path = tmp_file("cutver-cl-existing");
    let base = "# Changelog\n\n## [1.0.0] - 2022-01-01\n\n- First release\n";
    let out = update_file(&path, base, "v1.1.0", "Maintenance and updates.");

    assert!(out.contains(&format!("## [v1.1.0] - {SUPPLIED_DATE}")));
    let new_pos = out.lines().position(|l| l.starts_with("## [v1.1.0]")).unwrap();
    let old_pos = out.lines().position(|l| l.starts_with("## [1.0.0]")).unwrap();
    assert!(new_pos < old_pos);
}

#[test]
fn insert_into_file_with_only_header() {
    let path = tmp_file("cutver-cl-header");
    let base = "# Changelog\n\nAll notable changes to this project.\n";
    let out = update_file(&path, base, "v1.0.0", "Maintenance and updates.");

    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "# Changelog");
    assert_eq!(lines[1], "");
    assert_eq!(lines[2], format!("## [v1.0.0] - {SUPPLIED_DATE}"));
}

#[test]
fn insert_into_file_with_header_no_blank_line() {
    let path = tmp_file("cutver-cl-no-blank");
    let base = "# Changelog\n";
    let out = update_file(&path, base, "v1.0.0", "Maintenance and updates.");

    assert!(out.starts_with(&format!("# Changelog\n\n## [v1.0.0] - {SUPPLIED_DATE}")));
}

#[test]
fn insert_into_file_with_existing_blank_line_not_doubled() {
    let path = tmp_file("cutver-cl-existing-blank");
    let base = "# Changelog\n\n## [1.0.0] - 2022-01-01\n\n- First release\n";
    let out = update_file(&path, base, "v1.1.0", "Maintenance and updates.");

    assert!(out.starts_with(&format!("# Changelog\n\n## [v1.1.0] - {SUPPLIED_DATE}")));
    assert!(!out.starts_with("# Changelog\n\n\n"));
}

#[test]
fn insert_into_file_with_consecutive_headings_repaired() {
    let path = tmp_file("cutver-cl-consecutive");
    let base = "# Changelog\n## [1.0.0] - 2022-01-01\n\n- First release\n";
    let out = update_file(&path, base, "v1.1.0", "Maintenance and updates.");

    assert!(out.starts_with(&format!("# Changelog\n\n## [v1.1.0] - {SUPPLIED_DATE}")));
    assert!(!out.starts_with("# Changelog\n## [v1.1.0]"));
}

#[test]
fn insert_plugin_full_heading_separated_by_blank_line() {
    let path = tmp_file("cutver-cl-plugin");
    let base = "# Changelog\n";
    let out = update_file(&path, base, "v1.1.0", "## Breaking Changes\n- something");

    assert!(out.starts_with("# Changelog\n\n## Breaking Changes\n"));
}

#[test]
fn insert_into_empty_file() {
    let path = tmp_file("cutver-cl-empty");
    let out = update_file(&path, "", "v0.1.0", "Initial release.");

    assert!(out.starts_with(&format!("## [v0.1.0] - {SUPPLIED_DATE}")));
}

#[test]
fn empty_template_uses_unreleased_bullet() {
    let path = tmp_file("cutver-cl-template-empty");
    let out = update_file(&path, "# Changelog\n", "v1.0.0", "");

    assert!(out.contains("## [v1.0.0]"));
    assert!(out.contains("- Unreleased"));
}

#[test]
fn idempotent_content_of_new_section() {
    let path = tmp_file("cutver-cl-idempotent");
    let base = "# Changelog\n\n## [1.0.0] - 2022-01-01\n\n- First\n";
    update_file(&path, base, "v1.1.0", "Maintenance and updates.");
    let first = fs::read_to_string(&path).unwrap();
    update(&path, "v1.1.0", "Maintenance and updates.", &supplied_context()).unwrap();
    let second = fs::read_to_string(&path).unwrap();
    assert_eq!(first, second);
}

#[test]
fn existing_section_with_older_date_is_unchanged() {
    let path = tmp_file("cutver-cl-older-date");
    let base = "# Changelog\n\n## [v1.3.0] - 2020-01-01\n\n- Older release notes.\n";
    let out = update_file(&path, base, "v1.3.0", "Maintenance and updates.");
    assert_eq!(out, base);
}

#[test]
fn idempotent_across_different_dates() {
    let path = tmp_file("cutver-cl-idempotent-dates");
    let base = "# Changelog\n\n## [v1.0.0] - 2020-01-01\n\n- Initial release\n";
    let out = update_file(&path, base, "v1.1.0", "Release notes.");
    assert!(out.contains(&format!("## [v1.1.0] - {SUPPLIED_DATE}")));

    // Simulate subsequent run on a different date by changing the date in the file
    let simulated_past = out.replace(&format!("## [v1.1.0] - {SUPPLIED_DATE}"), "## [v1.1.0] - 1999-12-31");
    fs::write(&path, &simulated_past).unwrap();

    // Second update for v1.1.0 should recognize the existing release and leave content unaltered
    update(&path, "v1.1.0", "New notes.", &supplied_context()).unwrap();
    let after_update = fs::read_to_string(&path).unwrap();
    assert_eq!(after_update, simulated_past);
}
