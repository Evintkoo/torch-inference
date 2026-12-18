// Copyright (c) 2026 Torviello.
//! PNG/JPEG encoding shared by the fixture generators.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat};

pub fn encode(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).expect("encode");
    bytes.into_inner()
}
