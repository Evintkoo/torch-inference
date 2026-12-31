// Copyright (c) 2026 Torviello.
//! Reading a picture's size costs no more than decoding it may.
use std::io::Cursor;

use image::{GrayImage, ImageDecoder, ImageFormat};

use super::{MAX_DECODE_ALLOC_BYTES, decode_image, opened};

/// A zlib stream of `1 + 258 * repeats` zeros, 13 bits for every 258 of them.
fn zeros(repeats: u64) -> Vec<u8> {
    let (mut out, mut held, mut count) = (vec![0x78, 0x01], 0_u32, 0);
    // Huffman codes go in from their highest bit, into bytes from the lowest.
    let mut put = |code: u32, bits: u32| {
        for bit in (0..bits).rev() {
            held |= ((code >> bit) & 1) << count;
            count += 1;
            if count == 8 {
                out.push(held.to_le_bytes()[0]);
                (held, count) = (0, 0);
            }
        }
    };
    put(0b110, 3); // the last block, with the fixed codes
    put(0b0011_0000, 8); // one zero
    for _ in 0..repeats {
        put(0b1100_0101, 8); // 258 more
        put(0, 5); // of the one before
    }
    put(0, 7); // end of the block
    put(0, 7); // fills the last byte
    let length = (1 + 258 * repeats) % 65_521;
    let adler = u32::try_from(length << 16 | 1).expect("adler");
    out.extend(adler.to_be_bytes());
    out
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0_u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & 0_u32.wrapping_sub(crc & 1))
        })
    })
}

/// A 4x4 PNG whose colour profile inflates to `1 + 258 * repeats` bytes.
fn with_profile(repeats: u64) -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    GrayImage::new(4, 4)
        .write_to(&mut png, ImageFormat::Png)
        .expect("png");
    let mut png = png.into_inner();
    let mut chunk = b"iCCPp\0\0".to_vec();
    chunk.extend(zeros(repeats));
    let length = u32::try_from(chunk.len() - 4).expect("length");
    let mut bytes = length.to_be_bytes().to_vec();
    bytes.extend(&chunk);
    bytes.extend(crc(&chunk).to_be_bytes());
    // Behind the signature and the header chunk.
    png.splice(33..33, bytes);
    png
}

fn profile(png: &[u8]) -> Option<usize> {
    let mut decoder = opened(png).expect("opens");
    decoder.icc_profile().expect("profile").map(|icc| icc.len())
}

#[test]
fn a_profile_that_inflates_past_the_decode_limit_is_never_held() {
    // The instrument first: a profile within the limit is read.
    assert_eq!(profile(&with_profile(4)), Some(1033));
    let repeats = (MAX_DECODE_ALLOC_BYTES + MAX_DECODE_ALLOC_BYTES / 4) / 258;
    let bomb = with_profile(repeats);
    assert!(bomb.len() < 3 << 20, "{}", bomb.len());
    assert_eq!(profile(&bomb), None);
    // The picture itself is whole.
    assert_eq!(decode_image(&bomb).expect("decodes").width(), 4);
}
