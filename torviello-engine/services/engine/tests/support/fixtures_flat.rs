// Copyright (c) 2026 Torviello.
//! A flat-colour PNG: tiny on the wire, long to decode.

use image::{DynamicImage, ImageFormat, RgbImage};

use crate::fixtures_encode::encode;

/// One flat colour: a few hundred bytes on the wire, `width * height * 3`
/// bytes of real decode work. Lets a small request carry a long CPU job.
#[must_use]
pub fn flat_png(width: u32, height: u32) -> Vec<u8> {
    encode(
        &DynamicImage::ImageRgb8(RgbImage::from_pixel(
            width,
            height,
            image::Rgb([200, 30, 30]),
        )),
        ImageFormat::Png,
    )
}
