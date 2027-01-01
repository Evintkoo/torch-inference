// Copyright (c) 2026 Torviello.
//! T-JPG-1, 4, 5: the size choice, the limits before decoding, and damaged files.
//! T-IMG-4: the size choice when the shorter side is resized before the crop.
use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

use super::decode;
use crate::api::classify::prep::{AS_TODAY, ImagePrep};
use crate::api::classify::{decode_image, normalize};
use crate::error::AppError;
use crate::runtime::ImageSpec;

const SPEC: ImageSpec = ImageSpec {
    channels: 3,
    height: 224,
    width: 224,
};

/// A smooth picture, so a reduced decode and a full one agree closely.
fn picture(width: u32, height: u32) -> RgbImage {
    let ramp = |value: u32, of: u32| u8::try_from(value * 255 / of).expect("byte");
    RgbImage::from_fn(width, height, |x, y| {
        Rgb([ramp(x, width), ramp(y, height), ramp(x + y, width + height)])
    })
}

fn encode(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, format).expect("encode");
    out.into_inner()
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    encode(&picture(width, height).into(), ImageFormat::Jpeg)
}

fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    decode(bytes, SPEC).map(|image| {
        let image = image.expect("decodes");
        (image.width(), image.height())
    })
}

/// Overwrite the height and width the frame header declares.
fn declare(mut bytes: Vec<u8>, side: u16) -> Vec<u8> {
    let frame = bytes
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .expect("baseline frame header");
    let [high, low] = side.to_be_bytes();
    bytes[frame + 5..frame + 9].copy_from_slice(&[high, low, high, low]);
    bytes
}

#[test]
fn the_smallest_size_that_covers_the_input_is_chosen() {
    for ((width, height), expected) in [
        ((1024, 1024), Some((256, 256))),
        ((1820, 1024), Some((455, 256))),
        ((1792, 1792), Some((224, 224))),
        ((1784, 1784), Some((446, 446))),
        ((448, 448), Some((224, 224))),
        // One short side is enough to forbid a reduction.
        ((2000, 300), None),
        ((300, 300), None),
        ((100, 100), None),
    ] {
        assert_eq!(size(&jpeg(width, height)), expected, "{width}x{height}");
    }
}

#[test]
fn a_reduced_decode_gives_nearly_the_same_model_input() {
    let bytes = jpeg(1024, 1024);
    let reduced = decode(&bytes, SPEC).expect("taken").expect("decodes");
    let reduced = normalize(&reduced, SPEC).expect("reduced");
    let full = normalize(&decode_image(&bytes).expect("full"), SPEC).expect("full");
    assert_eq!(reduced.len(), full.len());
    let worst = reduced
        .iter()
        .zip(&full)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(worst < 0.03, "{worst}");
}

#[test]
fn a_grey_jpeg_is_taken_and_stays_grey() {
    let grey = DynamicImage::from(picture(512, 512)).into_luma8();
    let bytes = encode(&grey.into(), ImageFormat::Jpeg);
    let image = decode(&bytes, SPEC).expect("taken").expect("decodes");
    assert!(
        image
            .to_rgb8()
            .pixels()
            .all(|Rgb([r, g, b])| r == g && g == b)
    );
}

#[test]
fn other_formats_and_cmyk_go_to_the_regular_decoder() {
    assert!(decode(&encode(&picture(512, 512).into(), ImageFormat::Png), SPEC).is_none());
    assert!(decode(b"", SPEC).is_none());
    let pixels = vec![90_u8; 512 * 512 * 4];
    let image = turbojpeg::Image {
        pixels: pixels.as_slice(),
        width: 512,
        pitch: 512 * 4,
        height: 512,
        format: turbojpeg::PixelFormat::CMYK,
    };
    let cmyk = turbojpeg::compress(image, 90, turbojpeg::Subsamp::None).expect("cmyk");
    assert!(decode(&cmyk, SPEC).is_none());
}

