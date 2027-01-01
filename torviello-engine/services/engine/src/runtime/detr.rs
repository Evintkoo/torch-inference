// Copyright (c) 2026 Torviello.
//! Detectors such as D-FINE and RT-DETR answer with `logits` `[batch, queries,
//! classes]` and `pred_boxes` `[batch, queries, 4]` (centre and size, 0..1 of the
//! input). Both become the detector rows the detection route already decodes. Pure.
use super::{AppError, AppResult, ImageSpec};

pub(super) const LOGITS: &str = "logits";
pub(super) const BOXES: &str = "pred_boxes";

/// Rows of `cx, cy, w, h` in input pixels, objectness 1, then each class's sigmoid.
#[allow(clippy::cast_precision_loss)]
fn fuse(logits: &[f32], boxes: &[f32], classes: usize, spec: ImageSpec) -> AppResult<Vec<f32>> {
    if classes == 0
        || !logits.len().is_multiple_of(classes)
        || boxes.len() != logits.len() / classes * 4
        || !super::output::all_finite(logits)
        || !super::output::all_finite(boxes)
    {
        return Err(AppError::Internal);
    }
    let (width, height) = (spec.width as f32, spec.height as f32);
    let mut rows = Vec::with_capacity(logits.len() / classes * (5 + classes));
    for (scores, found) in logits.chunks_exact(classes).zip(boxes.as_chunks::<4>().0) {
        rows.extend([
            found[0] * width,
            found[1] * height,
            found[2] * width,
            found[3] * height,
            1.0,
        ]);
        rows.extend(scores.iter().map(|logit| 1.0 / (1.0 + (-logit).exp())));
    }
    Ok(rows)
}

/// Check that the two output shapes describe the same queries, then [`fuse`] them
/// into `[batch, queries, 5 + classes]`.
pub(super) fn rows(
    (logit_shape, logits): (&[i64], &[f32]),
    (box_shape, boxes): (&[i64], &[f32]),
    classes: usize,
    spec: ImageSpec,
) -> AppResult<(Vec<f32>, Vec<i64>)> {
    let (&[batch, queries, width], &[box_batch, box_queries, 4]) = (logit_shape, box_shape) else {
        return Err(AppError::Internal);
    };
    if batch != box_batch || queries != box_queries || usize::try_from(width) != Ok(classes) {
        return Err(AppError::Internal);
    }
    let columns = i64::try_from(5 + classes).map_err(|_| AppError::Internal)?;
    Ok((
        fuse(logits, boxes, classes, spec)?,
        vec![batch, queries, columns],
    ))
}

#[cfg(test)]
#[path = "detr_tests.rs"]
mod tests;
