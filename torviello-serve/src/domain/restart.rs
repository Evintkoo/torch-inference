// Copyright (c) 2026 Torviello.
//! FR-5: a crashed engine is started again at most once a minute.

use std::time::{Duration, Instant};

const APART: Duration = Duration::from_mins(1);

#[derive(Default)]
pub struct Restarts {
    last: Option<Instant>,
}

impl Restarts {
    /// Whether the engine that just ended is started again.
    pub fn allow(&mut self, now: Instant) -> bool {
        if self
            .last
            .is_some_and(|last| now.duration_since(last) < APART)
        {
            return false;
        }
        self.last = Some(now);
        true
    }

    /// The person asked for a start; counting begins anew.
    pub fn reset(&mut self) {
        self.last = None;
    }
}