#[test]
fn an_oversized_header_is_refused_before_decoding() {
    let real = jpeg(512, 512);
    // 65,000 breaks the side limit.
    let forged = declare(real.clone(), 65_000);
    let answer = decode(&forged, SPEC);
    assert!(
        matches!(&answer, Some(Err(AppError::Refused(why))) if why.contains("8192 pixels")),
        "{:?}",
        answer.map(|answer| answer.map(|_| ()))
    );
    assert!(decode_image(&forged).is_err(), "as the regular decoder");
    assert!(super::within_limits(8_192, 8_192));
    assert!(!super::within_limits(8_193, 1));
    assert!(!super::within_limits(1, 0));
}

#[test]
fn a_damaged_jpeg_is_invalid() {
    let real = jpeg(1024, 1024);
    let half = &real[..real.len() / 2];
    let only_magic = &real[..4];
    let larger_than_its_data = declare(jpeg(512, 512), 1024);
    for (name, bytes) in [
        ("cut in half", half),
        ("header only", only_magic),
        ("claims more rows than it holds", &larger_than_its_data),
    ] {
        assert!(
            matches!(decode(bytes, SPEC), Some(Err(AppError::InvalidInput))),
            "{name}"
        );
    }
}

/// T-JPG-3: off, the prepared floats are the regular decoder's bit for bit; on, only the
/// large JPEG takes the new path and a mixed request keeps its order.
#[test]
fn the_key_decides_and_off_keeps_every_bit() {
    use crate::api::classify::prepared::{prepare_timed, prepare_with};
    use crate::runtime::layout::InputLayout;
    use axum::body::Bytes;
    let png = encode(&picture(300, 260).into(), ImageFormat::Png);
    let images = [Bytes::from(jpeg(1024, 1024)), Bytes::from(png)];
    let bits = |data: &[f32]| data.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    let today = prepare_with(SPEC, &images).expect("today");
    let run = |on| prepare_timed(SPEC, InputLayout::Nchw, on, &AS_TODAY, &images).expect("prepare");
    let (off, times) = run(false);
    assert_eq!((times.scaled, off.rows), (0, 2));
    assert_eq!(bits(&off.data), bits(&today.data));
    let (on, times) = run(true);
    assert_eq!((times.scaled, on.shape), (1, today.shape));
    let half = today.data.len() / 2;
    assert_ne!(bits(&on.data[..half]), bits(&today.data[..half]));
    assert_eq!(bits(&on.data[half..]), bits(&today.data[half..]));
}

#[test]
fn a_reduced_jpeg_still_covers_the_resize() {
    use crate::api::classify::prepared::prepare_timed;
    use crate::runtime::layout::InputLayout;
    use axum::body::Bytes;
    let images = [Bytes::from(jpeg(1024, 1024))];
    // A quarter is 256 and a half is 512: 600 rows are only in the full picture.
    for (resize_shorter, reduced) in [(0, 1), (256, 1), (512, 1), (600, 0)] {
        let prep = ImagePrep {
            resize_shorter,
            ..ImagePrep::default()
        };
        let (_, times) =
            prepare_timed(SPEC, InputLayout::Nchw, true, &prep, &images).expect("prepare");
        assert_eq!(times.scaled, reduced, "{resize_shorter}");
    }
}

/// The setting travels from the configuration to every model reference.
#[tokio::test]
async fn a_model_reference_carries_the_configured_setting() {
    use crate::runtime::REFERENCE_FORMAT;
    use crate::runtime::test_support::{LINEAR_BODY, manager, record};
    for on in [false, true] {
        let model = record("m", REFERENCE_FORMAT, "classification", &["a", "b"]);
        let (manager, _store) = manager(vec![(model, LINEAR_BODY.as_bytes().to_vec())], |config| {
            config.inference_scaled_jpeg = on;
        });
        manager.load("m").await.expect("load");
        assert_eq!(manager.acquire("m").expect("guard").scaled_jpeg(), on);
    }
}
