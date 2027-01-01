// Copyright (c) 2026 Torviello.
//! Pillow 13.0.0's resize and grey conversion, byte for byte, for models that ask
//! with `resample = "pillow"`. It follows libImaging/Resample.c: two passes, the
//! weights in 22-bit fixed point, and each pass rounded and clipped to 8 bits.
use image::{DynamicImage, GrayImage, ImageBuffer, Luma, Pixel};

use super::prep::ResizeFilter;

const BITS: u32 = 22;
const HALF: i32 = 1 << (BITS - 1);

/// The source pixels each output pixel along one side is made of, and their weights.
struct Taps {
    /// For each output pixel the first source pixel and where its weights end.
    spans: Vec<(usize, usize)>,
    weights: Vec<i32>,
}

impl Taps {
    fn iter(&self) -> impl Iterator<Item = (usize, &[i32])> {
        let mut start = 0;
        self.spans.iter().map(move |&(first, end)| {
            let weights = &self.weights[start..end];
            start = end;
            (first, weights)
        })
    }
}

/// How far the filter reaches, and its value at `x`.
fn kernel(filter: ResizeFilter) -> (f64, fn(f64) -> f64) {
    match filter {
        ResizeFilter::Triangle => (1.0, |x| (1.0 - x.abs()).max(0.0)),
        // Keys' cubic with a = -0.5.
        ResizeFilter::Bicubic => (2.0, |x| {
            let x = x.abs();
            if x < 1.0 {
                (1.5 * x - 2.5) * x * x + 1.0
            } else if x < 2.0 {
                (((x - 5.0) * x + 8.0) * x - 4.0) * -0.5
            } else {
                0.0
            }
        }),
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn taps(from: usize, to: usize, filter: ResizeFilter) -> Taps {
    let (support, value) = kernel(filter);
    let scale = from as f64 / to as f64;
    let widen = scale.max(1.0);
    let (reach, step) = (support * widen, 1.0 / widen);
    let mut spans = Vec::with_capacity(to);
    let mut weights = Vec::new();
    let mut raw = Vec::new();
    for out in 0..to {
        let centre = (out as f64 + 0.5) * scale;
        // Truncated toward zero, as the C casts do.
        let first = ((centre - reach + 0.5) as i64).max(0) as usize;
        let last = (((centre + reach + 0.5) as i64).max(0) as usize).min(from);
        raw.clear();
        raw.extend((first..last).map(|at| value((at as f64 - centre + 0.5) * step)));
        let sum: f64 = raw.iter().sum();
        weights.extend(raw.iter().map(|&weight| {
            let weight = if sum == 0.0 { weight } else { weight / sum };
            let fixed = weight * f64::from(1_u32 << BITS);
            (fixed + 0.5_f64.copysign(fixed)) as i32
        }));
        spans.push((first, weights.len()));
    }
    Taps { spans, weights }
}

fn clip(sum: i32) -> u8 {
    u8::try_from((sum >> BITS).clamp(0, 255)).unwrap_or(u8::MAX)
}

/// Every row resampled along its length. `C` is the channel count.
fn horizontal<const C: usize>(pixels: &[u8], width: usize, taps: &Taps) -> Vec<u8> {
    let rows = pixels.len() / (width * C);
    let mut out = Vec::with_capacity(rows * taps.spans.len() * C);
    for row in pixels.chunks_exact(width * C) {
        for (first, weights) in taps.iter() {
            let mut sums = [HALF; C];
            let source = row[first * C..].as_chunks::<C>().0.iter();
            for (pixel, &weight) in source.zip(weights) {
                for (sum, &value) in sums.iter_mut().zip(pixel) {
                    *sum += i32::from(value) * weight;
                }
            }
            out.extend(sums.map(clip));
        }
    }
    out
}

/// Every column resampled, one whole output row at a time. `row` is the length of
/// a row in bytes.
fn vertical(pixels: &[u8], row: usize, taps: &Taps) -> Vec<u8> {
    let mut out = Vec::with_capacity(row * taps.spans.len());
    let mut sums = vec![0_i32; row];
    for (first, weights) in taps.iter() {
        sums.fill(HALF);
        let source = pixels[first * row..].chunks_exact(row);
        for (line, &weight) in source.zip(weights) {
            for (sum, &value) in sums.iter_mut().zip(line) {
                *sum += i32::from(value) * weight;
            }
        }
        out.extend(sums.iter().map(|&sum| clip(sum)));
    }
    out
}

/// `pixels` resized to `width` by `height`. Alpha is not premultiplied as Pillow
/// does it, so only pictures of one or three channels give Pillow's bytes.
pub(super) fn resize<P: Pixel<Subpixel = u8> + 'static>(
    pixels: &ImageBuffer<P, Vec<u8>>,
    width: u32,
    height: u32,
    filter: ResizeFilter,
) -> ImageBuffer<P, Vec<u8>> {
    let (from_width, from_height) = (pixels.width() as usize, pixels.height() as usize);
    let (to_width, to_height) = (width as usize, height as usize);
    let channels = usize::from(P::CHANNEL_COUNT);
    let across = |data: &[u8], from: usize| {
        let taps = taps(from, to_width, filter);
        match channels {
            1 => horizontal::<1>(data, from, &taps),
            3 => horizontal::<3>(data, from, &taps),
            _ => horizontal::<4>(data, from, &taps),
        }
    };
    let down = |data: &[u8], row: usize| vertical(data, row, &taps(from_height, to_height, filter));
    let source = pixels.as_raw().as_slice();
    // Pillow 13 runs the vertical pass first when the height shrinks by more
    // than twice what the width does: h - th > 2 (w - tw), without signs.
    let tall = from_height > to_height;
    let data = if tall && from_height - to_height + 2 * to_width > 2 * from_width {
        let low = down(source, from_width * channels);
        if to_width == from_width {
            low
        } else {
            across(&low, from_width)
        }
    } else {
        let wide = (to_width != from_width).then(|| across(source, from_width));
        let wide = wide.as_deref().unwrap_or(source);
        if to_height == from_height {
            wide.to_vec()
        } else {
            down(wide, to_width * channels)
        }
    };
    ImageBuffer::from_raw(width, height, data).expect("the passes give width by height pixels")
}

/// The picture in one channel as `convert("L")` makes it.
pub(super) fn luma(image: &DynamicImage) -> GrayImage {
    if matches!(
        image,
        DynamicImage::ImageLuma8(_) | DynamicImage::ImageLumaA8(_)
    ) {
        return image.to_luma8();
    }
    let colour = image.to_rgb8();
    GrayImage::from_fn(colour.width(), colour.height(), |x, y| {
        let [r, g, b] = colour.get_pixel(x, y).0.map(u32::from);
        let grey = (r * 19_595 + g * 38_470 + b * 7_471 + 0x8000) >> 16;
        Luma([u8::try_from(grey).unwrap_or(u8::MAX)])
    })
}

#[cfg(test)]
#[path = "pillow_tests.rs"]
pub(super) mod tests;
