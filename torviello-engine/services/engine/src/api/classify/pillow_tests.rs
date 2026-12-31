// Copyright (c) 2026 Torviello.
//! T-PIL-1: byte for byte what Pillow 13.0.0 answers. The files and the script
//! that writes them are in `tests/fixtures/pillow`.
use std::path::PathBuf;

use image::{DynamicImage, ImageBuffer, Pixel};

use super::{luma, resize};
use crate::api::classify::prep::ResizeFilter;

const NAMES: [&str; 13] = [
    "down", "up", "portrait", "level", "tipped", "edges", "grey", "grey_up", "column", "row",
    "tall", "wide", "crop",
];

pub(in crate::api::classify) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pillow")
        .join(name)
}

fn open(name: &str) -> DynamicImage {
    image::open(fixture(name)).expect("fixture")
}

fn differing<P: Pixel<Subpixel = u8> + 'static>(
    source: &ImageBuffer<P, Vec<u8>>,
    expected: &ImageBuffer<P, Vec<u8>>,
    filter: ResizeFilter,
) -> usize {
    let got = resize(source, expected.width(), expected.height(), filter);
    assert_eq!(got.dimensions(), expected.dimensions());
    got.as_raw()
        .iter()
        .zip(expected.as_raw())
        .filter(|(a, b)| a != b)
        .count()
}

#[test]
fn a_resize_gives_the_bytes_pillow_gives() {
    let mut wrong = Vec::new();
    for name in NAMES {
        let source = open(&format!("{name}.png"));
        for (filter_name, filter) in [
            ("bilinear", ResizeFilter::Triangle),
            ("bicubic", ResizeFilter::Bicubic),
        ] {
            let expected = open(&format!("{name}.{filter_name}.png"));
            let bytes = match (&source, &expected) {
                (DynamicImage::ImageLuma8(s), DynamicImage::ImageLuma8(e)) => {
                    differing(s, e, filter)
                }
                (DynamicImage::ImageRgb8(s), DynamicImage::ImageRgb8(e)) => differing(s, e, filter),
                _ => panic!("{name}: unexpected kind of picture"),
            };
            if bytes > 0 {
                wrong.push(format!("{name} {filter_name}: {bytes} bytes"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_colour_picture_turns_grey_as_pillow_turns_it() {
    let got = luma(&open("luma.png"));
    assert_eq!(got.as_raw(), open("luma.grey.png").as_bytes());
}
