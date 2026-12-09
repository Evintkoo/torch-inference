// Copyright (c) 2026 Torviello.
//! Classify request builders for the bundled classifier.

pub const CLASSIFIER: &str = "engine-demo-torchscript";

pub const BOUNDARY: &str = "torviello-perf-test";

/// Multipart body with `images` parts and the classifier model id.
#[must_use]
pub fn classify_body(images: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    for (index, image) in images.iter().enumerate() {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"images\"; filename=\"i{index}.png\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(image);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\n{CLASSIFIER}\r\n--{BOUNDARY}--\r\n"
        )
        .as_bytes(),
    );
    body
}
