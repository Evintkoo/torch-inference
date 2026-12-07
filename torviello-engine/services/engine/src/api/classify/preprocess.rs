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

use crate::error::{AppError, AppResult};
use crate::runtime::ImageSpec;
use crate::runtime::layout::InputLayout;

/// Triangle filter support, as in `image::imageops::FilterType::Triangle`.
const SUPPORT: f32 = 1.0;
/// Largest `u8` channel value, as an `f32`.
const MAX_VALUE: f32 = 255.0;

/// Reusable scratch for preprocessing a batch of images to one [`ImageSpec`].
pub struct Preprocessor {
    spec: ImageSpec,
    layout: InputLayout,
    /// Vertical-pass output: `width x spec.height x channels` floats.
    columns: Vec<f32>,
    weights: Vec<f32>,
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
                    target[order.at(channel, index)] = f32::from(*value) / MAX_VALUE;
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

    /// Resample every column from `height` to `new_height` rows into `columns`.
    #[allow(clippy::cast_precision_loss)]
    fn vertical(&mut self, pixels: &[u8], g: Geometry) {
        self.columns.clear();
        self.columns
            .resize(g.width * g.new_height * g.channels, 0.0);
        let ratio = g.height as f32 / g.new_height as f32;
        for outy in 0..g.new_height {
            let left = weights(&mut self.weights, outy, ratio, g.height);
            for x in 0..g.width {
                for channel in 0..g.channels {
                    let mut total = 0.0;
                    for (i, weight) in self.weights.iter().enumerate() {
                        let value = pixels[((left + i) * g.width + x) * g.channels + channel];
                        total += f32::from(value) * weight;
                    }
                    self.columns[(outy * g.width + x) * g.channels + channel] = total;
                }
            }
        }
    }

    /// Resample every row of `columns` from `width` to `new_width` pixels,
    /// round to `u8` like `image`, and write `[0, 1]` floats channel-first.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn horizontal(&mut self, g: Geometry, order: Order, target: &mut [f32]) {
        let ratio = g.width as f32 / g.new_width as f32;
        for outx in 0..g.new_width {
            let left = weights(&mut self.weights, outx, ratio, g.width);
            for y in 0..g.new_height {
                for channel in 0..g.channels {
                    let mut total = 0.0;
                    for (i, weight) in self.weights.iter().enumerate() {
                        total +=
                            self.columns[(y * g.width + left + i) * g.channels + channel] * weight;
                    }
                    // `image` clamps to the channel range and rounds to nearest.
                    let value = total.clamp(0.0, MAX_VALUE).round() as u8;
                    target[order.at(channel, y * g.new_width + outx)] =
                        f32::from(value) / MAX_VALUE;
                }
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
    let mut out =
        Vec::with_capacity(spec.channels as usize * spec.height as usize * spec.width as usize);
    Preprocessor::new(spec).push(image, &mut out)?;
    Ok(out)
}
