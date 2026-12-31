// Copyright (c) 2026 Torviello.
//! H1/H4 on a real Metal host (ticket 0003): the bundled classifier loads on the
//! MPS device, serves a request, and matches the checked-in CPU reference.
//! The reference is a fixture written from a CPU run, so the comparison shares
//! no code with the device path. Runs only under `--features metal` on macOS.
#![cfg(all(feature = "metal", target_os = "macos"))]

use std::io::Cursor;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use image::RgbImage;
use serde_json::Value;
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, AuthMode, Config};

const MODEL_ID: &str = "engine-demo-torchscript";
const BOUNDARY: &str = "torviello-accelerator-load";
/// Frozen with `benchlib.parity.T_PARITY`.
const T_PARITY: f64 = 1e-2;

fn config() -> Config {
    Config {
        host: "127.0.0.1".to_owned(),
        port: 8000,
        auth_enabled: false,
        auth_mode: AuthMode::Local,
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
        accelerator_fallback: "fail".to_owned(),
        accelerators: Accelerators {
            metal: true,
            ..Accelerators::default()
        },
        access_control: AccessControl::default(),
    }
}

fn png(color: [u8; 3]) -> Vec<u8> {
    let image = RgbImage::from_pixel(32, 32, image::Rgb(color));
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

fn multipart(image: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"images\"; filename=\"i.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(image);
    body.extend_from_slice(
        format!(
            "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\n{MODEL_ID}\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"top_k\"\r\n\r\n5\r\n--{BOUNDARY}--\r\n"
        )
        .as_bytes(),
    );
    body
}

async fn json(app: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn demo_classifier_loads_on_metal_and_matches_the_cpu_reference() {
    let app = router(&build_state(config()).expect("state"));
    let (status, body) = json(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/models/{MODEL_ID}/load"))
            .body(Body::empty())
            .expect("request"),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["data"]["backend"], "metal", "{body}");

    let reference: Value = serde_json::from_str(
        &std::fs::read_to_string("../../../torviello-bench/benchmarks/fixtures/cpu-reference.json")
            .expect("cpu reference fixture"),
    )
    .expect("fixture json");
    let colors = [
        ("red", [255, 0, 0]),
        ("green", [0, 255, 0]),
        ("blue", [0, 0, 255]),
        ("bright", [255, 255, 255]),
        ("dark", [0, 0, 0]),
    ];
    for (name, color) in colors {
        let request = Request::builder()
            .method("POST")
            .uri("/classify")
            .header(
                "content-type",
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )
            .body(Body::from(multipart(&png(color))))
            .expect("request");
        let (status, response) = json(&app, request).await;
        assert_eq!(status, StatusCode::OK, "{name}: {response}");
        assert_eq!(response["meta"]["backend"], "metal");
        let case = reference["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|case| case["name"] == name)
            .expect("reference case");
        let mut worst = 0.0_f64;
        for prediction in response["data"][0]["predictions"]
            .as_array()
            .expect("predictions")
        {
            let label = prediction["label"].as_str().expect("label");
            let observed = prediction["score"].as_f64().expect("score").max(1e-12);
            let expected = case["scores"][label]
                .as_f64()
                .expect("reference score")
                .max(1e-12);
            worst = worst.max((observed.ln() - expected.ln()).abs());
        }
        assert!(
            worst <= T_PARITY,
            "{name}: log-score diff {worst} > {T_PARITY}"
        );
    }
}
