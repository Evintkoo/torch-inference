// Copyright (c) 2026 Torviello.
//! T-IMG-1 to 3: the default keeps every bit, the crop, and the mean and deviation.
use std::borrow::Cow;
use std::io::Cursor;

use axum::body::Bytes;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

use super::{AS_TODAY, ImagePrep, Resample, ResizeFilter};
use crate::api::classify::pillow::tests::fixture;
use crate::api::classify::prepared::prepare_timed;
use crate::error::AppError;
use crate::runtime::ImageSpec;
use crate::runtime::layout::InputLayout;

const SPEC: ImageSpec = ImageSpec {
    channels: 3,
    height: 224,
    width: 224,
};

/// No two neighbouring columns or rows agree, so a shifted crop cannot pass.
fn picture(width: u32, height: u32) -> RgbImage {
    let byte = |value: u32| u8::try_from(value % 251).expect("byte");
    RgbImage::from_fn(width, height, |x, y| {
        Rgb([byte(x * 7), byte(y * 11), byte(x * 3 + y * 5)])
    })
}

fn png(image: RgbImage) -> Bytes {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::from(image)
        .write_to(&mut out, ImageFormat::Png)
        .expect("png");
    Bytes::from(out.into_inner())
}

fn prepared(prep: &ImagePrep, layout: InputLayout, image: &Bytes) -> Vec<f32> {
    prepare_timed(SPEC, layout, false, prep, std::slice::from_ref(image))
        .expect("prepare")
        .0
        .data
}

/// The floats of a 224x224 picture scaled to 0..1, written the plain way.
fn scaled(image: &RgbImage, layout: InputLayout) -> Vec<u32> {
    assert_eq!(image.dimensions(), (224, 224));
    let value = |byte: u8| (f32::from(byte) / 255.0).to_bits();
    match layout {
        InputLayout::Nchw => (0..3)
            .flat_map(|channel| image.pixels().map(move |p| value(p[channel])))
            .collect(),
        InputLayout::ChannelsLast => image.as_raw().iter().map(|&b| value(b)).collect(),
    }
}

fn bits(data: &[f32]) -> Vec<u32> {
    data.iter().map(|value| value.to_bits()).collect()
}

fn resize(shorter: u32, filter: ResizeFilter) -> ImagePrep {
    ImagePrep {
        resize_shorter: shorter,
        filter,
        ..ImagePrep::default()
    }
}

#[test]
fn the_default_preparation_keeps_every_bit() {
    assert_eq!(AS_TODAY, ImagePrep::default());
    let source = picture(400, 300);
    let today = imageops::resize(&source, 224, 224, FilterType::Triangle);
    let image = png(source.clone());
    for layout in [InputLayout::Nchw, InputLayout::ChannelsLast] {
        assert_eq!(
            bits(&prepared(&AS_TODAY, layout, &image)),
            scaled(&today, layout)
        );
    }
    let source = DynamicImage::from(source);
    assert!(matches!(
        AS_TODAY.frame(&source, SPEC),
        Ok(Cow::Borrowed(same)) if std::ptr::eq(same, &raw const source)
    ));
}

#[test]
fn the_shorter_side_is_resized_then_the_centre_is_cropped() {
    for (shorter, filter, kind) in [
        (256, ResizeFilter::Triangle, FilterType::Triangle),
        (256, ResizeFilter::Bicubic, FilterType::CatmullRom),
    ] {
        for ((width, height), (to_width, to_height), (x, y)) in [
            ((400, 300), (341, 256), (58, 16)),
            ((300, 400), (256, 341), (16, 58)),
        ] {
            let source = picture(width, height);
            let resized = imageops::resize(&source, to_width, to_height, kind);
            let expected = imageops::crop_imm(&resized, x, y, 224, 224).to_image();
            let prep = resize(shorter, filter);
            assert_eq!(
                bits(&prepared(&prep, InputLayout::Nchw, &png(source))),
                scaled(&expected, InputLayout::Nchw),
                "{width}x{height} {filter:?}"
            );
        }
    }
}

#[test]
fn bicubic_also_applies_when_the_picture_is_stretched() {
    let source = picture(400, 300);
    let expected = imageops::resize(&source, 224, 224, FilterType::CatmullRom);
    let prep = resize(0, ResizeFilter::Bicubic);
    assert_eq!(
        bits(&prepared(&prep, InputLayout::Nchw, &png(source))),
        scaled(&expected, InputLayout::Nchw)
    );
}

