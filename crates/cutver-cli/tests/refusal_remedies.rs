//! A refusal's remedy must name a route that clears the condition it reports.
//!
//! When a resume finds the release tag on the remote pointing at another commit, the remedy sent the
//! operator to `git tag -f -a`, which is local: the resume reads the remote tag as well, so following
//! that advice leaves the mismatch exactly where it was and the next resume fails the same way.
//!
//! The gate half of the same rule — a `[gates] require` that survives dropping `--require-gate` — is
//! end to end in `e2e_gates.rs`, where a configured gate refuses with no flag on the command line.

#[test]
fn a_resume_that_found_the_tag_on_the_remote_says_a_local_retag_is_not_enough() {
    let error = cutver::bump::Error::ResumeTagElsewhere {
        tag: "v1.3.0".to_string(),
        found: "on remote 'origin'".to_string(),
        expected: "8f4c1d2".to_string(),
        actual: "1ab9e70".to_string(),
    };

    let message = error.to_string();
    assert!(
        message.contains("on remote 'origin'"),
        "the refusal names where: {message}"
    );
    assert!(
        message.contains("local retag is not enough"),
        "the remedy separates the remote case from the local one: {message}"
    );
    assert!(
        message.contains("`git tag -f -a"),
        "the local route stays named, because a local mismatch is still the common case: {message}"
    );
    assert!(
        message.contains("Nothing was written, pushed or executed"),
        "the refusal still says what did not happen: {message}"
    );
}
