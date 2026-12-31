// Copyright (c) 2026 Torviello.
//! JPEGs opened with libjpeg-turbo: large ones at a reduced size (ticket 0087,
//! iteration 6), and whole ones for a model that asks to be prepared as Pillow does.
//!
//! JPEG can be decoded straight to 1/2, 1/4 or 1/8 of its size, which skips most of the
//! work when the model's input is much smaller than the photo. The pixels differ slightly
//! from a full decode, so this is opt-in (`inference_scaled_jpeg`). The library is C code
//! reading untrusted bytes: it decodes pixels only after their declared size passed the
//! shared limits, and with its own memory and scan limits set.
//!
//! A reduced decode takes every warning of the library for damage. A whole one has to
//! read what Pillow reads, so it lets the [`harmless`] warnings pass, asks for the end
//! marker itself, and logs why it refused a file.
use image::{DynamicImage, RgbImage};
use turbojpeg::{Colorspace, DecompressHeader, Decompressor, Image, PixelFormat, ScalingFactor};

use super::{MAX_DECODE_ALLOC_BYTES, MAX_DECODE_DIMENSION, past_the_side_limit};
use crate::error::{AppError, AppResult};
use crate::runtime::ImageSpec;

const RGB: usize = 3;
/// What the library may hold while it works. The largest picture the shared limits
/// let through, 8,192 a side, progressive and without colour subsampling, keeps
/// 2 bytes for each of its 201 million values, 384 MiB, beside the row buffers.
const MAX_WORKING_BYTES: usize = 512 * 1024 * 1024;
/// A progressive file may repeat scans to burn CPU; real encoders write about ten.
const MAX_SCANS: u32 = 100;
const JPEG_MAGIC: [u8; 3] = [0xFF, 0xD8, 0xFF];
/// What the library says when the picture data runs out before the picture does.
const DATA_ENDS_EARLY: &str = "Corrupt JPEG data: premature end of data segment";

/// Decode `bytes` at the smallest size that still covers `spec`. `None` hands the image to
/// the regular decoder: not a JPEG, a colour space this path does not take, or no smaller
/// size covers the input.
pub(super) fn decode(bytes: &[u8], spec: ImageSpec) -> Option<AppResult<DynamicImage>> {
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
        return Some(Err(over_the_limits(&header, AppError::InvalidInput)));
    }
    if left_to_the_regular_decoder(&header) {
        return None;
    }
    let factor = reduction(header.width, header.height, spec)?;
    let size = (factor.scale(header.width), factor.scale(header.height));
    Some(run(&mut decoder, bytes, factor, size).ok_or(AppError::InvalidInput))
}

/// Decode a JPEG at its full size, with the pixels Pillow gets from the same
/// library. `None` hands the image to the regular decoder: not a JPEG, or a
/// colour space this path does not take.
pub(super) fn decode_full(bytes: &[u8]) -> Option<AppResult<DynamicImage>> {
    if !bytes.starts_with(&JPEG_MAGIC) {
        return None;
    }
    let Ok(mut decoder) = limited_decoder() else {
        return Some(Err(AppError::Internal));
    };
    decoder.set_accept_warnings(true);
    let Ok(header) = decoder.read_header(bytes) else {
        let early = !reaches_the_end_marker(bytes);
        return Some(Err(refused(if early { "cut_off" } else { "header" })));
    };
    if !decoder.warning().is_none_or(harmless) {
        return Some(Err(refused("damaged")));
    }
    if !within_limits(header.width, header.height) {
        return Some(Err(over_the_limits(&header, refused("too_large"))));
    }
    if left_to_the_regular_decoder(&header) {
        return None;
    }
    // The library tells only its first warning: a harmless one would hide that
    // the file ends early.
    if !reaches_the_end_marker(bytes) {
        return Some(Err(refused("cut_off")));
    }
    let size = (header.width, header.height);
    let image = run(&mut decoder, bytes, ScalingFactor::ONE, size);
    Some(match (image, decoder.warning()) {
        // An end marker may follow, a trailer's or the next picture's.
        (_, Some(DATA_ENDS_EARLY)) => Err(refused("cut_off")),
        (Some(image), warning) if warning.is_none_or(harmless) => Ok(image),
        _ => Err(refused("damaged")),
    })
}

/// Flaws cameras write into files whose pixels are whole: stray bytes before a
/// marker, a scan header that names no last coefficient, a newer JFIF version,
/// a colour profile whose pieces do not add up (none is applied).
fn harmless(warning: &str) -> bool {
    (warning.starts_with("Corrupt JPEG data: ")
        && warning.contains(" extraneous bytes before marker "))
        || warning == "Invalid SOS parameters for sequential JPEG"
        || warning == "Corrupt JPEG data: bad ICC marker"
        || warning.starts_with("Warning: unknown JFIF revision number ")
}

/// Whether the file's markers, walked segment by segment, lead to the end of the
/// image. One inside a segment, as a thumbnail has, does not count, and nothing
/// after the first is looked at.
fn reaches_the_end_marker(bytes: &[u8]) -> bool {
    let mut at = JPEG_MAGIC.len() - 1;
    while let Some(&[first, code]) = bytes.get(at..at + 2) {
        at += match (first, code) {
            (0xFF, 0xD9) => return true,
            // Another picture begins and this one has not ended.
            (0xFF, 0xD8) => return false,
            // Entropy data, a stuffed or fill byte, or stray bytes.
            (0xFF, 0x00 | 0xFF) => 1,
            // Markers that stand alone.
            (0xFF, 0x01 | 0xD0..=0xD7) => 2,
            (0xFF, _) => match bytes.get(at + 2..at + 4) {
                Some(&[high, low]) => 2 + usize::from(u16::from_be_bytes([high, low])),
                _ => return false,
            },
            _ => 1,
        };
    }
    false
}

/// The answer and the log for a file that is not read; `reason` is a fixed name.
fn refused(reason: &'static str) -> AppError {
    tracing::warn!(event = "jpeg_refused", reason, "a JPEG was refused");
    if reason == "cut_off" {
        AppError::Refused("This JPEG file is cut off.".to_owned())
    } else {
        AppError::InvalidInput
    }
}

fn left_to_the_regular_decoder(header: &DecompressHeader) -> bool {
    header.is_lossless || matches!(header.colorspace, Colorspace::CMYK | Colorspace::YCCK)
}

fn limited_decoder() -> turbojpeg::Result<Decompressor> {
    let mut decoder = Decompressor::new()?;
    decoder.set_max_memory(Some(MAX_WORKING_BYTES))?;
    decoder.set_scan_limit(MAX_SCANS)?;
    Ok(decoder)
}

/// What a picture over the limits is told: the side limit when a side is past it.
fn over_the_limits(header: &DecompressHeader, otherwise: AppError) -> AppError {
    if header.width.max(header.height) > MAX_DECODE_DIMENSION as usize {
        past_the_side_limit()
    } else {
        otherwise
    }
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
