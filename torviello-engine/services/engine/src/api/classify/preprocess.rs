// Copyright (c) 2026 Torviello.
//! Single-pass image preprocessing for classify and detect (ticket 0060,
//! PERF-02.05): convert only when the source layout differs, resize with the
//! Triangle filter, and write `[0, 1]` floats channel-first straight into the
//! caller's batch buffer.
//!
//! The resize is a port of `image` 0.25's `imageops::resize` with
//! `FilterType::Triangle` (a vertical pass into an `f32` buffer, then a
//! horizontal pass rounded back to `u8`), doing the same float operations in
//! the same order, so every output is bit-identical to
//! `image::imageops::resize` followed by `f32::from(value) / 255.0`. What
//! changes is where the memory comes from: the intermediate buffer and the
//! weights live in the [`Preprocessor`] and are reused across a batch, and no
//! per-channel or per-image vectors are built.
use std::borrow::Cow;

use image::DynamicImage;

use super::prep::{AS_TODAY, ImagePrep};
use crate::error::{AppError, AppResult};
use crate::runtime::ImageSpec;
use crate::runtime::layout::InputLayout;

/// Triangle filter support, as in `image::imageops::FilterType::Triangle`.
const SUPPORT: f32 = 1.0;
/// Largest `u8` channel value, as an `f32`.
const MAX_VALUE: f32 = 255.0;
/// `UNIT[v]` is `f32::from(v) / 255.0`, computed once: the same IEEE division,
/// so a table lookup is bit-identical to dividing per value.
const UNIT: [f32; 256] = {
    let mut table = [0.0; 256];
    let mut value = 0;
    while value < 256 {
        #[allow(clippy::cast_precision_loss)]
        {
            table[value] = value as f32 / MAX_VALUE;
        }
        value += 1;
    }
    table
};

/// Reusable scratch for preprocessing a batch of images to one [`ImageSpec`].
pub struct Preprocessor {
    spec: ImageSpec,
    layout: InputLayout,
    /// Vertical-pass output: `width x spec.height x channels` floats.
    columns: Vec<f32>,
    weights: Vec<f32>,
    /// Horizontal-pass weights for every output column, back to back.
    taps: Vec<f32>,
    /// Where each output column's weights sit in `taps`.
    spans: Vec<Span>,
    /// The (source width, output width) `spans` and `taps` were computed for.
    span_key: Option<(usize, usize)>,
}

impl Preprocessor {
    #[must_use]
    pub fn new(spec: ImageSpec) -> Self {
        Self::with_layout(spec, InputLayout::Nchw)
    }

    /// As [`Preprocessor::new`], writing each image in `layout`: channel-first
    /// (`[c, h, w]`) or channels-last (`[h, w, c]`). The values are the same.
    #[must_use]
    pub fn with_layout(spec: ImageSpec, layout: InputLayout) -> Self {
        Self {
            spec,
            layout,
            columns: Vec::new(),
            weights: Vec::new(),
            taps: Vec::new(),
            spans: Vec::new(),
            span_key: None,
        }
    }

    /// True when this preprocessor writes `spec` in `layout`, so its scratch
    /// can serve another batch of the same model.
    #[must_use]
    pub fn serves(&self, spec: ImageSpec, layout: InputLayout) -> bool {
        self.spec == spec && self.layout == layout
    }

    /// Release scratch buffers whose capacity exceeds `max_floats`, so one
    /// very large upload does not keep its working memory pinned in a
    /// long-lived thread. Smaller buffers are kept for the next batch.
    pub fn trim(&mut self, max_floats: usize) {
        if self.columns.capacity() > max_floats {
            self.columns = Vec::new();
        }
        if self.taps.capacity() > max_floats {
            self.taps = Vec::new();
            self.spans = Vec::new();
            self.span_key = None;
        }
    }

