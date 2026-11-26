// Copyright (c) 2026 Torviello.
//! Deterministic fixture media shared by the performance tests. Every pixel and
//! sample is a pure function of its coordinates, so counts and golden outputs
//! are reproducible on any host.
#![allow(dead_code)]

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, RgbImage};

/// Smooth gradient with a diagonal stripe; compresses well and has structure.
#[must_use]
pub fn gradient_rgb(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        let stripe = if (x + y) % 17 < 3 { 90 } else { 0 };
        image::Rgb([
            u8::try_from((x * 255 / width.max(1)).min(255)).unwrap_or(255),
            u8::try_from((y * 255 / height.max(1)).min(255)).unwrap_or(255),
            u8::try_from(((x * 7 + y * 13) % 256 + stripe).min(255)).unwrap_or(255),
        ])
    })
}

fn encode(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).expect("encode");
    bytes.into_inner()
}

#[must_use]
pub fn png(width: u32, height: u32) -> Vec<u8> {
    encode(
        &DynamicImage::ImageRgb8(gradient_rgb(width, height)),
        ImageFormat::Png,
    )
}

#[must_use]
pub fn jpeg(width: u32, height: u32) -> Vec<u8> {
    encode(
        &DynamicImage::ImageRgb8(gradient_rgb(width, height)),
        ImageFormat::Jpeg,
    )
}

#[must_use]
pub fn gray_png(width: u32, height: u32) -> Vec<u8> {
    encode(
        &DynamicImage::ImageLuma8(DynamicImage::ImageRgb8(gradient_rgb(width, height)).to_luma8()),
        ImageFormat::Png,
    )
}

#[must_use]
pub fn rgba_png(width: u32, height: u32) -> Vec<u8> {
    encode(
        &DynamicImage::ImageRgba8(DynamicImage::ImageRgb8(gradient_rgb(width, height)).to_rgba8()),
        ImageFormat::Png,
    )
}

/// Decoded images covering the source layouts the preprocessing must handle.
#[must_use]
pub fn decoded_corpus() -> Vec<DynamicImage> {
    [
        png(64, 48),
        jpeg(96, 96),
        gray_png(40, 40),
        rgba_png(33, 21),
        png(32, 32),
    ]
    .iter()
    .map(|bytes| image::load_from_memory(bytes).expect("decode fixture"))
    .collect()
}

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
