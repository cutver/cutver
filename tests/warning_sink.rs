//! The warning sink: the dedupe a warning needs belongs to the invocation that warns (#438, S7).
//!
//! A `static` set of already-printed sentences is a once-per-process rule wearing a
//! once-per-invocation name. `cutver-mcp` will serve several repositories from one process, and the
//! second repository deserves the warning the first one already got. So the two claims this file
//! holds are the whole point of the sink, and both are observable from outside the crate:
//!
//! - two sinks in one process each report the same deprecation;
//! - one sink reports the same sentence once, however many times it is asked — which is what keeps a
//!   single command that loads its configuration twice warning once.
//!
//! `tests/config_deprecations.rs` owns the rendered channel (the refusal each removed spelling gets,
//! the exit code that does not move); this file owns the rule underneath it.
//!
//! The row is built here rather than read from `DEPRECATIONS`, which 1.0.0 emptied: the rule is about
//! sentences, not about which sentences the table happens to carry, so a literal keeps both tests
//! meaningful while the channel has no row.

use std::cell::RefCell;
use std::rc::Rc;

use cutver::config::{Deprecation, DeprecationKind};
use cutver::warnings::WarningSink;

/// One deprecation the sink can report: the `[version].source` rename, spelled as the table carried it
/// until 1.0.0 — one real sentence, so what is under test is the shipped text and not a placeholder.
fn row() -> &'static Deprecation {
    static ROW: Deprecation = Deprecation {
        surface: "[version]",
        spelling: "source",
        kind: DeprecationKind::Renamed {
            canonical: "current_source",
        },
        removal: "1.0.0",
    };
    &ROW
}

/// One invocation's sink, and the sentences it decided to report.
fn invocation() -> (WarningSink, Rc<RefCell<Vec<String>>>) {
    let reported = Rc::new(RefCell::new(Vec::new()));
    let collected = Rc::clone(&reported);
    let sink = WarningSink::new(move |message: &str| collected.borrow_mut().push(message.to_string()));
    (sink, reported)
}

/// The sentences one sink reported, in the order it reported them.
fn sentences(reported: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
    reported.borrow().clone()
}

#[test]
fn two_sinks_in_one_process_each_report_the_same_deprecation() {
    let (first, first_reported) = invocation();
    let (second, second_reported) = invocation();

    first.deprecations(&[row()]);
    second.deprecations(&[row()]);

    assert_eq!(
        sentences(&first_reported),
        vec![row().message()],
        "the invocation that loaded the document reports the deprecation"
    );
    assert_eq!(
        sentences(&second_reported),
        vec![row().message()],
        "a second invocation in the same process — another repository on the same host — is warned too, \
         because the first one warning does not speak for it"
    );
}

#[test]
fn one_sink_reports_the_same_sentence_once() {
    let (sink, reported) = invocation();

    sink.deprecations(&[row()]);
    sink.deprecations(&[row()]);
    sink.deprecations(&[row(), row()]);

    assert_eq!(
        sentences(&reported),
        vec![row().message()],
        "one invocation warns once, whether the document was loaded twice or the spelling scanned twice"
    );
}

// The binary-driven half of this rule — one command that loads its configuration twice warns once — has
// no row to warn about since 1.0.0 emptied the table: a document with a removed spelling is refused
// before a sink is ever reached. Deduplication stays pinned at sink level, above.
