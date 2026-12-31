// Copyright (c) 2026 Torviello.
//! `/stt` against the planted-CTC `TorchScript` fixture (real libtorch, no mocks).
#![cfg(feature = "torchscript")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, Config};

const MODEL_ID: &str = "engine-demo-stt";
const BOUNDARY: &str = "torviello-stt-test";

fn config() -> Config {
    Config {
        host: "127.0.0.1".to_owned(),
        port: 8000,
        auth_enabled: false,
        auth_mode: torviello_engine::config::AuthMode::Local,
        oidc_issuer: String::new(),
        oidc_audience: String::new(),
        oidc_jwks_url: String::new(),
        oidc_clock_skew_seconds: 60,
        max_body_bytes: 1_048_576,
        max_batch_size: 8,
        timeout_ms: 30_000,
        retention_max_age_days: 7,
        max_queue_depth: 32,
        inference_permits: 4,
        inference_queue_wait_ms: 0,
        inference_prepare_slots: 0,
        inference_batch_max: 1,
        inference_batch_wait_us: 0,
        inference_batch_queue: 4,
        model_variant: torviello_engine::asset::variant::ModelVariant::Plain,
        inference_input_layout: torviello_engine::runtime::layout::InputLayout::Nchw,
        inference_intra_threads: 0,
        inference_adaptive_threads: false,
        freeze_at_load: false,
        digest_cache: true,
        inference_scaled_jpeg: false,
        inference_onnx_sessions: 0,
        model_registry: "../../config/model-registry.toml".to_owned(),
        database_url: "sqlite://data/engine.db".to_owned(),
        model_root: "../../models".to_owned(),
        max_model_bytes: 1_073_741_824,
        max_loaded_models: 2,
        download_concurrency: 2,
        download_timeout_ms: 300_000,
        download_idle_timeout_ms: 0,
        model_source_allowlist: vec!["models.torviello.local".to_owned()],
        max_frame_bytes: 262_144,
        shutdown_timeout_ms: 15_000,
        max_size_bytes: 104_857_600,
        rate_limit_per_minute: 1_000,
        decompression_max_expansion_bytes: 4_194_304,
        tls_min_version: "1.3".to_owned(),
        cors_allowed_origin: "https://console.torviello.local".to_owned(),
        accelerator_fallback: "cpu".to_owned(),
        accelerators: Accelerators::default(),
        access_control: AccessControl::default(),
    }
}

fn app() -> Router {
    let state = build_state(config()).expect("state");
    router(&state)
}

