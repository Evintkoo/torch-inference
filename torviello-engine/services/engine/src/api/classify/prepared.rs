// Copyright (c) 2026 Torviello.
//! Classify split into prepare (decode and normalize, no model run) and infer
//! (forward and rank), so the prepare half can run outside the inference
//! permit (ticket 0065, FR-8.1). `classify_images` is the two in a row, so
//! both modes share one code path and one set of outputs (FR-8.2).
use std::time::Instant;

use axum::body::Bytes;

use super::prep::{AS_TODAY, ImagePrep};
use super::{Classification, decode_for, preprocess, rank};
use crate::api::{AppState, RequestContext};
use crate::error::{AppError, AppResult};
use crate::runtime::layout::InputLayout;
use crate::runtime::{ImageSpec, ModelGuard, TensorInput};

/// A normalized batch ready for the forward pass.
#[derive(Debug)]
pub struct Prepared {
    pub data: Vec<f32>,
    pub shape: [i64; 4],
    pub rows: usize,
}

/// Decode and normalize `images` to the model's input spec.
///
/// # Errors
/// `BackendUnavailable` without an image spec, `InvalidInput` for an image
/// that does not decode, `PayloadTooLarge` for a batch beyond `i64`.
pub fn prepare_images(guard: &ModelGuard, images: &[Bytes]) -> AppResult<Prepared> {
    prepare_timed(
        guard.image_spec().ok_or(AppError::BackendUnavailable)?,
        guard.input_layout(),
        guard.scaled_jpeg(),
        guard.image_prep(),
        images,
    )
    .map(|(prepared, _)| prepared)
}

/// [`prepare_images`] for a known spec.
///
/// # Errors
/// As [`prepare_images`].
pub fn prepare_with(spec: ImageSpec, images: &[Bytes]) -> AppResult<Prepared> {
    prepare_with_layout(spec, InputLayout::Nchw, images)
}

/// [`prepare_with`] writing the floats in `layout`. `shape` stays the logical
/// `[batch, channels, height, width]`; with `ChannelsLast` the data in memory
/// is `[batch, height, width, channels]` (ticket 0065, C6).
///
/// # Errors
/// As [`prepare_images`].
pub fn prepare_with_layout(
    spec: ImageSpec,
    layout: InputLayout,
    images: &[Bytes],
) -> AppResult<Prepared> {
    prepare_timed(spec, layout, false, &AS_TODAY, images).map(|(prepared, _)| prepared)
}

/// Time spent in the two halves of prepare, summed over the batch (Q2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrepareTimes {
    /// Compressed bytes to pixels (`decode_for`).
    pub decode_us: u64,
    /// Pixels to normalized floats (resize, colour conversion, layout).
    pub resize_us: u64,
    /// Images opened at a reduced size (`inference_scaled_jpeg`).
    pub scaled: usize,
}

fn micros_since(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX)
}

/// [`prepare_with_layout`] that also reports how long decode and resize took, and opens
/// large JPEGs at a reduced size when `scaled_jpeg` is set and compiled in. Each image is
/// prepared as `prep` asks.
///
/// # Errors
/// As [`prepare_images`].
pub fn prepare_timed(
    spec: ImageSpec,
    layout: InputLayout,
    scaled_jpeg: bool,
    prep: &ImagePrep,
    images: &[Bytes],
) -> AppResult<(Prepared, PrepareTimes)> {
    let mut data = Vec::with_capacity(
        images.len() * spec.channels as usize * spec.height as usize * spec.width as usize,
    );
    let mut times = PrepareTimes::default();
    preprocess::with_scratch(spec, layout, |preprocessor| {
        for image in images {
            let started = Instant::now();
            // A reduced picture has other pixels than the one Pillow reads.
            let reduce = scaled_jpeg && prep.resample.is_none();
            let decoded = if let Some(reduced) = decode_reduced(reduce, image, prep.cover(spec)) {
                times.scaled += 1;
                reduced?
            } else {
                decode_for(prep, image)?
            };
            times.decode_us = times.decode_us.saturating_add(micros_since(started));
            let started = Instant::now();
            preprocessor.push_as(&decoded, prep, &mut data)?;
            times.resize_us = times.resize_us.saturating_add(micros_since(started));
        }
        Ok(())
    })?;
    let rows = images.len();
    let batch = i64::try_from(rows).map_err(|_| AppError::PayloadTooLarge)?;
    let shape = [
        batch,
        i64::from(spec.channels),
        i64::from(spec.height),
        i64::from(spec.width),
    ];
    Ok((Prepared { data, shape, rows }, times))
}

