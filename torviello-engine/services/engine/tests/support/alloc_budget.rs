// Copyright (c) 2026 Torviello.
//! Frozen H5 allocation numbers (ticket 0060). Never edit these values.
#![allow(dead_code)]

/// Frozen from the first run on the original code (ticket 0060, 2026-11-24):
/// `(channels, allocations, bytes)` summed over the five fixture images.
pub const BASELINE: [(u32, u64, u64); 3] = [(1, 44, 186_413), (3, 74, 402_183), (4, 84, 448_628)];

/// `T_ALLOC`: after the change the allocation count must be at most 40% of the
/// baseline (a 60% drop, FR5). Frozen 2026-11-24, never edited afterwards.
pub const T_ALLOC_PERCENT: u64 = 40;

/// The allocation budget for `channels`: 40% of its baseline count, rounded down.
#[must_use]
pub fn budget(channels: u32) -> u64 {
    BASELINE
        .iter()
        .find(|(c, _, _)| *c == channels)
        .map(|(_, count, _)| count * T_ALLOC_PERCENT / 100)
        .expect("a frozen baseline for these channels")
}
