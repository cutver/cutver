//! Where a deprecation becomes visible (#272).
//!
//! One sentence, two readers: a `warning: …` line on stderr for whoever reads the log, and the same
//! sentence as a `::warning::` annotation for the runner that reads the command stream. stdout is
//! never the channel, in `--json` and without it, because stdout carries the payload.
//!
//! A deprecation is not a failure. The command keeps working and the exit code does not move; what
//! changes is that a spelling the contract has deprecated stops being silent, which is the whole
//! obligation `CONTRACT.md` Pillar IV.2 and Pillar VII.2 put on a rename.
//!
//! This module produces the sentences and owns the "report each one once" rule. It renders nothing:
//! the two channels are the CLI layer's (`src/cli/style.rs`, `src/cli/ci.rs`) and arrive as the
//! renderer a [`WarningSink`] is built with, so the dependency arrow points CLI → engine and never
//! back (#438, S7).

use std::cell::RefCell;
use std::collections::HashSet;

use crate::config::Deprecation;

/// One invocation's warnings: where they go, and which of them it already reported.
///
/// The set of already-reported sentences belongs to this value rather than to the process. A
/// long-lived host that serves several repositories builds one sink per request, so the second
/// repository still gets warned about the spelling the first one was warned about, while one command
/// that loads its configuration twice still warns once (#438, S7).
pub struct WarningSink {
    render: Box<dyn Fn(&str)>,
    reported: RefCell<HashSet<String>>,
}

impl WarningSink {
    /// A sink that hands each newly reported sentence to `render`.
    pub fn new(render: impl Fn(&str) + 'static) -> Self {
        Self {
            render: Box::new(render),
            reported: RefCell::new(HashSet::new()),
        }
    }

    /// Reports every deprecated spelling this invocation had not reported yet, in table order.
    ///
    /// The scan already answers in table order and without repeats, so what this set adds is the
    /// repeat a second read produces: a document scanned on `init --update` and then loaded, or loaded
    /// twice by one command, is still one warning.
    pub fn deprecations(&self, found: &[&'static Deprecation]) {
        for deprecation in found {
            self.report(&deprecation.message());
        }
    }

    /// Renders one sentence, unless this sink already reported it.
    fn report(&self, message: &str) {
        // The borrow is released before the renderer runs, so a renderer that reached back into this
        // sink meets a free set instead of an active borrow.
        let first_time = self.reported.borrow_mut().insert(message.to_string());
        if first_time {
            (self.render)(message);
        }
    }
}
