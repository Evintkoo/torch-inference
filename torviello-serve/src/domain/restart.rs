// Copyright (c) 2026 Torviello.
//! FR-5: a crashed engine is started again at most once a minute, and a start
//! that never got it ready is tried only once more.

use std::time::{Duration, Instant};

const APART: Duration = Duration::from_mins(1);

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
