// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]

use std::io::Cursor;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use image::RgbImage;
use serde_json::Value;
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, Config};

const MODEL_ID: &str = "engine-demo-torchscript";
const BOUNDARY: &str = "torviello-classify-test";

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

fn png(color: [u8; 3]) -> Vec<u8> {
    let image = RgbImage::from_pixel(4, 4, image::Rgb(color));
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

fn multipart(images: &[Vec<u8>], model_id: &str, top_k: Option<u32>) -> Vec<u8> {
    let mut body = Vec::new();
    for (index, image) in images.iter().enumerate() {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"images\"; filename=\"image-{index}.png\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(image);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\n{model_id}\r\n"
        )
        .as_bytes(),
    );
    if let Some(top_k) = top_k {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"top_k\"\r\n\r\n{top_k}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    body
}

async fn send_multipart(app: &Router, name: &str, body: Vec<u8>) -> (StatusCode, HeaderMap, Value) {
    let request = Request::builder()
        .method("POST")
        .uri("/classify")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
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
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let _ = name;
    (status, headers, value)
}

async fn load(app: &Router) {
    let request = Request::builder()
        .method("POST")
        .uri(format!("/models/{MODEL_ID}/load"))
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let body: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(body["data"]["state"], "ready", "{body}");
    assert_eq!(body["data"]["backend"], "cpu");
}

#[tokio::test]
async fn classifies_images_in_input_order() {
    let app = app();
    load(&app).await;

    let body = multipart(&[png([255, 0, 0]), png([0, 255, 0])], MODEL_ID, Some(3));
    let (status, headers, response) = send_multipart(&app, "order", body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response["data"].as_array().expect("data").len(), 2);
    assert_eq!(response["data"][0]["index"], 0);
    assert_eq!(response["data"][0]["predictions"][0]["label"], "red");
    assert_eq!(response["data"][1]["index"], 1);
    assert_eq!(response["data"][1]["predictions"][0]["label"], "green");
    assert_eq!(
        response["data"][0]["predictions"]
            .as_array()
            .expect("predictions")
            .len(),
        3
    );
    assert_eq!(response["meta"]["model_id"], MODEL_ID);
    assert_eq!(response["meta"]["backend"], "cpu");
    assert!(
        response["meta"]["request_id"]
            .as_str()
            .is_some_and(|id| id.len() == 36)
    );
    assert_eq!(
        headers["cache-control"], "no-store",
        "inference responses must not be cached"
    );

    let first = response["data"][0]["predictions"][0]["score"]
        .as_f64()
        .expect("score");
    let second = response["data"][0]["predictions"][1]["score"]
        .as_f64()
        .expect("score");
    assert!(first >= second);
}

#[tokio::test]
async fn classifies_bright_and_dark_inputs() {
    let app = app();
    load(&app).await;

    let body = multipart(&[png([255, 255, 255]), png([0, 0, 0])], MODEL_ID, Some(1));
    let (status, _, response) = send_multipart(&app, "brightness", body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response["data"][0]["predictions"][0]["label"], "bright");
    assert_eq!(response["data"][1]["predictions"][0]["label"], "dark");
}

#[tokio::test]
async fn rejects_invalid_batches_before_inference() {
    let app = app();
    load(&app).await;

    let (status, _, body) = send_multipart(&app, "empty", multipart(&[], MODEL_ID, None)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "invalid_input");

    let (status, _, body) = send_multipart(
        &app,
        "top-k",
        multipart(&[png([1, 2, 3])], MODEL_ID, Some(0)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "invalid_input");

    let (status, _, body) = send_multipart(
        &app,
        "malformed",
        multipart(&[b"not an image".to_vec()], MODEL_ID, None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "invalid_input");
}

#[tokio::test]
async fn rejects_unknown_model_and_non_multipart_requests() {
    let app = app();

    let (status, _, body) = send_multipart(
        &app,
        "unknown-model",
        multipart(&[png([0, 0, 255])], "missing-model", None),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "model.not_found");

    let request = Request::builder()
        .method("POST")
        .uri("/classify")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .expect("request");
    let response = app.oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

/// One form part: `file` gives its filename and content type.
fn part(name: &str, file: Option<(&str, &str)>, content: &[u8]) -> Vec<u8> {
    let disposition = file.map_or_else(String::new, |(filename, _)| {
        format!("; filename=\"{filename}\"")
    });
    let kind = file.map_or_else(String::new, |(_, kind)| format!("Content-Type: {kind}\r\n"));
    let mut bytes = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"{disposition}\r\n{kind}\r\n"
    )
    .into_bytes();
    bytes.extend_from_slice(content);
    bytes.extend_from_slice(b"\r\n");
    bytes
}

fn form(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut body = parts.concat();
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    body
}

#[tokio::test]
async fn refuses_oversized_batches_foreign_media_and_empty_parts() {
    let app = app();
    load(&app).await;
    let image = png([9, 9, 9]);
    let model = part("model_id", None, MODEL_ID.as_bytes());

    // `max_batch_size` is 8: the ninth image is refused, the eighth is not.
    let mut parts: Vec<Vec<u8>> = (0..8)
        .map(|_| part("images", Some(("i.png", "image/png")), &image))
        .collect();
    parts.push(model.clone());
    let (status, _, body) = send_multipart(&app, "eight", form(&parts)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().expect("data").len(), 8);
    parts.insert(8, part("images", Some(("i.png", "image/png")), &image));
    let (status, _, body) = send_multipart(&app, "nine", form(&parts)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
    assert_eq!(body["code"], "payload_too_large");

    let text = form(&[
        part("images", Some(("i.txt", "text/plain")), &image),
        model.clone(),
    ]);
    let (status, _, body) = send_multipart(&app, "text", text).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{body}");
    assert_eq!(body["code"], "unsupported_media_type");

    let empty = form(&[part("images", Some(("e.png", "image/png")), b""), model]);
    let (status, _, body) = send_multipart(&app, "empty", empty).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "invalid_input");
}

#[tokio::test]
async fn unknown_form_fields_are_ignored() {
    let app = app();
    load(&app).await;
    let body = form(&[
        part("note", None, b"anything at all"),
        part("images", Some(("i.png", "image/png")), &png([255, 0, 0])),
        part("model_id", None, MODEL_ID.as_bytes()),
    ]);
    let (status, _, response) = send_multipart(&app, "note", body).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["data"][0]["predictions"][0]["label"], "red");
}

#[cfg(feature = "persistence")]
#[tokio::test]
async fn successful_inference_is_audited() {
    let root =
        std::env::temp_dir().join(format!("torviello-classify-audit-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp");
    let url = format!("sqlite://{}/audit.db", root.display());
    let mut config = config();
    config.database_url = url.clone();
    let mut state = build_state(config.clone()).expect("state");
    let audit = torviello_engine::persistence::AuditStore::new(url.clone(), 7);
    audit.initialize().await.expect("audit init");
    state.audit = Some(audit);
    let app = router(&state);
    load(&app).await;

    let (status, _, body) = send_multipart(
        &app,
        "audited",
        multipart(&[png([1, 2, 3])], MODEL_ID, Some(1)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let pool = torviello_engine::persistence::connect(&url)
        .await
        .expect("connect");
    let row: (String, String, String) = sqlx::query_as(
        "SELECT action, actor, model_id FROM audit_event WHERE action = 'inference'",
    )
    .fetch_one(&pool)
    .await
    .expect("audit row");
    assert_eq!(
        row,
        (
            "inference".to_owned(),
            "local".to_owned(),
            MODEL_ID.to_owned()
        )
    );
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}
