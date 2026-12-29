use semver::Version;

use super::req::{compute_next_requirement, normalize_pkg_alias, requirement_matches};

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

#[test]
fn normalizes_pep503_aliases() {
    assert_eq!(normalize_pkg_alias("My_Core.Pkg"), "my-core-pkg");
    assert_eq!(normalize_pkg_alias("my---core__pkg"), "my-core-pkg");
    assert_eq!(normalize_pkg_alias("@acme/core"), "@acme/core");
}

#[test]
fn workspace_protocol_matches_and_preserves_symbolic_specs() {
    assert_eq!(requirement_matches("workspace:*", &v("2.0.0")), Ok(true));
    assert_eq!(requirement_matches("workspace:^", &v("2.0.0")), Ok(true));
    assert_eq!(requirement_matches("workspace:~", &v("2.0.0")), Ok(true));
    assert_eq!(requirement_matches("workspace:^1.0.0", &v("1.5.0")), Ok(true));
    assert_eq!(requirement_matches("workspace:^1.0.0", &v("2.0.0")), Ok(false));

    assert_eq!(compute_next_requirement("workspace:*", &v("2.0.0")), Ok(None));
    assert_eq!(compute_next_requirement("workspace:^", &v("2.0.0")), Ok(None));
    assert_eq!(compute_next_requirement("workspace:~", &v("2.0.0")), Ok(None));
    assert_eq!(
        compute_next_requirement("workspace:^1.0.0", &v("1.2.0")),
        Ok(Some("workspace:^1.2.0".to_string()))
    );
}

#[test]
fn pep440_matching_and_cascade() {
    assert_eq!(requirement_matches("==1.2.0", &v("1.2.0")), Ok(true));
    assert_eq!(requirement_matches("==1.2.0", &v("1.3.0")), Ok(false));
    assert_eq!(requirement_matches("~=1.2.0", &v("1.2.5")), Ok(true));
    assert_eq!(requirement_matches("~=1.2.0", &v("1.3.0")), Ok(false));
    assert_eq!(requirement_matches("~=1.2", &v("1.9.0")), Ok(true));
    assert_eq!(requirement_matches("~=1.2", &v("2.0.0")), Ok(false));
    assert_eq!(requirement_matches(">=1.0.0,<2.0.0,!=1.5.0", &v("1.4.0")), Ok(true));
    assert_eq!(requirement_matches(">=1.0.0,<2.0.0,!=1.5.0", &v("1.5.0")), Ok(false));

    assert_eq!(
        compute_next_requirement("==1.2.0", &v("1.3.0")),
        Ok(Some("==1.3.0".to_string()))
    );
    assert_eq!(
        compute_next_requirement("~=1.2.0", &v("1.3.0")),
        Ok(Some("~=1.3.0".to_string()))
    );
    assert_eq!(
        compute_next_requirement("~=1.2", &v("2.0.0")),
        Ok(Some("~=2.0".to_string()))
    );
    assert_eq!(compute_next_requirement(">=1.0.0,<2.0.0", &v("1.5.0")), Ok(None));
    assert_eq!(compute_next_requirement(">=1.0.0,<2.0.0", &v("2.0.0")), Err(()));
}

#[test]
fn go_v_prefixed_semver_matches_and_cascades() {
    assert_eq!(requirement_matches("v0.1.0", &v("0.1.0")), Ok(true));
    assert_eq!(requirement_matches("v0.1.0", &v("0.2.0")), Ok(false));
    assert_eq!(
        compute_next_requirement("v0.1.0", &v("0.2.0")),
        Ok(Some("v0.2.0".to_string()))
    );
}
