// Copyright (c) 2026 Torviello.

use std::time::{Duration, Instant};

use torviello_serve::domain::restart::Restarts;

#[test]
fn one_restart_a_minute_and_a_reset_allows_the_next() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut restarts = Restarts::default();
    assert!(restarts.allow(start));
    assert!(!restarts.allow(after(1)));
    assert!(!restarts.allow(after(59)));
    assert!(restarts.allow(after(60)));
    assert!(!restarts.allow(after(61)));
    restarts.reset();
    assert!(restarts.allow(after(62)));
}