    /// Append `image`, resized and scaled to `[0, 1]`, in the layout (channel-first
    /// unless asked otherwise), to `out`.
    ///
    /// # Errors
    /// `BackendUnavailable` when the spec asks for a channel count other than
    /// 1, 3, or 4 (`out` is left unchanged).
    pub fn push(&mut self, image: &DynamicImage, out: &mut Vec<f32>) -> AppResult<()> {
        let channels = self.spec.channels as usize;
        let pixels = source_pixels(image, self.spec.channels)?;
        let (width, height) = (image.width() as usize, image.height() as usize);
        let (new_width, new_height) = (self.spec.width as usize, self.spec.height as usize);
        let start = out.len();
        out.resize(start + channels * new_width * new_height, 0.0);
        let target = &mut out[start..];
        let order = Order::new(self.layout, channels, new_width * new_height);
        if width == 0 || height == 0 {
            // `resize` of an empty image is an all-zero buffer.
            return Ok(());
        }
        if (width, height) == (new_width, new_height) {
            for (index, pixel) in pixels.chunks_exact(channels).enumerate() {
                for (channel, value) in pixel.iter().enumerate() {
                    target[order.at(channel, index)] = UNIT[usize::from(*value)];
                }
            }
            return Ok(());
        }
        let geometry = Geometry {
            channels,
            width,
            height,
            new_width,
            new_height,
        };
        self.vertical(&pixels, geometry);
        self.horizontal(geometry, order, target);
        Ok(())
    }

    /// [`Preprocessor::push`] the way `prep` asks: framed first, standardized after.
    ///
    /// # Errors
    /// As [`Preprocessor::push`], and `InvalidInput` for a picture too long to resize.
    pub fn push_as(
        &mut self,
        image: &DynamicImage,
        prep: &ImagePrep,
        out: &mut Vec<f32>,
    ) -> AppResult<()> {
        let start = out.len();
        self.push(&*prep.frame(image, self.spec)?, out)?;
        prep.standardize(&mut out[start..], self.spec.channels as usize, self.layout);
        Ok(())
    }

    /// Resample every column from `height` to `new_height` rows into `columns`.
    ///
    /// Row-major: each output row is the weighted sum of whole contiguous
    /// source rows, so the inner loop is a straight `axpy` the compiler
    /// vectorizes. Every output value still sums its taps from `0.0` in tap
    /// order, the same float operations as `image`, so it is bit-identical.
    #[allow(clippy::cast_precision_loss)]
    fn vertical(&mut self, pixels: &[u8], g: Geometry) {
        let row_len = g.width * g.channels;
        self.columns.clear();
        self.columns.resize(row_len * g.new_height, 0.0);
        let ratio = g.height as f32 / g.new_height as f32;
        for (outy, out_row) in self.columns.chunks_exact_mut(row_len).enumerate() {
            let left = weights(&mut self.weights, outy, ratio, g.height);
            for (i, &weight) in self.weights.iter().enumerate() {
                let source = &pixels[(left + i) * row_len..][..row_len];
                for (total, &value) in out_row.iter_mut().zip(source) {
                    *total += f32::from(value) * weight;
                }
            }
        }
    }

    /// Resample every row of `columns` from `width` to `new_width` pixels,
    /// round to `u8` like `image`, and write `[0, 1]` floats in the layout.
    ///
    /// The horizontal weights depend only on the output column, so they are
    /// computed once per call instead of once per (column, row); rows are then
    /// walked in memory order. Per output value the taps are summed in the
    /// same order as `image`, so it is bit-identical.
    #[allow(clippy::cast_precision_loss)]
    fn horizontal(&mut self, g: Geometry, order: Order, target: &mut [f32]) {
        let ratio = g.width as f32 / g.new_width as f32;
        if self.span_key != Some((g.width, g.new_width)) {
            self.fill_spans(ratio, g);
        }
        match g.channels {
            1 => resample_rows::<1>(&self.columns, &self.spans, &self.taps, g, order, target),
            3 => resample_rows::<3>(&self.columns, &self.spans, &self.taps, g, order, target),
            _ => resample_rows::<4>(&self.columns, &self.spans, &self.taps, g, order, target),
        }
    }

