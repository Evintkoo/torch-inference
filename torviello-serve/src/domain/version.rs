// Copyright (c) 2026 Torviello.
//! Whether an engine is older than the one Serve was built with. An older one
//! ignores settings it does not know, and would answer otherwise without
//! saying so.

/// The three numbers of `major.minor.patch`.
fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
}

/// What cannot be read as a version counts as older.
#[must_use]
pub fn older(found: &str, needed: &str) -> bool {
    numbers(found) < numbers(needed)
}
