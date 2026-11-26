// Copyright (c) 2026 Torviello.
//! A real engine router with the bundled models, plus request builders.
#![allow(dead_code)]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, AuthMode, Config};

pub const CLASSIFIER: &str = "engine-demo-torchscript";
pub const BOUNDARY: &str = "torviello-perf-test";

#[must_use]
pub fn config() -> Config {
    Config {
        host: "127.0.0.1".to_owned(),
        port: 8000,
        auth_enabled: false,
        auth_mode: AuthMode::Local,
        oidc_issuer: String::new(),
        oidc_audience: String::new(),
        oidc_jwks_url: String::new(),
        oidc_clock_skew_seconds: 60,
        max_body_bytes: 64 * 1024 * 1024,
        max_batch_size: 8,
        timeout_ms: 30_000,
        retention_max_age_days: 7,
        max_queue_depth: 32,
        inference_permits: 4,
        inference_intra_threads: 0,
        model_registry: "../../config/model-registry.toml".to_owned(),
        database_url: "sqlite://data/engine.db".to_owned(),
        model_root: "../../models".to_owned(),
        max_model_bytes: 1_073_741_824,
        max_loaded_models: 2,
        download_concurrency: 2,
        download_timeout_ms: 300_000,
        model_source_allowlist: vec!["models.torviello.local".to_owned()],
        max_frame_bytes: 262_144,
        shutdown_timeout_ms: 15_000,
        max_size_bytes: 104_857_600,
        rate_limit_per_minute: 100_000,
        decompression_max_expansion_bytes: 4_194_304,
        tls_min_version: "1.3".to_owned(),
        cors_allowed_origin: "https://console.torviello.local".to_owned(),
        accelerator_fallback: "cpu".to_owned(),
        accelerators: Accelerators::default(),
        access_control: AccessControl::default(),
    }
}

/// The real router built from [`config`].
pub fn app() -> Router {
    router(&build_state(config()).expect("state"))
}

pub async fn load(app: &Router, model: &str) {
    let request = Request::builder()
        .method("POST")
        .uri(format!("/models/{model}/load"))
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::ACCEPTED);
}

#[must_use]
pub fn get(path: &str) -> Request<Body> {
    Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("request")
}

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

#[must_use]
pub fn classify_request(body: Vec<u8>) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/classify")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
        .expect("request")
}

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
