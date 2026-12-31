// Copyright (c) 2026 Torviello.
//! JPEGs opened with libjpeg-turbo: large ones at a reduced size (ticket 0087,
//! iteration 6), and whole ones for a model that asks to be prepared as Pillow does.
//!
//! JPEG can be decoded straight to 1/2, 1/4 or 1/8 of its size, which skips most of the
//! work when the model's input is much smaller than the photo. The pixels differ slightly
//! from a full decode, so this is opt-in (`inference_scaled_jpeg`). The library is C code
//! reading untrusted bytes: it decodes pixels only after their declared size passed the
//! shared limits, and with its own memory and scan limits set.
use image::{DynamicImage, RgbImage};
use turbojpeg::{Colorspace, Decompressor, Image, PixelFormat, ScalingFactor};

use super::{MAX_DECODE_ALLOC_BYTES, MAX_DECODE_DIMENSION};
use crate::error::{AppError, AppResult};
use crate::runtime::ImageSpec;

const RGB: usize = 3;
/// A progressive file may repeat scans to burn CPU; real encoders write about ten.
const MAX_SCANS: u32 = 100;
const JPEG_MAGIC: [u8; 3] = [0xFF, 0xD8, 0xFF];

/// Decode `bytes` at the smallest size that still covers `spec`. `None` hands the image to
/// the regular decoder: not a JPEG, a colour space this path does not take, or no smaller
/// size covers the input.
pub(super) fn decode(bytes: &[u8], spec: ImageSpec) -> Option<AppResult<DynamicImage>> {
    open(bytes, |width, height| reduction(width, height, spec))
}

/// Decode a JPEG at its full size, with the pixels Pillow gets from the same
/// library. `None` hands the image to the regular decoder: not a JPEG, or a
/// colour space this path does not take.
pub(super) fn decode_full(bytes: &[u8]) -> Option<AppResult<DynamicImage>> {
    open(bytes, |_, _| Some(ScalingFactor::ONE))
}

/// The checks before any pixel is decoded, then a decode at the size `factor`
/// picks from the declared one.
fn open(
    bytes: &[u8],
    factor: impl FnOnce(usize, usize) -> Option<ScalingFactor>,
) -> Option<AppResult<DynamicImage>> {
    if !bytes.starts_with(&JPEG_MAGIC) {
        return None;
    }
    let Ok(mut decoder) = limited_decoder() else {
        return Some(Err(AppError::Internal));
    };
    let Ok(header) = decoder.read_header(bytes) else {
        return Some(Err(AppError::InvalidInput));
    };
    if !within_limits(header.width, header.height) {
        return Some(Err(AppError::InvalidInput));
    }
    if header.is_lossless || matches!(header.colorspace, Colorspace::CMYK | Colorspace::YCCK) {
        return None;
    }
    let factor = factor(header.width, header.height)?;
    let size = (factor.scale(header.width), factor.scale(header.height));
    Some(run(&mut decoder, bytes, factor, size).ok_or(AppError::InvalidInput))
}

fn limited_decoder() -> turbojpeg::Result<Decompressor> {
    let mut decoder = Decompressor::new()?;
    decoder.set_max_memory(usize::try_from(MAX_DECODE_ALLOC_BYTES).ok())?;
    decoder.set_scan_limit(MAX_SCANS)?;
    Ok(decoder)
}

/// The limits `decode_image` applies, on the full declared size.
fn within_limits(width: usize, height: usize) -> bool {
    let side = MAX_DECODE_DIMENSION as usize;
    (1..=side).contains(&width)
        && (1..=side).contains(&height)
        && (width * height * RGB) as u64 <= MAX_DECODE_ALLOC_BYTES
}

/// The strongest reduction whose result covers the model's input on both sides.
fn reduction(width: usize, height: usize, spec: ImageSpec) -> Option<ScalingFactor> {
    [
        ScalingFactor::ONE_EIGHTH,
        ScalingFactor::ONE_QUARTER,
        ScalingFactor::ONE_HALF,
    ]
    .into_iter()
    .find(|factor| {
        factor.scale(width) >= spec.width as usize && factor.scale(height) >= spec.height as usize
    })
}

/// Any decoder error or warning (a truncated file, damaged data) is `None`.
fn run(
    decoder: &mut Decompressor,
    bytes: &[u8],
    factor: ScalingFactor,
    (width, height): (usize, usize),
) -> Option<DynamicImage> {
    decoder.set_scaling_factor(factor).ok()?;
    let mut pixels = vec![0; width * height * RGB];
    let output = Image {
        pixels: pixels.as_mut_slice(),
        width,
        pitch: width * RGB,
        height,
        format: PixelFormat::RGB,
    };
    decoder.decompress(bytes, output).ok()?;
    let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8)
}

#[cfg(test)]
#[path = "scaled_jpeg_tests.rs"]
mod tests;
