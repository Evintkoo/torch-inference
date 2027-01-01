// Copyright (c) 2026 Torviello.
//! Whether an engine is older than the one Serve was built with. An older one
//! ignores settings it does not know, and would answer otherwise without
//! saying so.

/// What a version is ordered by: `major.minor.patch`, whether it is the release
/// itself, and the parts of a pre-release (numbers before words, as `SemVer` has
/// it).
type Order<'a> = ([u64; 3], bool, Vec<Result<u64, &'a str>>);

fn order(version: &str) -> Option<Order<'_>> {
    let version = version
        .split_once('+')
        .map_or(version, |(version, _)| version);
    let (core, pre) = match version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (version, None),
    };
    let mut parts = core.split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    let pre_parts = pre.iter().flat_map(|pre| pre.split('.'));
    let pre_parts = pre_parts.map(|part| part.parse().map_err(|_| part));
    parts
        .next()
        .is_none()
        .then(|| (numbers, pre.is_none(), pre_parts.collect()))
}

/// A version that cannot be read, on either side, counts as older: nothing is
/// run that cannot be compared.
#[must_use]
pub fn older(found: &str, needed: &str) -> bool {
    match (order(found), order(needed)) {
        (Some(found), Some(needed)) => found < needed,
        _ => true,
    }
}