#[test]
fn mean_and_deviation_are_applied_per_channel() {
    let white = png(RgbImage::from_pixel(8, 8, Rgb([255, 255, 255])));
    let prep = ImagePrep {
        mean: vec![0.485, 0.456, 0.406],
        std: vec![0.229, 0.224, 0.225],
        ..ImagePrep::default()
    };
    let expected = [2.2489_f32, 2.4286, 2.64];
    let near = |value: f32, channel: usize| (value - expected[channel]).abs() < 1e-4;
    let planes = prepared(&prep, InputLayout::Nchw, &white);
    for (channel, plane) in planes.as_chunks::<{ 224 * 224 }>().0.iter().enumerate() {
        assert!(plane.iter().all(|&v| near(v, channel)), "channel {channel}");
    }
    let pixels = prepared(&prep, InputLayout::ChannelsLast, &white);
    assert_eq!(pixels.len(), planes.len());
    for pixel in pixels.as_chunks::<3>().0 {
        assert!(
            pixel.iter().enumerate().all(|(c, &v)| near(v, c)),
            "{pixel:?}"
        );
    }
}

#[test]
fn grey_and_alpha_models_are_framed_in_their_own_channels() {
    let colour = DynamicImage::from(picture(400, 300));
    let alpha = DynamicImage::from(RgbaImage::from_fn(400, 300, |x, y| {
        let byte = |value: u32| u8::try_from(value % 251).expect("byte");
        Rgba([byte(x * 7), byte(y * 11), byte(x + y), byte(x * 13 + y)])
    }));
    let grey = DynamicImage::from(colour.to_luma8());
    let prep = resize(256, ResizeFilter::Triangle);
    for (channels, source) in [(1, &grey), (1, &colour), (4, &alpha), (4, &colour)] {
        let spec = ImageSpec { channels, ..SPEC };
        let framed = prep.frame(source, spec).expect("frame");
        let same = if channels == 1 {
            DynamicImage::from(source.to_luma8())
        } else {
            DynamicImage::from(source.to_rgba8())
        };
        let resized = same.resize_exact(341, 256, FilterType::Triangle);
        let expected = resized.crop_imm(58, 16, 224, 224);
        assert_eq!(framed.color(), expected.color(), "{channels}");
        assert_eq!(framed.as_bytes(), expected.as_bytes(), "{channels}");
    }
}

/// A sliver would grow to millions of pixels on its long side.
#[test]
fn a_picture_that_would_grow_past_the_decode_limit_is_refused() {
    let sliver = png(RgbImage::new(8_000, 1));
    let prep = resize(256, ResizeFilter::Triangle);
    assert!(matches!(
        prepare_timed(SPEC, InputLayout::Nchw, false, &prep, &[sliver]),
        Err(AppError::InvalidInput)
    ));
}

/// A model that asks for Pillow gets Pillow's pixels, stretched or cropped.
#[test]
fn a_pillow_model_is_framed_with_pillows_arithmetic() {
    let open = |name: &str| image::open(fixture(name)).expect("fixture");
    let framed = |prep: &ImagePrep, source: &str, channels, width, height| {
        let spec = ImageSpec {
            channels,
            height,
            width,
        };
        let source = open(source);
        prep.frame(&source, spec).expect("frame").into_owned()
    };
    let pillow = |shorter, filter| ImagePrep {
        resample: Some(Resample::Pillow),
        ..resize(shorter, filter)
    };
    // Bilinear and stretched, where the engine's own preparation does nothing here.
    let stretched = framed(&pillow(0, ResizeFilter::Triangle), "up.png", 3, 40, 31);
    assert_eq!(stretched.as_bytes(), open("up.bilinear.png").as_bytes());
    // 40x29 to 33x24, then 20x20 from 6 across (13 / 2, rounded down) and 2 down.
    let cropped = framed(&pillow(24, ResizeFilter::Bicubic), "crop.png", 3, 20, 20);
    let expected = open("crop.bicubic.png").crop_imm(6, 2, 20, 20);
    assert_eq!(cropped.as_bytes(), expected.as_bytes());
    // One channel from a colour picture: Pillow's grey, then Pillow's resize.
    let grey = framed(&pillow(0, ResizeFilter::Triangle), "luma.png", 1, 11, 9);
    assert_eq!(grey.as_bytes(), open("luma.small.png").as_bytes());
}

/// Whatever kind of picture comes, the model gets its own channels.
#[test]
fn every_kind_of_picture_is_framed_in_the_channels_of_the_model() {
    let grey = DynamicImage::ImageLuma8(image::GrayImage::new(40, 30));
    let alpha = DynamicImage::ImageRgba8(RgbaImage::new(40, 30));
    let pillow = ImagePrep {
        resample: Some(Resample::Pillow),
        ..ImagePrep::default()
    };
    let cropped = ImagePrep {
        resize_shorter: 20,
        ..ImagePrep::default()
    };
    let spec = |channels| ImageSpec {
        channels,
        height: 16,
        width: 16,
    };
    for (prep, image, channels) in [
        (&pillow, &grey, 1),
        (&pillow, &alpha, 4),
        (&cropped, &alpha, 3),
    ] {
        let framed = prep.frame(image, spec(channels)).expect("framed");
        assert_eq!((framed.width(), framed.height()), (16, 16));
        assert_eq!(u32::from(framed.color().channel_count()), channels);
    }
    let refused = cropped.frame(&grey, spec(2)).map(|_| ());
    assert!(matches!(refused, Err(AppError::BackendUnavailable)));
}
