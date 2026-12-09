// Copyright (c) 2026 Torviello.
//! Multipart, streamed POST and WAV builders for the media routes.

use axum::body::Body;
use axum::http::Request;

use crate::engine_classify::BOUNDARY;

pub const DETECTOR: &str = "engine-demo-detector";

pub const RECOGNIZER: &str = "engine-demo-stt";

pub const AFFINE: &str = "engine-demo-affine";

/// Multipart body with one file part named `field` plus plain text fields.
#[must_use]
pub fn multipart(field: &str, content_type: &str, file: &[u8], fields: &[(&str, &str)]) -> Vec<u8> {
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"f\"\r\nContent-Type: {content_type}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(file);
    body.extend_from_slice(b"\r\n");
    for (name, value) in fields {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// Frame size [`post`] delivers a body in. A server reads a body off the
/// socket in frames of about this size, never as one multi-megabyte buffer.
pub const FRAME_BYTES: usize = 64 * 1024;

/// A POST of `body` to `path` with `content_type`, streamed in
/// [`FRAME_BYTES`] frames as a socket would deliver it.
#[must_use]
pub fn post(path: &str, content_type: &str, body: &[u8]) -> Request<Body> {
    let frames: Vec<Result<axum::body::Bytes, std::convert::Infallible>> = body
        .chunks(FRAME_BYTES)
        .map(|frame| Ok(axum::body::Bytes::copy_from_slice(frame)))
        .collect();
    Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", content_type)
        .header("content-length", body.len())
        .body(Body::from_stream(futures_util::stream::iter(frames)))
        .expect("request")
}

/// The multipart content type matching [`multipart`] and [`classify_body`].
#[must_use]
pub fn multipart_type() -> String {
    format!("multipart/form-data; boundary={BOUNDARY}")
}

/// A mono 16-bit PCM WAV of `seconds` of a sine at `rate`.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub fn wav(rate: u32, seconds: u32) -> Vec<u8> {
    let frames = (rate * seconds) as usize;
    let mut data = Vec::with_capacity(frames * 2);
    for index in 0..frames {
        let value = ((index as f32 / 20.0).sin() * 8_000.0) as i16;
        data.extend_from_slice(&value.to_le_bytes());
    }
    let size = u32::try_from(data.len()).expect("wav size");
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(36 + size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&data);
    out
}
