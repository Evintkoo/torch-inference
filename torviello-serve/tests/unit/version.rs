// Copyright (c) 2026 Torviello.
//! Which engine is older than the one Serve needs.

use torviello_serve::domain::version::older;

#[test]
fn numbers_are_compared_as_numbers() {
    assert!(older("1.3.0", "1.4.0"));
    assert!(older("1.9.0", "1.10.0"));
    assert!(older("0.9.9", "1.0.0"));
    assert!(!older("1.4.0", "1.4.0"));
    assert!(!older("1.4.1", "1.4.0"));
    assert!(!older("2.0.0", "1.4.0"));
}

/// A word that is no version does not pass as new enough.
#[test]
fn what_cannot_be_read_counts_as_older() {
    assert!(older("", "1.4.0"));
    assert!(older("dev", "1.4.0"));
    assert!(older("1.4", "1.4.0"));
}