#[cfg(feature = "turbojpeg")]
fn decode_reduced(
    enabled: bool,
    image: &[u8],
    spec: ImageSpec,
) -> Option<AppResult<image::DynamicImage>> {
    enabled
        .then(|| super::scaled_jpeg::decode(image, spec))
        .flatten()
}

/// Configuration refuses the setting in a build without the feature.
#[cfg(not(feature = "turbojpeg"))]
fn decode_reduced(
    _enabled: bool,
    _image: &[u8],
    _spec: ImageSpec,
) -> Option<AppResult<image::DynamicImage>> {
    None
}

/// [`prepare_images`] for a blocking closure that owns the model reference
/// and the uploads: the guard comes back with the batch so the permit step can
/// use it. Logs `prepare_done` at debug.
///
/// # Errors
/// As [`prepare_images`].
pub fn prepare_owned(guard: ModelGuard, images: &[Bytes]) -> AppResult<(ModelGuard, Prepared)> {
    let started = Instant::now();
    let (prepared, times) = prepare_timed(
        guard.image_spec().ok_or(AppError::BackendUnavailable)?,
        guard.input_layout(),
        guard.scaled_jpeg(),
        guard.image_prep(),
        images,
    )?;
    let bytes_in: usize = images.iter().map(Bytes::len).sum();
    let tensor_len = prepared.data.len();
    let micros = micros_since(started);
    tracing::debug!(
        event = "prepare_done",
        route = "classify",
        bytes_in,
        tensor_len,
        micros,
        decode_us = times.decode_us,
        resize_us = times.resize_us,
        scaled = times.scaled,
        "prepared"
    );
    Ok((guard, prepared))
}

/// Run the model on a prepared batch and rank every row.
///
/// # Errors
/// `Internal` when the output does not match the labels, otherwise the model's error.
pub fn infer_prepared(
    guard: &ModelGuard,
    prepared: &Prepared,
    top_k: u32,
) -> AppResult<Vec<Classification>> {
    let output = guard.infer(TensorInput::new(&prepared.data, &prepared.shape))?;
    rank_rows(guard.labels(), &output.data, prepared.rows, top_k)
}

/// Rank `rows` rows of class scores, each with its own top `top_k`.
///
/// # Errors
/// `Internal` when the scores do not match the labels and the row count.
pub fn rank_rows(
    labels: &[String],
    scores: &[f32],
    rows: usize,
    top_k: u32,
) -> AppResult<Vec<Classification>> {
    let columns = labels.len();
    if columns == 0 || scores.len() != rows * columns {
        return Err(AppError::Internal);
    }
    let top_k = usize::try_from(top_k).unwrap_or(columns).min(columns);
    Ok(rank(scores, columns, labels, top_k))
}

/// Admission, audit, and the run for one `/classify` request. Returns the
/// audit id with the outcome; only a shed or an audit failure is an `Err`.
///
/// With no prepare stage (the default) this is the 0060 path: permit first,
/// then decode, forward and rank inside it. With one, decode and normalize run
/// in the stage, and the permit is taken afterwards for forward and rank only
/// (or, with a batcher, the prepared tensor joins a batch that takes it).
/// The model reference, the slot and the permit each move into the closure
/// that uses them, so a dropped client releases none of them early.
pub(super) async fn run_inference(
    state: &AppState,
    context: &RequestContext,
    model_id: &str,
    guard: ModelGuard,
    images: Vec<Bytes>,
    top_k: u32,
) -> AppResult<(Option<i64>, AppResult<Vec<Classification>>)> {
    let Some(prep) = &state.prepare else {
        let admission = state.pool.admit_wait("classify").await?;
        let audit_id = crate::api::begin_audit(state, context, "inference", model_id).await?;
        let result = admission
            .run(move || super::classify_images(&guard, &images, top_k))
            .await;
        return Ok((audit_id, result));
    };
    let ready = prep
        .run("classify", move || prepare_owned(guard, &images))
        .await;
    let (guard, prepared) = match ready {
        Ok(ready) => ready,
        Err(error @ AppError::TooManyRequests { .. }) => return Err(error),
        Err(error) => {
            let audit_id = crate::api::begin_audit(state, context, "inference", model_id).await?;
            return Ok((audit_id, Err(error)));
        }
    };
    if let Some(batcher) = &state.batcher {
        let audit_id = crate::api::begin_audit(state, context, "inference", model_id).await?;
        return Ok((audit_id, batcher.submit(guard, prepared, top_k).await));
    }
    let admission = state.pool.admit_wait("classify").await?;
    let audit_id = crate::api::begin_audit(state, context, "inference", model_id).await?;
    let result = admission
        .run(move || infer_prepared(&guard, &prepared, top_k))
        .await;
    Ok((audit_id, result))
}
