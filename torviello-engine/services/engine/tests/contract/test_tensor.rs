// Copyright (c) 2026 Torviello.
//! `/infer` against a traced affine `TorchScript` module (real libtorch, no mocks).
#![cfg(feature = "torchscript")]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, Config};

#[path = "../support/api_traced.rs"]
mod api_traced;
#[path = "../support/api_variant.rs"]
mod api_variant;

const MODEL_ID: &str = "engine-demo-affine";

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

async fn infer(app: &Router, content_type: &str, body: String) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri("/infer")
        .header("content-type", content_type)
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

fn request(model: &str, dtype: &str, shape: &Value, data: &Value) -> String {
    json!({"model_id": model, "input": {"dtype": dtype, "shape": shape, "data": data}}).to_string()
}

#[tokio::test]
async fn returns_exact_values_and_the_output_shape() {
    let app = app();
    load(&app, MODEL_ID).await;
    let body = request(
        MODEL_ID,
        "float32",
        &json!([2, 3]),
        &json!([0.0, 1.0, 2.0, -1.0, 0.5, 4.0]),
    );
    let (status, response) = infer(&app, "application/json", body).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let out = &response["data"];
    assert_eq!(out["dtype"], "float32");
    assert_eq!(out["shape"], json!([2, 3]));
    assert_eq!(out["data"], json!([1.0, 3.0, 5.0, -1.0, 2.0, 9.0]));
    assert_eq!(response["meta"]["model_id"], MODEL_ID);
}

#[tokio::test]
async fn a_scalar_like_rank_one_tensor_works() {
    let app = app();
    load(&app, MODEL_ID).await;
    let (status, response) = infer(
        &app,
        "application/json",
        request(MODEL_ID, "float32", &json!([1]), &json!([10.0])),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["data"]["data"], json!([21.0]));
}

#[tokio::test]
async fn rejects_malformed_tensors_with_problem_details() {
    let app = app();
    load(&app, MODEL_ID).await;
    let nine_dims = json!([1, 1, 1, 1, 1, 1, 1, 1, 1]);
    let cases = [
        request(MODEL_ID, "float32", &json!([2, 2]), &json!([1.0, 2.0, 3.0])),
        request(MODEL_ID, "float64", &json!([1]), &json!([1.0])),
        request(MODEL_ID, "float32", &json!([]), &json!([])),
        request(MODEL_ID, "float32", &json!([0]), &json!([])),
        request(MODEL_ID, "float32", &json!([-1]), &json!([])),
        request(MODEL_ID, "float32", &nine_dims, &json!([1.0])),
        request(MODEL_ID, "float32", &json!([1]), &json!(["x"])),
        "{not json".to_owned(),
        json!({"input": {"dtype": "float32", "shape": [1], "data": [1.0]}}).to_string(),
        json!({"model_id": MODEL_ID}).to_string(),
    ];
    for body in cases {
        let (status, response) = infer(&app, "application/json", body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body} {response}");
        assert_eq!(response["code"], "invalid_input");
    }
}

#[tokio::test]
async fn rejects_oversize_tensors_and_wrong_content_types() {
    let app = app();
    load(&app, MODEL_ID).await;
    let (status, response) = infer(
        &app,
        "application/json",
        request(MODEL_ID, "float32", &json!([2_000_000]), &json!([])),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{response}");
    assert_eq!(response["code"], "payload_too_large");
    let (status, response) = infer(&app, "text/plain", "{}".to_owned()).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{response}");
}

#[tokio::test]
async fn refuses_unloaded_models_and_models_of_another_task() {
    let app = app();
    let body = request(MODEL_ID, "float32", &json!([1]), &json!([1.0]));
    let (status, response) = infer(&app, "application/json", body.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(response["code"], "model.not_ready");
    load(&app, "engine-demo-torchscript").await;
    let other = request(
        "engine-demo-torchscript",
        "float32",
        &json!([1]),
        &json!([1.0]),
    );
    let (status, response) = infer(&app, "application/json", other).await;
    assert_eq!(status, StatusCode::CONFLICT, "{response}");
    assert_eq!(response["code"], "model.task_mismatch");
}

#[tokio::test]
async fn an_output_larger_than_the_response_limit_is_an_internal_error() {
    // One more element than the engine returns: `MAX_ELEMENTS` + 1 copies of the input.
    let expanding = api_traced::traced(&[1], |input| input.expand([1_048_577], false));
    let (_scratch, cfg) =
        api_variant::variant_with_assets(config(), &[(MODEL_ID, &expanding)], &[]);
    let app = router(&build_state(cfg).expect("state"));
    load(&app, MODEL_ID).await;
    let (status, body) = infer(
        &app,
        "application/json",
        request(MODEL_ID, "float32", &json!([1]), &json!([3.0])),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    assert_eq!(body["code"], "internal");
}
