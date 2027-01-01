// Copyright (c) 2026 Torviello.
//! `GET /health/ready` accelerator identity (ticket 0003, FR2, PERF-04.02, H1).
//! The live response is validated against the `AcceleratorDecision` schema of
//! both `OpenAPI` documents; a validator that cannot fail proves nothing, so the
//! same schema must also reject a response with one required field removed.
use axum::body::Body;
use http_body_util::BodyExt;
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, AuthMode, Config};

fn config(accelerators: Accelerators, policy: &str) -> Config {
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
        rate_limit_per_minute: 120,
        decompression_max_expansion_bytes: 4_194_304,
        tls_min_version: "1.3".to_owned(),
        cors_allowed_origin: "https://console.torviello.local".to_owned(),
        accelerator_fallback: policy.to_owned(),
        accelerators,
        access_control: AccessControl::default(),
    }
}

async fn accelerator(config: Config) -> serde_json::Value {
    let app = router(&build_state(config).expect("state"));
    let response = app
        .oneshot(
            axum::http::Request::builder()
                .uri("/health/ready")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    body["accelerator"].clone()
}

fn schema(document: &str) -> serde_json::Value {
    let yaml = std::fs::read_to_string(format!("../../contracts/{document}")).expect("openapi");
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).expect("yaml");
    parsed["components"]["schemas"]["AcceleratorDecision"].clone()
}

const DOCUMENTS: [&str; 2] = ["openapi.yaml", "openapi.first-slice.yaml"];

#[tokio::test]
async fn default_cpu_response_has_identity_fields_and_validates() {
    let body = accelerator(config(Accelerators::default(), "cpu")).await;
    assert_eq!(body["selected"], "cpu");
    assert_eq!(body["device_name_class"], "cpu");
    assert_eq!(body["driver_class"], "none");
    assert_eq!(body["precision"], "fp32");
    assert_eq!(body["fallback_policy"], "cpu");
    for document in DOCUMENTS {
        let validator = jsonschema::validator_for(&schema(document)).expect("schema compiles");
        assert!(validator.is_valid(&body), "{document}: {body}");
    }
}

#[tokio::test]
async fn fallback_response_validates_and_reports_the_policy() {
    let accelerators = Accelerators {
        vulkan: true,
        ..Accelerators::default()
    };
    let body = accelerator(config(accelerators, "cpu")).await;
    assert_eq!(body["requested"], "vulkan");
    assert_eq!(body["selected"], "cpu");
    for document in DOCUMENTS {
        let validator = jsonschema::validator_for(&schema(document)).expect("schema compiles");
        assert!(validator.is_valid(&body), "{document}: {body}");
    }
}

/// H1 on a real Metal build and host: selected is metal, every identity field
/// is present and the response validates.
#[cfg(all(feature = "metal", target_os = "macos"))]
#[tokio::test]
async fn h1_metal_host_reports_selected_metal_with_identity() {
    let accelerators = Accelerators {
        metal: true,
        ..Accelerators::default()
    };
    let body = accelerator(config(accelerators, "fail")).await;
    assert_eq!(body["selected"], "metal", "{body}");
    assert_eq!(body["requested"], "metal");
    assert_eq!(body["device_name_class"], "apple_silicon");
    assert_eq!(body["driver_class"], "libtorch_mps");
    assert_eq!(body["precision"], "fp32");
    assert_eq!(body["fallback_policy"], "fail");
    assert!(body["memory_total_mib"].as_u64().is_some_and(|mib| mib > 0));
    assert!(body.get("fallback_reason").is_none());
    for document in DOCUMENTS {
        let validator = jsonschema::validator_for(&schema(document)).expect("schema compiles");
        assert!(validator.is_valid(&body), "{document}: {body}");
    }
}

/// The instrument can fail: dropping any required identity field is rejected.
#[tokio::test]
async fn schema_rejects_a_response_missing_an_identity_field() {
    let body = accelerator(config(Accelerators::default(), "cpu")).await;
    for document in DOCUMENTS {
        let schema = schema(document);
        let required = schema["required"].as_array().expect("required");
        for field in [
            "device_name_class",
            "driver_class",
            "precision",
            "fallback_policy",
        ] {
            assert!(
                required.iter().any(|name| name == field),
                "{document} must require {field}"
            );
            let mut broken = body.clone();
            broken.as_object_mut().expect("object").remove(field);
            let validator = jsonschema::validator_for(&schema).expect("schema compiles");
            assert!(!validator.is_valid(&broken), "{document}: {field}");
        }
    }
}

#[tokio::test]
async fn response_carries_no_raw_driver_or_path_strings() {
    let body = accelerator(config(Accelerators::default(), "cpu")).await;
    let text = body.to_string();
    assert!(
        !text.contains('/'),
        "no paths in the readiness accelerator: {text}"
    );
    assert!(text.len() < 512);
}
