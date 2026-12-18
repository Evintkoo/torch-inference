// Copyright (c) 2026 Torviello.
//! Frozen H5 allocation numbers (ticket 0060). Never edit these values.

/// Frozen from the first run on the original code (ticket 0060, 2026-11-24):
/// `(channels, allocations, bytes)` summed over the five fixture images.
pub const BASELINE: [(u32, u64, u64); 3] = [(1, 44, 186_413), (3, 74, 402_183), (4, 84, 448_628)];
