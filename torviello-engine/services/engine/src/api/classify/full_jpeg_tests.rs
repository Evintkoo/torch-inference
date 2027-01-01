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
use crate::runtime::test_support::capture;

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

/// What cameras write wrong and Pillow reads: the same pixels, no refusal.
#[test]
fn a_harmless_flaw_is_read_as_pillow_reads_it() {
    let whole = image::open(fixture("photo.decoded.png")).expect("fixture");
    let whole = whole.to_rgb8().into_raw();
    for name in [
        "jfif_2",
        "sos_se_0",
        "stray_before_end",
        "stray_in_header",
        "trailer",
        // A colour profile in pieces that do not add up: neither side applies it.
        "icc_missing",
        "icc_number",
        "icc_twice",
    ] {
        let decoded = decode_for(&pillow(), &read(&format!("{name}.jpg")));
        let decoded = decoded.unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(decoded.to_rgb8().into_raw() == whole, "{name}");
    }
}

/// Where the first of `marker` begins.
fn marker(bytes: &[u8], marker: u8) -> usize {
    let found = bytes.windows(2).position(|pair| pair == [0xFF, marker]);
    found.expect("marker")
}

/// The refusal's answer and the one reason logged, which names nothing of the file.
fn refusal(bytes: &[u8]) -> (String, String) {
    let (decoded, events) = capture(|| decode_for(&pillow(), bytes));
    let answer = decoded.expect_err("refused").to_string();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["level"], "WARN");
    let fields = events[0]["fields"].as_object().expect("fields");
    assert_eq!(fields["event"], "jpeg_refused");
    assert_eq!(fields.len(), 3, "event, reason and message: {fields:?}");
    (
        answer,
        fields["reason"].as_str().expect("reason").to_owned(),
    )
}

#[test]
fn a_cut_off_jpeg_is_refused_and_said_to_be_cut_off() {
    let photo = read("photo.jpg");
    let flawed = read("jfif_2.jpg");
    let scan = marker(&photo, 0xDA);
    // Cut, with something after that carries an end marker: the picture data
    // still runs out.
    let half = &photo[..scan + (photo.len() - scan) / 2];
    let before_a_trailer = [half, &[0xFF, 0xD9]].concat();
    let before_another_picture = [half, &photo].concat();
    // An end marker inside a segment, as an EXIF thumbnail leaves one, is not the end.
    let mut thumbnail = photo[..2].to_vec();
    thumbnail.extend([0xFF, 0xE1, 0x00, 0x04, 0xFF, 0xD9]);
    thumbnail.extend(&photo[2..photo.len() - 2]);
    for (name, bytes) in [
        ("half", &photo[..photo.len() / 2]),
        ("no end marker", &photo[..photo.len() - 2]),
        ("half, after a harmless flaw", &flawed[..flawed.len() / 2]),
        ("an end marker within", &thumbnail),
        ("before the picture data", &photo[..scan]),
        ("within a header segment", &photo[..scan - 20]),
        ("header only", &photo[..4]),
        ("then an end marker", &before_a_trailer),
        ("then another picture", &before_another_picture),
    ] {
        let expected = (
            "This JPEG file is cut off.".to_owned(),
            "cut_off".to_owned(),
        );
        assert_eq!(refusal(bytes), expected, "{name}");
    }
    // Where the two ways differ: the engine's own decoder takes half a file.
    assert!(decode_image(&photo[..photo.len() / 2]).is_ok());
}

#[test]
fn a_damaged_or_oversized_jpeg_is_refused() {
    let photo = read("photo.jpg");
    let scan = marker(&photo, 0xDA);
    // Sixteen one bits are no Huffman code.
    let mut bad_code = photo.clone();
    let middle = scan + (photo.len() - scan) / 2;
    bad_code[middle..middle + 16].copy_from_slice(&[0xFF, 0x00].repeat(8));
    let frame = marker(&photo, 0xC0);
    let mut oversized = photo.clone();
    oversized[frame + 5..frame + 9].copy_from_slice(&[0xFD, 0xE8, 0xFD, 0xE8]);
    // A broken profile is let pass, what is wrong with the data behind it is not.
    let mut behind_a_profile = read("icc_twice.jpg");
    let scan = marker(&behind_a_profile, 0xDA);
    let middle = scan + (behind_a_profile.len() - scan) / 2;
    behind_a_profile[middle..middle + 16].copy_from_slice(&[0xFF, 0x00].repeat(8));
    for (name, bytes, reason) in [
        ("no such code", &bad_code[..], "damaged"),
        (
            "no such code behind a broken profile",
            &behind_a_profile,
            "damaged",
        ),
        ("no picture at all", &[0xFF, 0xD8, 0xFF, 0xD9], "header"),
    ] {
        let expected = ("invalid input".to_owned(), reason.to_owned());
        assert_eq!(refusal(bytes), expected, "{name}");
    }
    // A side past the limit is told the limit.
    let expected = (
        "the picture is larger than 8192 pixels on one side".to_owned(),
        "too_large".to_owned(),
    );
    assert_eq!(refusal(&oversized), expected, "65,000 pixels a side");
}

/// The largest picture the shared limits let through, in the form that needs the
/// most working memory: progressive, no colour subsampling.
#[test]
fn a_progressive_picture_at_the_size_limit_is_decoded() {
    const SIDE: usize = 8_192;
    let pixels = vec![90_u8; SIDE * SIDE * 3];
    let mut compressor = turbojpeg::Compressor::new().expect("compressor");
    compressor
        .set_subsamp(turbojpeg::Subsamp::None)
        .expect("444");
    compressor.set_progressive(true).expect("progressive");
    let jpeg = compressor
        .compress_to_vec(turbojpeg::Image {
            pixels: pixels.as_slice(),
            width: SIDE,
            pitch: SIDE * 3,
            height: SIDE,
            format: turbojpeg::PixelFormat::RGB,
        })
        .expect("jpeg");
    drop(pixels);
    let decoded = decode_for(&pillow(), &jpeg).expect("within every limit");
    assert_eq!((decoded.width(), decoded.height()), (8_192, 8_192));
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
