// Copyright (c) 2026 Torviello.

use std::time::{Duration, Instant};

use torviello_serve::domain::restart::Restarts;

#[test]
fn one_restart_a_minute_and_a_reset_allows_the_next() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut restarts = Restarts::default();
    assert!(restarts.allow(start, true));
    assert!(!restarts.allow(after(1), true));
    assert!(!restarts.allow(after(59), true));
    assert!(restarts.allow(after(60), true));
    assert!(!restarts.allow(after(61), true));
    restarts.reset();
    assert!(restarts.allow(after(62), true));
}

/// Also when the minute is long over: a start that hangs takes that long itself.
#[test]
fn a_restarted_engine_that_never_became_ready_is_given_up() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut restarts = Restarts::default();
    assert!(
        restarts.allow(start, false),
        "the first start is tried again"
    );
    assert!(!restarts.allow(after(120), false));
    restarts.reset();
    assert!(
        restarts.allow(after(300), false),
        "a person's restart counts anew"
    );
    assert!(restarts.allow(after(600), true), "it ran, then crashed");
    assert!(!restarts.allow(after(601), true));
}