    /// Compute the horizontal weights of every output column once; images of
    /// the same width in one batch reuse them. Both buffers are reserved to
    /// their bound up front: `new_width` spans, each of at most
    /// `2 * ceil(max(ratio, 1)) + 2` taps (the Triangle support on both sides).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn fill_spans(&mut self, ratio: f32, g: Geometry) {
        self.spans.clear();
        self.taps.clear();
        let support = (SUPPORT * ratio.max(1.0)).ceil() as usize;
        self.spans.reserve_exact(g.new_width);
        self.taps.reserve_exact(g.new_width * (2 * support + 2));
        self.weights.reserve_exact(2 * support + 2);
        for outx in 0..g.new_width {
            let left = weights(&mut self.weights, outx, ratio, g.width);
            self.spans.push(Span {
                left,
                start: self.taps.len(),
                len: self.weights.len(),
            });
            self.taps.extend_from_slice(&self.weights);
        }
        self.span_key = Some((g.width, g.new_width));
    }
}

/// One output column of the horizontal pass: its first source pixel and its
/// taps in `Preprocessor::taps`.
#[derive(Clone, Copy)]
struct Span {
    left: usize,
    start: usize,
    len: usize,
}

/// The horizontal pass for `C` channels (1, 3 or 4; `source_pixels` refuses
/// the rest), so the per-channel accumulators live in registers.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn resample_rows<const C: usize>(
    columns: &[f32],
    spans: &[Span],
    taps: &[f32],
    g: Geometry,
    order: Order,
    target: &mut [f32],
) {
    let row_len = g.width * C;
    for (y, row) in columns.chunks_exact(row_len).enumerate() {
        let base = y * g.new_width;
        for (outx, span) in spans.iter().enumerate() {
            let weights = &taps[span.start..span.start + span.len];
            let source = &row[span.left * C..(span.left + span.len) * C];
            let mut totals = [0.0_f32; C];
            for (pixel, &weight) in source.as_chunks::<C>().0.iter().zip(weights) {
                for (total, &value) in totals.iter_mut().zip(pixel) {
                    *total += value * weight;
                }
            }
            for (channel, total) in totals.into_iter().enumerate() {
                // `image` clamps to the channel range and rounds to nearest.
                let value = total.clamp(0.0, MAX_VALUE).round() as u8;
                target[order.at(channel, base + outx)] = UNIT[usize::from(value)];
            }
        }
    }
}

/// Index of a value in one image's output: `channel * channel_stride + pixel * pixel_stride`
/// where `pixel` is `y * width + x`. Channel-first strides are (plane, 1); channels-last (1, channels).
#[derive(Clone, Copy)]
struct Order {
    channel_stride: usize,
    pixel_stride: usize,
}

impl Order {
    fn new(layout: InputLayout, channels: usize, plane: usize) -> Self {
        match layout {
            InputLayout::Nchw => Self {
                channel_stride: plane,
                pixel_stride: 1,
            },
            InputLayout::ChannelsLast => Self {
                channel_stride: 1,
                pixel_stride: channels,
            },
        }
    }

    fn at(self, channel: usize, pixel: usize) -> usize {
        channel * self.channel_stride + pixel * self.pixel_stride
    }
}

#[derive(Clone, Copy)]
struct Geometry {
    channels: usize,
    width: usize,
    height: usize,
    new_width: usize,
    new_height: usize,
}