fn wav(channels: u16, rate: u32, seconds: f32) -> Vec<u8> {
    let frames = (rate as f32 * seconds) as usize;
    let mut data = Vec::new();
    for index in 0..frames {
        let value = ((index as f32 / 20.0).sin() * 8_000.0) as i16;
        for _ in 0..channels {
            data.extend_from_slice(&value.to_le_bytes());
        }
    }
    let frame = u32::from(channels) * 2;
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * frame).to_le_bytes());
    out.extend_from_slice(&(frame as u16).to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

fn multipart(file: Option<&[u8]>, fields: &[(&str, &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    if let Some(bytes) = file {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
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

async fn post(app: &Router, uri: &str, body: Vec<u8>) -> (StatusCode, String, String) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header(
            "content-type",
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let kind = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, kind, String::from_utf8_lossy(&bytes).to_string())
}

async fn load(app: &Router, model_id: &str) {
    let request = Request::builder()
        .method("POST")
        .uri(format!("/models/{model_id}/load"))
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::ACCEPTED);
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

#[tokio::test]
async fn transcribes_a_wav_and_reports_language_and_duration() {
    let app = app();
    load(&app, MODEL_ID).await;
    let (status, kind, text) = post(
        &app,
        "/stt",
        multipart(Some(&wav(1, 16_000, 1.0)), &[("model_id", MODEL_ID)]),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert!(kind.starts_with("application/json"));
    let body = json(&text);
    assert_eq!(body["data"]["text"], "hi yo");
    assert_eq!(body["data"]["language"], "en");
    assert_eq!(body["data"]["duration_ms"], 1_000);
    assert_eq!(body["meta"]["model_id"], MODEL_ID);
}

#[tokio::test]
async fn resamples_and_downmixes_before_inference_and_serves_the_alias_and_text_format() {
    let app = app();
    load(&app, MODEL_ID).await;
    let stereo_8k = wav(2, 8_000, 0.5);
    let (status, _, text) = post(
        &app,
        "/api/v1/stt",
        multipart(Some(&stereo_8k), &[("model_id", MODEL_ID)]),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(json(&text)["data"]["duration_ms"], 500);
    let (status, kind, plain) = post(
        &app,
        "/stt",
        multipart(
            Some(&wav(1, 16_000, 0.2)),
            &[("model_id", MODEL_ID), ("response_format", "text")],
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(kind.starts_with("text/plain"));
    assert_eq!(plain, "hi yo");
}

#[tokio::test]
async fn rejects_bad_requests_with_stable_codes() {
    let app = app();
    load(&app, MODEL_ID).await;
    let good = wav(1, 16_000, 0.1);
    for (body, status, code) in [
        (
            multipart(Some(b"ID3 not audio"), &[("model_id", MODEL_ID)]),
            415,
            "unsupported_media_type",
        ),
        (
            multipart(None, &[("model_id", MODEL_ID)]),
            400,
            "invalid_input",
        ),
        (multipart(Some(&good), &[]), 400, "invalid_input"),
        (
            multipart(
                Some(&good),
                &[("model_id", MODEL_ID), ("response_format", "srt")],
            ),
            400,
            "invalid_input",
        ),
        (
            multipart(Some(&good), &[("model_id", "../x")]),
            400,
            "model.invalid_name",
        ),
    ] {
        let (got, _, text) = post(&app, "/stt", body).await;
        assert_eq!(got.as_u16(), status, "{text}");
        assert_eq!(json(&text)["code"], code, "{text}");
    }
}

#[tokio::test]
async fn refuses_unloaded_models_and_models_of_another_task() {
    let app = app();
    let (status, _, text) = post(
        &app,
        "/stt",
        multipart(Some(&wav(1, 16_000, 0.1)), &[("model_id", MODEL_ID)]),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json(&text)["code"], "model.not_ready");
    load(&app, "engine-demo-torchscript").await;
    let (status, _, text) = post(
        &app,
        "/stt",
        multipart(
            Some(&wav(1, 16_000, 0.1)),
            &[("model_id", "engine-demo-torchscript")],
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{text}");
    assert_eq!(json(&text)["code"], "model.task_mismatch");
}

#[tokio::test]
async fn duplicate_and_empty_files_are_refused_and_a_language_hint_is_ignored() {
    let app = app();
    load(&app, MODEL_ID).await;
    let good = wav(1, 16_000, 0.1);

    let mut twice = multipart(Some(&good), &[]);
    twice.truncate(twice.len() - format!("--{BOUNDARY}--\r\n").len());
    twice.extend(multipart(Some(&good), &[("model_id", MODEL_ID)]));
    let (status, _, text) = post(&app, "/stt", twice).await;
    assert_eq!(status.as_u16(), 400, "{text}");
    assert_eq!(json(&text)["code"], "invalid_input", "a second file part");

    let (status, _, text) = post(
        &app,
        "/stt",
        multipart(Some(b""), &[("model_id", MODEL_ID)]),
    )
    .await;
    assert_eq!(status.as_u16(), 400, "{text}");
    assert_eq!(json(&text)["code"], "invalid_input", "an empty file part");

    let plain = multipart(Some(&good), &[("model_id", MODEL_ID)]);
    let (status, _, baseline) = post(&app, "/stt", plain).await;
    assert_eq!(status.as_u16(), 200, "{baseline}");
    let hinted = multipart(Some(&good), &[("model_id", MODEL_ID), ("language", "fr")]);
    let (status, _, text) = post(&app, "/stt", hinted).await;
    assert_eq!(status.as_u16(), 200, "{text}");
    assert_eq!(json(&baseline)["data"]["text"], "hi yo");
    assert_eq!(json(&text)["data"]["text"], "hi yo");
    assert_eq!(
        json(&text)["data"]["language"],
        "en",
        "the model's own language"
    );
}
