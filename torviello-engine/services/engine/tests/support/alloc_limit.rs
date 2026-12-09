// Copyright (c) 2026 Torviello.
//! The allocation budget derived from the frozen baseline.

use crate::alloc_budget::BASELINE;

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
