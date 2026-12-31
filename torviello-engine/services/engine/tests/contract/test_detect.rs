// Copyright (c) 2026 Torviello.
//! `/detect` against the planted-box `TorchScript` detector (real libtorch, no mocks).
#![cfg(feature = "torchscript")]

use std::io::Cursor;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use image::RgbImage;
use serde_json::Value;
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, Config};

#[path = "../support/api_variant.rs"]
mod api_variant;

const MODEL_ID: &str = "engine-demo-detector";
const BOUNDARY: &str = "torviello-detect-test";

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

fn app_with(config: Config) -> Router {
    router(&build_state(config).expect("state"))
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_pixel(width, height, image::Rgb([10, 20, 30]));
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

fn file_part(field: &str, bytes: &[u8]) -> Vec<u8> {
    let mut part = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    part.extend_from_slice(bytes);
    part.extend_from_slice(b"\r\n");
    part
}

fn multipart(image: Option<&[u8]>, fields: &[(&str, &str)]) -> Vec<u8> {
    let mut body = image.map_or_else(Vec::new, |bytes| file_part("image", bytes));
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

async fn post(app: &Router, uri: &str, body: Vec<u8>) -> (StatusCode, Value) {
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

async fn load(app: &Router, model_id: &str) {
    let request = Request::builder()
        .method("POST")
        .uri(format!("/models/{model_id}/load"))
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::ACCEPTED);
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("number")
}

fn assert_box(value: &Value, expected: [f64; 4]) {
    for (key, want) in ["x", "y", "width", "height"].into_iter().zip(expected) {
        assert!(
            (number(&value[key]) - want).abs() < 1e-3,
            "{key}: {value} vs {want}"
        );
    }
}

#[tokio::test]
async fn detects_planted_boxes_scaled_to_the_source_image_and_suppresses_duplicates() {
    let app = app();
    load(&app, MODEL_ID).await;
    let body = multipart(Some(&png(128, 128)), &[("model_id", MODEL_ID)]);
    let (status, response) = post(&app, "/detect", body).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let data = &response["data"];
    assert_eq!(data["detection_count"], 2, "{response}");
    let detections = data["detections"].as_array().expect("detections");
    assert_eq!(detections.len(), 2);
    assert_eq!(detections[0]["label"], "square");
    assert_eq!(detections[0]["class_id"], 0);
    assert!((number(&detections[0]["confidence"]) - 0.81).abs() < 1e-3);
    assert_box(&detections[0]["box"], [44.0, 44.0, 40.0, 40.0]);
    assert_eq!(detections[1]["label"], "marker");
    assert_eq!(detections[1]["class_id"], 1);
    assert_box(&detections[1]["box"], [86.0, 22.0, 20.0, 20.0]);
    assert_eq!(response["meta"]["model_id"], MODEL_ID);
}

#[tokio::test]
async fn thresholds_and_max_detections_change_the_result() {
    let app = app();
    load(&app, MODEL_ID).await;
    for (field, value, count) in [
        ("confidence_threshold", "0.1", 3),
        ("confidence_threshold", "0.75", 1),
        ("max_detections", "1", 1),
        ("iou_threshold", "1.0", 3),
    ] {
        let body = multipart(
            Some(&png(64, 64)),
            &[("model_id", MODEL_ID), (field, value)],
        );
        let (status, response) = post(&app, "/detect", body).await;
        assert_eq!(status, StatusCode::OK, "{field} {response}");
        assert_eq!(
            response["data"]["detection_count"], count,
            "{field}={value} {response}"
        );
    }
}

#[tokio::test]
async fn rejects_invalid_requests_with_stable_codes() {
    let app = app();
    load(&app, MODEL_ID).await;
    let small = png(8, 8);
    for (fields, image) in [
        (
            vec![("model_id", MODEL_ID), ("confidence_threshold", "2")],
            true,
        ),
        (
            vec![("model_id", MODEL_ID), ("iou_threshold", "-0.1")],
            true,
        ),
        (vec![("model_id", MODEL_ID), ("max_detections", "0")], true),
        (
            vec![("model_id", MODEL_ID), ("max_detections", "1001")],
            true,
        ),
        (vec![("model_id", MODEL_ID)], false),
        (vec![], true),
    ] {
        let body = multipart(image.then_some(small.as_slice()), &fields);
        let (status, response) = post(&app, "/detect", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{fields:?} {response}");
        assert_eq!(response["code"], "invalid_input");
    }
    let body = multipart(Some(b"not an image"), &[("model_id", MODEL_ID)]);
    let (status, _) = post(&app, "/detect", body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn refuses_unloaded_models_and_models_of_another_task() {
    let app = app();
    let small = png(8, 8);
    let body = multipart(Some(&small), &[("model_id", MODEL_ID)]);
    let (status, response) = post(&app, "/detect", body).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(response["code"], "model.not_ready");

    load(&app, "engine-demo-torchscript").await;
    let body = multipart(Some(&small), &[("model_id", "engine-demo-torchscript")]);
    let (status, response) = post(&app, "/detect", body).await;
    assert_eq!(status, StatusCode::CONFLICT, "{response}");
    assert_eq!(response["code"], "model.task_mismatch");

    load(&app, MODEL_ID).await;
    let mut body = file_part("images", &small);
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\n{MODEL_ID}\r\n--{BOUNDARY}--\r\n"
        )
        .as_bytes(),
    );
    let (status, response) = post(&app, "/classify", body).await;
    assert_eq!(status, StatusCode::CONFLICT, "{response}");
    assert_eq!(response["code"], "model.task_mismatch");
}

#[tokio::test]
async fn detect_requires_authentication_when_enabled() {
    let mut cfg = config();
    cfg.auth_enabled = true;
    let app = app_with(cfg);
    let body = multipart(Some(&png(8, 8)), &[("model_id", MODEL_ID)]);
    let (status, response) = post(&app, "/detect", body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{response}");
}

#[tokio::test]
async fn api_v1_alias_serves_the_same_route() {
    let app = app();
    load(&app, MODEL_ID).await;
    let body = multipart(Some(&png(64, 64)), &[("model_id", MODEL_ID)]);
    let (status, response) = post(&app, "/api/v1/detect", body).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["data"]["detection_count"], 2);
}

fn part_with_type(field: &str, content_type: &str, bytes: &[u8]) -> Vec<u8> {
    let mut part = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"a\"\r\nContent-Type: {content_type}\r\n\r\n"
    )
    .into_bytes();
    part.extend_from_slice(bytes);
    part.extend_from_slice(b"\r\n");
    part
}

fn close(mut body: Vec<u8>, model_id: &str) -> Vec<u8> {
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\n{model_id}\r\n--{BOUNDARY}--\r\n"
        )
        .as_bytes(),
    );
    body
}

