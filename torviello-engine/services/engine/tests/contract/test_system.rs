// Copyright (c) 2026 Torviello.
//! `GET /system` (ENG-019, AC-ENG-25): the contract shape, live runtime
//! state, redaction, and the authentication boundary.
use axum::body::Body;
use axum::http::{Method, Request};
use http_body_util::BodyExt;
use tower::ServiceExt;

use torviello_engine::api::{AppState, build_state, router};
use torviello_engine::config::Config;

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
        accelerators: torviello_engine::config::Accelerators::default(),
        access_control: torviello_engine::config::AccessControl::default(),
    }
}

async fn send(app: &axum::Router, method: Method, uri: &str) -> (u16, String, serde_json::Value) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status().as_u16();
    let content_type = response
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
    let body = serde_json::from_slice(&bytes).unwrap_or_default();
    (status, content_type, body)
}

fn app(config: Config) -> (AppState, axum::Router) {
    let state = build_state(config).expect("state");
    let app = router(&state);
    (state, app)
}

#[tokio::test]
async fn system_reports_the_contract_fields() {
    let (_, app) = app(config());
    let (status, content_type, body) = send(&app, Method::GET, "/system").await;
    assert_eq!(status, 200);
    assert!(
        content_type.starts_with("application/json"),
        "{content_type}"
    );
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    assert!(matches!(
        body["build_profile"].as_str(),
        Some("debug" | "release")
    ));
    assert_eq!(body["backend"], "none");
    assert_eq!(body["device"], "cpu");
    assert_eq!(body["precision"], "none");
    assert!(body["uptime_ms"].is_u64());
    let models = body["models"].as_array().expect("models");
    let (_, _, catalog) = send(&app, Method::GET, "/models").await;
    assert_eq!(
        models.len(),
        catalog["data"].as_array().expect("data").len()
    );
    for model in models {
        for key in [
            "model_id",
            "task",
            "format",
            "catalog_present",
            "locally_available",
            "download_state",
            "load_state",
        ] {
            assert!(model.get(key).is_some(), "model summary lacks {key}");
        }
    }
}

#[tokio::test]
async fn system_limits_mirror_the_running_configuration() {
    let cfg = config();
    let (_, app) = app(cfg.clone());
    let (_, _, body) = send(&app, Method::GET, "/system").await;
    let limits = body["limits"].as_object().expect("limits");
    assert!(!limits.is_empty());
    assert!(limits.values().all(serde_json::Value::is_u64));
    assert_eq!(limits["max_body_bytes"], cfg.max_body_bytes);
    assert_eq!(limits["max_frame_bytes"], cfg.max_frame_bytes);
    assert_eq!(limits["max_batch_size"], cfg.max_batch_size);
    assert_eq!(limits["max_queue_depth"], cfg.max_queue_depth);
    assert_eq!(limits["max_loaded_models"], cfg.max_loaded_models);
    assert_eq!(limits["timeout_ms"], cfg.timeout_ms);
    assert_eq!(limits["rate_limit_per_minute"], cfg.rate_limit_per_minute);
}

#[tokio::test]
async fn system_reflects_a_loaded_model() {
    let (_, app) = app(config());
    let (status, _, _) = send(&app, Method::POST, "/models/engine-demo-tensor/load").await;
    assert_eq!(status, 202);
    let (_, _, body) = send(&app, Method::GET, "/system").await;
    assert_eq!(body["backend"], "cpu");
    assert_eq!(body["precision"], "f32");
    let loaded = body["models"]
        .as_array()
        .expect("models")
        .iter()
        .find(|model| model["model_id"] == "engine-demo-tensor")
        .expect("model listed");
    assert_eq!(loaded["load_state"], "ready");
}

/// Models need not run on one device, so each listing says what its model runs
/// on, and only while it is loaded.
#[tokio::test]
async fn each_loaded_model_says_what_it_runs_on() {
    let (_, app) = app(config());
    let (status, _, _) = send(&app, Method::POST, "/models/engine-demo-tensor/load").await;
    assert_eq!(status, 202);
    for uri in ["/models", "/system"] {
        let (_, _, body) = send(&app, Method::GET, uri).await;
        let listed = if uri == "/models" {
            &body["data"]
        } else {
            &body["models"]
        };
        for model in listed.as_array().expect("models") {
            let loaded = model["model_id"] == "engine-demo-tensor";
            assert_eq!(
                model.get("backend").and_then(|backend| backend.as_str()),
                loaded.then_some("cpu"),
                "{uri}: {model}"
            );
        }
    }
}

/// `device` is what the engine would choose, not where the first model landed.
#[cfg(all(target_os = "macos", feature = "onnx"))]
#[tokio::test]
async fn the_device_is_what_the_engine_would_choose() {
    let mut with_coreml = config();
    with_coreml.accelerators.coreml = true;
    let (_, app) = app(with_coreml);
    let (status, _, _) = send(&app, Method::POST, "/models/engine-demo-tensor/load").await;
    assert_eq!(status, 202);
    let (_, _, body) = send(&app, Method::GET, "/system").await;
    assert_eq!(
        (&body["device"], &body["backend"]),
        (&"coreml".into(), &"cpu".into())
    );
}

#[tokio::test]
async fn system_never_discloses_host_paths_or_secrets() {
    let mut cfg = config();
    cfg.database_url = "sqlite:///var/lib/torviello-secret-db/engine.db".to_owned();
    cfg.model_root = std::fs::canonicalize("../../models")
        .expect("model root")
        .display()
        .to_string();
    let root = cfg.model_root.clone();
    let (_, app) = app(cfg);
    let (_, _, body) = send(&app, Method::GET, "/system").await;
    let text = body.to_string();
    for forbidden in [
        root.as_str(),
        "torviello-secret-db",
        "model-registry.toml",
        "sqlite",
        "secret",
        "password",
        "token",
    ] {
        assert!(!text.contains(forbidden), "response leaks {forbidden}");
    }
    let manifest = env!("CARGO_MANIFEST_DIR");
    assert!(!text.contains(manifest));
}

#[tokio::test]
async fn system_is_not_cacheable() {
    let (_, app) = app(config());
    let response = app
        .oneshot(
            Request::builder()
                .uri("/system")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.headers()["cache-control"], "no-store");
}

#[tokio::test]
async fn system_requires_authentication_when_enabled() {
    let mut cfg = config();
    cfg.auth_enabled = true;
    let (_, app) = app(cfg);
    let (status, content_type, body) = send(&app, Method::GET, "/system").await;
    assert_eq!(status, 401);
    assert_eq!(content_type, "application/problem+json");
    assert_eq!(body["code"], "unauthorized");
}

#[tokio::test]
async fn system_rejects_other_methods() {
    let (_, app) = app(config());
    let (status, _, body) = send(&app, Method::POST, "/system").await;
    assert_eq!(status, 405);
    assert_eq!(body["code"], "method_not_allowed");
}
