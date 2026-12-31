// Copyright (c) 2026 Torviello.
//! FR-5: a crashed engine is started again at most once a minute, and a start
//! that never got it ready is tried only once more.

use std::time::{Duration, Instant};

const APART: Duration = Duration::from_mins(1);

/// The log's word and the person's sentence for an engine that is given up:
/// `hung` says whether Serve ended it for silence, `before_hung` the same of
/// the end before.
#[must_use]
pub fn give_up(before_hung: bool, hung: bool, ready: bool) -> (&'static str, &'static str) {
    match (ready, before_hung, hung) {
        (false, ..) => (
            "not_ready",
            "The engine was started again and did not become ready.",
        ),
        (true, false, false) => ("crashed_twice", "The engine stopped twice within a minute."),
        (true, true, true) => (
            "hung",
            "The engine stopped answering twice within a minute.",
        ),
        (true, false, true) => (
            "crashed_and_hung",
            "The engine failed twice within a minute: it ended by itself, then once stopped answering.",
        ),
        (true, true, false) => (
            "crashed_and_hung",
            "The engine failed twice within a minute: it stopped answering, then once ended by itself.",
        ),
    }
}

#[derive(Default)]
pub struct Restarts {
    last: Option<Instant>,
    /// The engine that runs now was started by [`Restarts::allow`].
    retrying: bool,
}

impl Restarts {
    /// Whether the engine that just ended is started again; `ready` says
    /// whether it had answered.
    pub fn allow(&mut self, now: Instant, ready: bool) -> bool {
        if std::mem::take(&mut self.retrying) && !ready || self.recent(now) {
            return false;
        }
        (self.last, self.retrying) = (Some(now), true);
        true
    }

    /// Whether the engine was started again less than a minute ago.
    #[must_use]
    pub fn recent(&self, now: Instant) -> bool {
        self.last
            .is_some_and(|last| now.duration_since(last) < APART)
    }

    /// The person asked for a start; counting begins anew.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
