// Copyright (c) 2026 Torviello.
//! `/tts` against the tone `TorchScript` fixture (real libtorch, no mocks).
#![cfg(feature = "torchscript")]

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, Config};

#[path = "../support/api_traced.rs"]
mod api_traced;
#[path = "../support/api_variant.rs"]
mod api_variant;

const MODEL_ID: &str = "engine-demo-tts";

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
        // One intra-op thread: libtorch splits a forward into chunks by the number of
        // threads, and the vectorised and scalar parts of a kernel such as `sin` differ
        // by one ulp, so two forwards of the same text could round to samples one
        // step apart when other tests in this process were busy (seen once in CI on a
        // docs-only change). A single chunk makes the audio exactly repeatable.
        inference_intra_threads: 1,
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
    router(&build_state(config()).expect("state"))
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

async fn call(
    app: &Router,
    uri: &str,
    content_type: &str,
    body: &Value,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", content_type)
        .body(Body::from(body.to_string()))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, headers, bytes.to_vec())
}

fn speak(text: &str) -> Value {
    json!({"text": text, "model_id": MODEL_ID})
}

#[tokio::test]
async fn returns_24khz_pcm_whose_length_follows_the_token_count() {
    let app = app();
    load(&app, MODEL_ID).await;
    // "hello" is the pieces ▁ h e l l o plus the end piece: 7 tokens, 400 samples each at 16 kHz.
    let (status, headers, body) = call(&app, "/tts", "application/json", &speak("hello")).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert!(
        headers["content-type"]
            .to_str()
            .expect("type")
            .starts_with("audio/L16")
    );
    assert_eq!(headers["x-sample-rate"], "24000");
    assert_eq!(headers["x-model-id"], MODEL_ID);
    assert!(!headers["x-request-id"].is_empty());
    assert_eq!(
        body.len(),
        7 * 400 * 3 / 2 * 2,
        "7 tokens * 600 samples * 2 bytes"
    );
    let peak = body
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]).unsigned_abs())
        .max()
        .expect("samples");
    assert!(
        (15_000..=16_500).contains(&peak),
        "a 0.5 amplitude tone, got {peak}"
    );
}

#[tokio::test]
async fn wav_output_has_a_valid_header_and_the_same_samples() {
    let app = app();
    load(&app, MODEL_ID).await;
    let (_, _, pcm) = call(&app, "/tts", "application/json", &speak("hello")).await;
    let request = json!({"text": "hello", "model_id": MODEL_ID, "format": "wav"});
    let (status, headers, wav) = call(&app, "/api/v1/tts", "application/json", &request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "audio/wav");
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(
        u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
        24_000
    );
    assert_eq!(&wav[44..], pcm.as_slice());
}

#[tokio::test]
async fn the_stream_route_sends_the_same_audio_in_ordered_chunks() {
    let app = app();
    load(&app, MODEL_ID).await;
    let text = "hello hello hello hello hello world";
    let (_, _, whole) = call(&app, "/tts", "application/json", &speak(text)).await;
    assert!(whole.len() > 9_600 * 2, "long enough for several chunks");
    let request = Request::builder()
        .method("POST")
        .uri("/tts/stream")
        .header("content-type", "application/json")
        .body(Body::from(speak(text).to_string()))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response.headers()["content-type"]
            .to_str()
            .expect("type")
            .starts_with("audio/L16")
    );
    let mut stream = response.into_body().into_data_stream();
    let mut chunks = 0;
    let mut joined = Vec::new();
    while let Some(chunk) = futures_util_next(&mut stream).await {
        let chunk = chunk.expect("chunk");
        assert!(chunk.len() <= 9_600);
        joined.extend_from_slice(&chunk);
        chunks += 1;
    }
    assert!(chunks >= 3, "{chunks} chunks");
    assert_eq!(joined, whole);
}

async fn futures_util_next<S>(stream: &mut S) -> Option<S::Item>
where
    S: tokio_stream::Stream + Unpin,
{
    tokio_stream::StreamExt::next(stream).await
}

