// Copyright (c) 2026 Torviello.
//! T-PIL-2: a JPEG read for a model that asks for Pillow gives Pillow's bytes,
//! and what that path does with files that are not ordinary.
use axum::body::Bytes;

use super::pillow::tests::fixture;
use super::prep::{AS_TODAY, ImagePrep, Resample};
use super::prepared::prepare_timed;
use super::{decode_for, decode_image, normalize_as};
use crate::error::AppError;
use crate::runtime::ImageSpec;
use crate::runtime::layout::InputLayout;

const SPEC: ImageSpec = ImageSpec {
    channels: 3,
    height: 32,
    width: 32,
};

fn pillow() -> ImagePrep {
    ImagePrep {
        resample: Some(Resample::Pillow),
        ..ImagePrep::default()
    }
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(fixture(name)).expect("fixture")
}

fn pixels(prep: &ImagePrep, bytes: &[u8]) -> Vec<u8> {
    let image = decode_for(prep, bytes).expect("decodes");
    image.to_rgb8().into_raw()
}

#[test]
fn a_jpeg_decodes_to_the_bytes_pillow_decodes() {
    // The last one is tagged to be shown turned: neither side turns it.
    for name in ["photo", "progressive", "grey_photo", "rotated"] {
        let jpeg = read(&format!("{name}.jpg"));
        let expected = image::open(fixture(&format!("{name}.decoded.png"))).expect("fixture");
        assert_eq!((expected.width(), expected.height()), (64, 48), "{name}");
        assert!(
            pixels(&pillow(), &jpeg) == expected.to_rgb8().into_raw(),
            "{name}"
        );
    }
    let photo = read("photo.jpg");
    assert!(
        pixels(&AS_TODAY, &photo) != pixels(&pillow(), &photo),
        "the engine's own decoder reads it another way"
    );
}

#[test]
fn other_files_are_read_as_ever() {
    for name in ["cmyk.jpg", "luma.png"] {
        let bytes = read(name);
        assert!(
            pixels(&pillow(), &bytes) == pixels(&AS_TODAY, &bytes),
            "{name}"
        );
    }
    assert!(matches!(
        decode_for(&pillow(), b"not an image"),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_damaged_or_oversized_jpeg_is_refused() {
    let photo = read("photo.jpg");
    let cut = &photo[..photo.len() / 2];
    let header_only = &photo[..4];
    let frame = photo
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .expect("frame header");
    let mut oversized = photo.clone();
    oversized[frame + 5..frame + 9].copy_from_slice(&[0xFD, 0xE8, 0xFD, 0xE8]);
    for (name, bytes) in [
        ("cut in half", cut),
        ("header only", header_only),
        ("65,000 pixels a side", &oversized),
    ] {
        assert!(
            matches!(decode_for(&pillow(), bytes), Err(AppError::InvalidInput)),
            "{name}"
        );
    }
    // Where the two ways differ: the engine's own decoder takes half a file.
    assert!(decode_image(cut).is_ok());
}

/// Classify: the full picture through libjpeg-turbo, never a reduced one.
#[test]
fn a_pillow_model_is_never_given_a_reduced_picture() {
    let image = [Bytes::from(read("photo.jpg"))];
    let small = ImageSpec {
        height: 8,
        width: 8,
        ..SPEC
    };
    let (prepared, times) =
        prepare_timed(small, InputLayout::Nchw, true, &pillow(), &image).expect("prepare");
    assert_eq!(times.scaled, 0);
    let decoded = image::open(fixture("photo.decoded.png")).expect("fixture");
    let expected = normalize_as(&decoded, small, &pillow()).expect("expected");
    let bits = |data: &[f32]| data.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&prepared.data), bits(&expected));
}
