// Copyright (c) 2026 Torviello.
//! The ORIGINAL classify output path, kept verbatim (ticket 0060, Task 5) as
//! the reference for differential and allocation tests. Do not edit it.
#![allow(dead_code)]

pub fn softmax(logits: &[f32]) -> Vec<f32> {
    let maximum = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exponentials: Vec<f32> = logits.iter().map(|value| (value - maximum).exp()).collect();
    let total: f32 = exponentials.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        return vec![0.0; logits.len()];
    }
    exponentials
        .into_iter()
        .map(|value| value / total)
        .collect()
}

pub fn softmax_rows(values: &[f32], columns: usize) -> Vec<f32> {
    if columns == 0 {
        return Vec::new();
    }
    values
        .chunks(columns)
        .flat_map(softmax)
        .collect::<Vec<f32>>()
}

/// `(label, score)` pairs, as the original `top_predictions` built them.
pub fn top_predictions(row: &[f32], labels: &[String], top_k: usize) -> Vec<(String, f32)> {
    let mut scored: Vec<(usize, f32)> = row.iter().copied().enumerate().collect();
    scored.sort_by(|left, right| {
        right
            .1
            .total_cmp(&left.1)
            .then_with(|| left.0.cmp(&right.0))
    });
    scored.truncate(top_k);
    scored
        .into_iter()
        .map(|(index, score)| {
            (
                labels
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("class_{index}")),
                score,
            )
        })
        .collect()
}

/// The original ranking of a `[rows, columns]` output: one list per row.
pub fn rank(
    data: &[f32],
    columns: usize,
    labels: &[String],
    top_k: usize,
) -> Vec<Vec<(String, f32)>> {
    data.chunks(columns)
        .map(|row| top_predictions(row, labels, top_k))
        .collect()
}