#[tokio::test]
async fn malformed_image_parts_are_refused_with_the_documented_codes() {
    let app = app();
    load(&app, MODEL_ID).await;
    let small = png(8, 8);

    let mut twice = file_part("image", &small);
    twice.extend(file_part("image", &small));
    let (status, body) = post(&app, "/detect", close(twice, MODEL_ID)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "invalid_input", "a second image part");

    let text = part_with_type("image", "text/plain", &small);
    let (status, body) = post(&app, "/detect", close(text, MODEL_ID)).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{body}");
    assert_eq!(body["code"], "unsupported_media_type");

    let empty = part_with_type("image", "image/png", b"");
    let (status, body) = post(&app, "/detect", close(empty, MODEL_ID)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "invalid_input", "an empty image part");
}

#[tokio::test]
async fn unknown_form_fields_are_ignored() {
    let app = app();
    load(&app, MODEL_ID).await;
    let with_note = multipart(
        Some(&png(64, 64)),
        &[("model_id", MODEL_ID), ("note", "free text")],
    );
    let (status, body) = post(&app, "/detect", with_note).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["detection_count"], 2);
}

#[tokio::test]
async fn a_model_whose_output_does_not_fit_its_labels_is_an_internal_error() {
    // The detector emits rows of 5 + 2 values; three labels make rows of 8.
    let (_scratch, cfg) = api_variant::variant_with_assets(
        config(),
        &[],
        &[(
            MODEL_ID,
            "labels",
            r#"labels = ["square", "marker", "extra"]"#,
        )],
    );
    let app = app_with(cfg);
    load(&app, MODEL_ID).await;
    let body = multipart(Some(&png(64, 64)), &[("model_id", MODEL_ID)]);
    let (status, response) = post(&app, "/detect", body).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{response}");
    assert_eq!(response["code"], "internal");
}