#[tokio::test]
async fn rejects_unsupported_and_malformed_requests() {
    let app = app();
    load(&app, MODEL_ID).await;
    let bad = [
        json!({"text": "hello", "model_id": MODEL_ID, "speed": 1.5}),
        json!({"text": "hello", "model_id": MODEL_ID, "pitch": 0.8}),
        json!({"text": "hello", "model_id": MODEL_ID, "voice": "alto"}),
        json!({"text": "hello", "model_id": MODEL_ID, "sample_rate": 16000}),
        json!({"text": "hello", "model_id": MODEL_ID, "format": "mp3"}),
        json!({"text": "   ", "model_id": MODEL_ID}),
        json!({"text": "hello"}),
        json!({"model_id": MODEL_ID}),
    ];
    for body in bad {
        let (status, _, bytes) = call(&app, "/tts", "application/json", &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        let problem: Value = serde_json::from_slice(&bytes).expect("problem");
        assert_eq!(problem["code"], "invalid_input");
    }
    let (status, _, _) = call(&app, "/tts", "text/plain", &speak("hello")).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let too_long = "h ".repeat(300);
    let (status, _, bytes) = call(&app, "/tts", "application/json", &speak(&too_long)).await;
    assert_eq!(
        status,
        StatusCode::PAYLOAD_TOO_LARGE,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let (status, _, bytes) =
        call(&app, "/tts", "application/json", &speak(&"h".repeat(5_001))).await;
    assert_eq!(
        status,
        StatusCode::PAYLOAD_TOO_LARGE,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
}

#[tokio::test]
async fn refuses_unloaded_models_and_models_of_another_task() {
    let app = app();
    let (status, _, bytes) = call(&app, "/tts", "application/json", &speak("hello")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let problem: Value = serde_json::from_slice(&bytes).expect("problem");
    assert_eq!(problem["code"], "model.not_ready");
    load(&app, "engine-demo-torchscript").await;
    let other = json!({"text": "hello", "model_id": "engine-demo-torchscript"});
    let (status, _, bytes) = call(&app, "/tts", "application/json", &other).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let problem: Value = serde_json::from_slice(&bytes).expect("problem");
    assert_eq!(problem["code"], "model.task_mismatch");
}

type Shape = fn(&tch::Tensor) -> tch::Tensor;

#[tokio::test]
async fn silent_or_overlong_model_output_is_an_internal_error() {
    // Registry rate 16 kHz and a 60 second cap: 960 000 samples pass, one more does not.
    let cases: [(&str, Shape); 2] = [
        ("no samples", |ids| ids.slice(1, 0, 0, 1)),
        ("one sample over the cap", |ids| {
            ids.slice(1, 0, 1, 1).expand([1, 960_001], false)
        }),
    ];
    for (name, build) in cases {
        let module = api_traced::traced(&[1, 5], build);
        let (_scratch, cfg) =
            api_variant::variant_with_assets(config(), &[(MODEL_ID, &module)], &[]);
        let app = router(&build_state(cfg).expect("state"));
        load(&app, MODEL_ID).await;
        let (status, headers, body) = call(&app, "/tts", "application/json", &speak("hello")).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{name}");
        let problem: Value = serde_json::from_slice(&body).expect("problem details");
        assert_eq!(problem["code"], "internal", "{name}");
        assert!(
            !headers.contains_key("x-sample-rate"),
            "{name}: no audio headers on failure"
        );
    }
    // The same harness with a model that stays within the cap is served.
    let ok = api_traced::traced(&[1, 5], |ids| {
        ids.slice(1, 0, 1, 1).expand([1, 960_000], false)
    });
    let (_scratch, cfg) = api_variant::variant_with_assets(config(), &[(MODEL_ID, &ok)], &[]);
    let app = router(&build_state(cfg).expect("state"));
    load(&app, MODEL_ID).await;
    let (status, headers, _) = call(&app, "/tts", "application/json", &speak("hello")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-sample-rate"], "24000");
}
