// Copyright (c) 2026 Torviello.
//! Classifier output post-processing in place (ticket 0060, PERF-02.05).
//!
//! The same float operations, in the same order, as the original per-row
//! softmax (max, `exp(x - max)`, sum, divide), so every probability is
//! bit-identical; the difference is that no per-row vectors are built and the
//! flattened output is not collected a second time.

/// Softmax `row` in place. A row whose exponentials sum to zero or to a
/// non-finite total becomes all zeros, as before.
pub fn softmax_in_place(row: &mut [f32]) {
    let maximum = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    for value in row.iter_mut() {
        *value = (*value - maximum).exp();
    }
    let total: f32 = row.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        row.fill(0.0);
        return;
    }
    for value in row.iter_mut() {
        *value /= total;
    }
}

/// Softmax every `columns`-wide row of `values` in place (a trailing partial
/// row included). Zero columns leaves no data, as the original did.
pub fn softmax_rows_in_place(values: &mut Vec<f32>, columns: usize) {
    if columns == 0 {
        values.clear();
        return;
    }
    for row in values.chunks_mut(columns) {
        softmax_in_place(row);
    }
}

/// True when every value is finite, the same answer as
/// `!values.iter().any(|v| !v.is_finite())`. The early-exit `any` runs one
/// compare-and-branch per float; this folds fixed blocks without a branch so
/// the compiler vectorizes it, and stops at the first block with a bad value.
#[must_use]
pub fn all_finite(values: &[f32]) -> bool {
    const BLOCK: usize = 256;
    values
        .chunks(BLOCK)
        .all(|block| block.iter().fold(true, |ok, value| ok & value.is_finite()))
}
