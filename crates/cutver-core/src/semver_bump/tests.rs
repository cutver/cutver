use super::*;

fn v(s: &str) -> Version {
    s.parse().unwrap()
}

fn ch(s: &str) -> Channel {
    Channel::parse(s).unwrap()
}

#[test]
fn channel_parse_accepts_standard_and_custom_identifiers() {
    for valid in [
        "alpha", "beta", "rc", "stable", "dev", "canary", "preview", "nightly", "next", "pre-1",
    ] {
        let parsed = Channel::parse(valid).unwrap();
        assert_eq!(parsed.as_str(), valid);
        assert_eq!(parsed.to_string(), valid);
    }
    assert!(Channel::parse("stable").unwrap().is_stable());
    assert!(!Channel::parse("canary").unwrap().is_stable());
}

#[test]
fn channel_parse_rejects_invalid_identifiers() {
    assert_eq!(Channel::parse(""), Err(ChannelError::Empty));
    assert_eq!(
        ChannelName::parse("stable"),
        Err(ChannelError::Invalid { value: "stable".into() })
    );
    for invalid in ["RC", "Alpha", "123", "alpha.1", "-dev", "dev-", "dev/1", "foo bar"] {
        assert!(Channel::parse(invalid).is_err(), "expected '{invalid}' to be rejected");
    }
}

#[test]
fn a_channel_starts_its_counter_on_the_version() {
    assert_eq!(apply_channel(&v("1.3.0"), &Channel::alpha()), v("1.3.0-alpha.1"));
    assert_eq!(apply_channel(&v("1.3.0"), &Channel::beta()), v("1.3.0-beta.1"));
    assert_eq!(apply_channel(&v("1.3.0"), &Channel::rc()), v("1.3.0-rc.1"));
    assert_eq!(apply_channel(&v("1.3.0"), &ch("canary")), v("1.3.0-canary.1"));
    assert_eq!(apply_channel(&v("1.3.0"), &ch("dev")), v("1.3.0-dev.1"));
}

#[test]
fn stable_adds_no_prerelease_segment() {
    assert_eq!(apply_channel(&v("1.3.0"), &Channel::stable()), v("1.3.0"));
}

#[test]
fn promote_advances_forward_in_semver_order() {
    assert_eq!(promote(&v("1.2.0-dev.1"), &ch("dev")).unwrap(), v("1.2.0-dev.2"));
    assert_eq!(promote(&v("1.2.0-dev.1"), &Channel::rc()).unwrap(), v("1.2.0-rc.1"));
    assert_eq!(promote(&v("1.2.0-dev.1"), &Channel::stable()).unwrap(), v("1.2.0"));
    assert_eq!(
        promote(&v("1.2.0-alpha.1"), &Channel::beta()).unwrap(),
        v("1.2.0-beta.1")
    );
    assert_eq!(promote(&v("1.2.0-beta.7"), &Channel::rc()).unwrap(), v("1.2.0-rc.1"));
    assert_eq!(promote(&v("1.2.0-rc.1"), &Channel::stable()).unwrap(), v("1.2.0"));
    assert_eq!(promote(&v("1.2.0-canary.1"), &Channel::rc()).unwrap(), v("1.2.0-rc.1"));
    assert_eq!(promote(&v("1.2.0-canary.1"), &Channel::stable()).unwrap(), v("1.2.0"));
}

#[test]
fn promote_rejects_already_stable_versions() {
    assert!(matches!(
        promote(&v("1.2.0"), &Channel::stable()),
        Err(PromotionError::AlreadyStable { .. })
    ));
    assert!(matches!(
        promote(&v("1.2.0"), &Channel::rc()),
        Err(PromotionError::AlreadyStable { .. })
    ));
}

#[test]
fn promote_rejects_semver_downgrades_and_saturated_counters() {
    let cases = [
        ("1.2.0-rc.1", "beta"),
        ("1.2.0-rc.1", "alpha"),
        ("1.2.0-dev.1", "alpha"),
        ("1.2.0-dev.1", "beta"),
        ("1.2.0-canary.1", "beta"),
        ("1.2.0-alpha.18446744073709551615", "alpha"),
    ];
    for (current, target) in cases {
        assert!(
            matches!(promote(&v(current), &ch(target)), Err(PromotionError::Downgrade { .. })),
            "expected {current} -> {target} to fail as a downgrade"
        );
    }
}

#[test]
fn next_on_channel_handles_stable_and_prerelease_bases() {
    assert_eq!(
        next_on_channel(&v("1.2.3"), &v("1.3.0"), &Channel::stable()).unwrap(),
        v("1.3.0")
    );
    assert_eq!(
        next_on_channel(&v("1.2.3"), &v("1.3.0"), &Channel::beta()).unwrap(),
        v("1.3.0-beta.1")
    );
    assert_eq!(
        next_on_channel(&v("1.2.0-alpha.1"), &v("1.2.1"), &Channel::alpha()).unwrap(),
        v("1.2.0-alpha.2")
    );
    assert_eq!(
        next_on_channel(&v("1.2.0-rc.9"), &v("1.2.9"), &Channel::rc()).unwrap(),
        v("1.2.0-rc.10")
    );
    assert_eq!(
        next_on_channel(&v("1.2.0-alpha"), &v("1.2.1"), &Channel::alpha()).unwrap(),
        v("1.2.0-alpha.1")
    );
    assert_eq!(
        next_on_channel(&v("1.2.0-alpha.1+build.7"), &v("1.2.1"), &Channel::alpha()).unwrap(),
        v("1.2.0-alpha.2")
    );
    assert!(matches!(
        next_on_channel(&v("1.2.0-rc.1"), &v("1.2.1"), &Channel::alpha()),
        Err(PromotionError::Downgrade { .. })
    ));
}

#[test]
fn a_version_reads_back_the_channel_it_carries() {
    assert_eq!(channel_of(&v("1.3.0")), "stable");
    assert_eq!(channel_of(&v("1.3.0-alpha.1")), "alpha");
    assert_eq!(channel_of(&v("1.3.0-rc.12")), "rc");
    assert_eq!(channel_of(&v("1.3.0-experimental.1")), "experimental");
}

#[test]
fn patch_minor_major_bumps_work() {
    assert_eq!(bump(&v("1.2.3"), Bump::Patch), v("1.2.4"));
    assert_eq!(bump(&v("1.2.3"), Bump::Minor), v("1.3.0"));
    assert_eq!(bump(&v("1.2.3"), Bump::Major), v("2.0.0"));
    assert_eq!(bump(&v("1.2.3-alpha.1"), Bump::Minor), v("1.3.0"));
    assert_eq!(bump(&v("1.2.3+build.42"), Bump::Patch), v("1.2.4"));
    assert_eq!(bump(&v("1.2.3-rc.1+build.2"), Bump::Major), v("2.0.0"));
    assert_eq!(bump(&v("0.5.1"), Bump::Minor), v("0.6.0"));
    assert_eq!(bump(&v("0.0.7"), Bump::Major), v("1.0.0"));
    assert_eq!(bump(&v("0.0.7"), Bump::Patch), v("0.0.8"));
    assert_eq!(bump(&v("0.0.7"), Bump::Minor), v("0.1.0"));
    let base = v("1.2.3");
    assert_eq!(bump(&bump(&base, Bump::Patch), Bump::Patch), v("1.2.5"));
    assert_eq!(bump(&bump(&base, Bump::Minor), Bump::Minor), v("1.4.0"));
    assert_eq!(bump(&bump(&base, Bump::Major), Bump::Major), v("3.0.0"));
}