/// Fill `ws` with the normalized Triangle weights for output index `out` and
/// return the first contributing input index, exactly as `image` computes them.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn weights(ws: &mut Vec<f32>, out: usize, ratio: f32, size: usize) -> usize {
    let sratio = if ratio < 1.0 { 1.0 } else { ratio };
    let src_support = SUPPORT * sratio;
    let input = (out as f32 + 0.5) * ratio;
    // Image sides are bounded by the decode limits (8192), far below i64::MAX.
    let size = i64::try_from(size).unwrap_or(i64::MAX);
    let left = ((input - src_support).floor() as i64).clamp(0, size - 1);
    let right = ((input + src_support).ceil() as i64).clamp(left + 1, size);
    let input = input - 0.5;
    ws.clear();
    let mut sum = 0.0;
    for i in left..right {
        let w = triangle((i as f32 - input) / sratio);
        ws.push(w);
        sum += w;
    }
    for w in ws.iter_mut() {
        *w /= sum;
    }
    left as usize
}

fn triangle(x: f32) -> f32 {
    if x.abs() < 1.0 { 1.0 - x.abs() } else { 0.0 }
}

/// The image's pixels in the spec's layout, borrowed when it already is.
fn source_pixels(image: &DynamicImage, channels: u32) -> AppResult<Cow<'_, [u8]>> {
    Ok(match (channels, image) {
        (1, DynamicImage::ImageLuma8(buffer)) => Cow::Borrowed(buffer.as_raw().as_slice()),
        (1, _) => Cow::Owned(image.to_luma8().into_raw()),
        (3, DynamicImage::ImageRgb8(buffer)) => Cow::Borrowed(buffer.as_raw().as_slice()),
        (3, _) => Cow::Owned(image.to_rgb8().into_raw()),
        (4, DynamicImage::ImageRgba8(buffer)) => Cow::Borrowed(buffer.as_raw().as_slice()),
        (4, _) => Cow::Owned(image.to_rgba8().into_raw()),
        _ => return Err(AppError::BackendUnavailable),
    })
}

/// Resize to the model input and scale to `[0, 1]`, channel-first.
///
/// # Errors
/// `BackendUnavailable` for a channel count other than 1, 3, or 4.
pub fn normalize(image: &DynamicImage, spec: ImageSpec) -> AppResult<Vec<f32>> {
    normalize_as(image, spec, &AS_TODAY)
}

/// [`normalize`] the way `prep` asks.
///
/// # Errors
/// As [`Preprocessor::push_as`].
pub fn normalize_as(
    image: &DynamicImage,
    spec: ImageSpec,
    prep: &ImagePrep,
) -> AppResult<Vec<f32>> {
    let mut out =
        Vec::with_capacity(spec.channels as usize * spec.height as usize * spec.width as usize);
    with_scratch(spec, InputLayout::Nchw, |preprocessor| {
        preprocessor.push_as(image, prep, &mut out)
    })?;
    Ok(out)
}

/// Scratch kept by each thread past one batch: 4 Mi floats (16 MiB), enough
/// for the vertical pass of a 4096-pixel-wide RGB image at 224 rows. A batch
/// that needed more frees it afterwards (`Preprocessor::trim`).
const MAX_RETAINED_SCRATCH: usize = 4 * 1024 * 1024;

thread_local! {
    /// The last preprocessor this thread used. Preparation runs on the
    /// blocking pool, whose threads outlive requests, so the resize scratch
    /// (columns, weights) is allocated once per thread and model input rather
    /// than once per request.
    static SCRATCH: std::cell::RefCell<Option<Preprocessor>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `work` with this thread's preprocessor for `spec` in `layout`,
/// replacing it when the last batch was for another input.
///
/// # Errors
/// Whatever `work` returns.
pub fn with_scratch<T>(
    spec: ImageSpec,
    layout: InputLayout,
    work: impl FnOnce(&mut Preprocessor) -> AppResult<T>,
) -> AppResult<T> {
    SCRATCH.with_borrow_mut(|slot| {
        let preprocessor = match slot {
            Some(preprocessor) if preprocessor.serves(spec, layout) => preprocessor,
            _ => slot.insert(Preprocessor::with_layout(spec, layout)),
        };
        let result = work(preprocessor);
        preprocessor.trim(MAX_RETAINED_SCRATCH);
        result
    })
}

#[cfg(test)]
#[path = "preprocess_tests.rs"]
mod tests;
