// Copyright (c) 2026 Torviello.
//! An incompressible PNG for payload-copy accounting.

use image::{DynamicImage, ImageFormat, RgbImage};

use crate::fixtures_encode::encode;

/// Incompressible pixels (deterministic xorshift): a PNG whose size is close to
/// `width * height * 3`, for payload-copy accounting.
#[must_use]
pub fn noise_png(width: u32, height: u32) -> Vec<u8> {
    let mut state: u32 = 0x9E37_79B9;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        u8::try_from(state & 0xFF).unwrap_or(0)
    };
    encode(
        &DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, |_, _| {
            image::Rgb([next(), next(), next()])
        })),
        ImageFormat::Png,
    )
}
