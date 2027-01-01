// Copyright (c) 2026 Torviello.
use axum::body::Body;
use axum::http::{Method, Request};
use http_body_util::BodyExt;
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::config::{Accelerators, AccessControl, Config};

#[cfg(feature = "torchscript")]
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[cfg(feature = "torchscript")]
#[path = "../support/fixtures_noise.rs"]
mod fixtures_noise;

fn config(max_body: usize, rate: u32, origin: &str) -> Config {
    Config {
        host: "127.0.0.1".to_owned(),
        port: 8000,
        auth_enabled: false,
        auth_mode: torviello_engine::config::AuthMode::Local,
        oidc_issuer: String::new(),
        oidc_audience: String::new(),
        oidc_jwks_url: String::new(),
        oidc_clock_skew_seconds: 60,
        max_body_bytes: max_body,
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
        rate_limit_per_minute: rate,
        decompression_max_expansion_bytes: 4_194_304,
        tls_min_version: "1.3".to_owned(),
        cors_allowed_origin: origin.to_owned(),
        accelerator_fallback: "cpu".to_owned(),
        accelerators: Accelerators::default(),
        access_control: AccessControl::default(),
    }
}

fn app(max_body: usize, rate: u32, origin: &str) -> axum::Router {
    let config = config(max_body, rate, origin);
    router(&build_state(config).expect("state"))
}

/// Auth on and no bearer token sent: every request that needs auth gets 401.
fn secured(rate: u32, origin: &str) -> axum::Router {
    let mut config = config(1_024, rate, origin);
    config.auth_enabled = true;
    router(&build_state(config).expect("state"))
}

const CONSOLE: &str = "https://console.example.test";

fn preflight_headers(origin: &str) -> Vec<(&str, &str)> {
    vec![
        ("origin", origin),
        ("access-control-request-method", "POST"),
        (
            "access-control-request-headers",
            "authorization, content-type",
        ),
    ]
}

async fn send(
    app: &axum::Router,
    method: Method,
    uri: &str,
    body: Body,
    headers: &[(&str, &str)],
) -> (u16, axum::http::HeaderMap, serde_json::Value) {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(request.body(body).expect("request"))
        .await
        .expect("response");
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, headers, value)
}

#[tokio::test]
async fn oversized_body_is_problem_details() {
    let app = app(64, 1_000, "https://console.torviello.local");
    let (status, headers, value) = send(
        &app,
        Method::POST,
        "/models/demo/download",
        Body::from("x".repeat(65)),
        &[("content-type", "application/json")],
    )
    .await;
    assert_eq!(status, 413);
    assert_eq!(headers["content-type"], "application/problem+json");
    assert_eq!(value["code"], "payload_too_large");
}

#[tokio::test]
async fn missing_content_type_is_problem_details() {
    let app = app(1_024, 1_000, "https://console.torviello.local");
    let (status, headers, value) = send(
        &app,
        Method::POST,
        "/models/demo/download",
        Body::from("{}"),
        &[],
    )
    .await;
    assert_eq!(status, 415);
    assert_eq!(headers["content-type"], "application/problem+json");
    assert_eq!(value["code"], "unsupported_media_type");
}

#[tokio::test]
async fn rate_limit_uses_configured_value() {
    let app = app(1_024, 1, "https://console.torviello.local");
    let (first, _, _) = send(&app, Method::GET, "/models", Body::empty(), &[]).await;
    let (second, headers, value) = send(&app, Method::GET, "/models", Body::empty(), &[]).await;
    assert_eq!(first, 200);
    assert_eq!(second, 429);
    assert!(headers.contains_key("retry-after"));
    assert_eq!(value["code"], "rate_limited");
}

#[tokio::test]
async fn cors_uses_configured_origin() {
    let origin = "https://console.example.test";
    let app = app(1_024, 1_000, origin);
    let (status, headers, _) = send(
        &app,
        Method::GET,
        "/health",
        Body::empty(),
        &[("origin", origin)],
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(headers["access-control-allow-origin"], origin);

    let (status, headers, _) = send(
        &app,
        Method::OPTIONS,
        "/models",
        Body::empty(),
        &[("origin", origin), ("access-control-request-method", "GET")],
    )
    .await;
    assert_eq!(status, 204);
    assert_eq!(headers["access-control-allow-origin"], origin);
}

#[tokio::test]
async fn an_allowed_preflight_is_answered_before_auth() {
    // T-CORS-01: a browser preflight carries no credentials; with auth on it
    // still gets 204 and the CORS headers for the configured origin.
    let app = secured(1_000, CONSOLE);
    let (status, headers, _) = send(
        &app,
        Method::OPTIONS,
        "/classify",
        Body::empty(),
        &preflight_headers(CONSOLE),
    )
    .await;
    assert_eq!(status, 204);
    assert_eq!(headers["access-control-allow-origin"], CONSOLE);
    assert!(
        headers["access-control-allow-methods"]
            .to_str()
            .expect("methods")
            .contains("POST")
    );
    assert!(
        headers["access-control-allow-headers"]
            .to_str()
            .expect("headers")
            .contains("authorization")
    );
    assert_eq!(headers["vary"], "Origin");
    assert_eq!(headers["cache-control"], "no-store");
}

#[tokio::test]
async fn requests_that_are_not_an_allowed_preflight_still_need_auth() {
    // T-CORS-02 (characterization: holds before and after the preflight branch).
    let app = secured(1_000, CONSOLE);
    let cases: Vec<(Method, Vec<(&str, &str)>)> = vec![
        // OPTIONS without Access-Control-Request-Method is not a preflight.
        (Method::OPTIONS, vec![("origin", CONSOLE)]),
        // A preflight from an origin that is not configured.
        (
            Method::OPTIONS,
            preflight_headers("https://elsewhere.example.test"),
        ),
        // A preflight with no Origin at all.
        (
            Method::OPTIONS,
            vec![("access-control-request-method", "POST")],
        ),
        // Preflight headers on a real POST do not make it a preflight.
        (Method::POST, preflight_headers(CONSOLE)),
    ];
    for (method, headers) in cases {
        let (status, _, value) =
            send(&app, method.clone(), "/classify", Body::empty(), &headers).await;
        assert_eq!(status, 401, "{method} {headers:?} {value}");
        assert_eq!(value["code"], "unauthorized", "{method} {headers:?}");
    }
    // With no origin configured, nothing is a preflight.
    let closed = secured(1_000, "");
    let (status, _, _) = send(
        &closed,
        Method::OPTIONS,
        "/classify",
        Body::empty(),
        &preflight_headers(""),
    )
    .await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn preflights_are_still_rate_limited() {
    // T-CORS-04: the preflight branch sits after the rate limiter.
    let app = secured(1, CONSOLE);
    let (first, _, _) = send(
        &app,
        Method::OPTIONS,
        "/classify",
        Body::empty(),
        &preflight_headers(CONSOLE),
    )
    .await;
    let (second, _, value) = send(
        &app,
        Method::OPTIONS,
        "/classify",
        Body::empty(),
        &preflight_headers(CONSOLE),
    )
    .await;
    assert_eq!(first, 204);
    assert_eq!(second, 429);
    assert_eq!(value["code"], "rate_limited");
}

#[tokio::test]
async fn compressed_bodies_declaring_more_than_the_expansion_limit_are_refused_unread() {
    let app = app(8_000_000, 1_000, "https://console.torviello.local");
    for encoding in ["gzip", "br", "deflate"] {
        let (status, headers, value) = send(
            &app,
            Method::GET,
            "/models",
            Body::empty(),
            &[
                ("content-encoding", encoding),
                ("content-length", "4194305"),
            ],
        )
        .await;
        assert_eq!(status, 413, "{encoding}");
        assert_eq!(headers["content-type"], "application/problem+json");
        assert_eq!(value["code"], "payload_too_large", "{encoding}");
    }
}

#[tokio::test]
async fn compressed_bodies_within_the_limit_and_other_encodings_pass_through() {
    let app = app(8_000_000, 1_000, "https://console.torviello.local");
    for headers in [
        vec![("content-encoding", "gzip"), ("content-length", "4194304")],
        vec![
            ("content-encoding", "gzip"),
            ("content-length", "not a number"),
        ],
        vec![("content-encoding", "gzip")],
        vec![
            ("content-encoding", "identity"),
            ("content-length", "9999999"),
        ],
    ] {
        let (status, _, value) = send(&app, Method::GET, "/models", Body::empty(), &headers).await;
        assert_eq!(status, 200, "{headers:?} {value}");
    }
}

#[tokio::test]
async fn a_body_one_byte_over_the_configured_limit_is_payload_too_large() {
    // T-BODY-03: the configured limit is the only cap, so max + 1 is refused.
    let limit = 1_048_576;
    let app = app(limit, 1_000, "https://console.torviello.local");
    let padding = "x".repeat(limit + 1 - r#"{"note":""}"#.len());
    let body = format!(r#"{{"note":"{padding}"}}"#);
    assert_eq!(body.len(), limit + 1);
    let (status, headers, value) = send(
        &app,
        Method::POST,
        "/models/demo/download",
        Body::from(body),
        &[("content-type", "application/json")],
    )
    .await;
    assert_eq!(status, 413);
    assert_eq!(headers["content-type"], "application/problem+json");
    assert_eq!(value["code"], "payload_too_large");
}

#[tokio::test]
async fn a_json_body_over_two_mebibytes_is_read_when_the_configured_limit_allows_it() {
    // T-BODY-03: axum's 2 MiB extractor default no longer applies under a larger
    // configured limit; the request reaches the handler, which judges its content.
    let app = app(8_000_000, 1_000, "https://console.torviello.local");
    let padding = "x".repeat(2 * 1_048_576 + 1);
    let (status, _, value) = send(
        &app,
        Method::POST,
        "/models/demo/download",
        Body::from(format!(r#"{{"note":"{padding}"}}"#)),
        &[("content-type", "application/json")],
    )
    .await;
    assert_ne!(status, 413, "{value}");
    assert_ne!(value["code"], "payload_too_large");
}

/// Media routes under a 16 MiB configured limit, end to end through real models.
#[cfg(feature = "torchscript")]
mod media {
    use super::{Body, Method, app, fixtures_noise, send};

    const LIMIT: usize = 16 * 1_048_576;
    const BOUNDARY: &str = "torviello-limit-test";

    async fn loaded(model: &str) -> axum::Router {
        let app = app(LIMIT, 1_000, "https://console.torviello.local");
        let (status, _, value) = send(
            &app,
            Method::POST,
            &format!("/models/{model}/load"),
            Body::empty(),
            &[],
        )
        .await;
        assert_eq!(status, 202, "{value}");
        app
    }

    #[tokio::test]
    async fn a_3_mb_json_tensor_is_inferred_under_a_16_mib_limit() {
        // T-BODY-01: 3.1 MB of JSON; the affine model returns 2x + 1 for each value.
        let app = loaded("engine-demo-affine").await;
        let values = 620_000;
        let data = vec!["1.25"; values].join(",");
        let body = format!(
            r#"{{"model_id":"engine-demo-affine","input":{{"dtype":"float32","shape":[{values}],"data":[{data}]}}}}"#
        );
        assert!(body.len() > 3_000_000, "{}", body.len());
        let (status, _, value) = send(
            &app,
            Method::POST,
            "/infer",
            Body::from(body),
            &[("content-type", "application/json")],
        )
        .await;
        assert_eq!(status, 200, "{}", value["code"]);
        let out = value["data"]["data"].as_array().expect("output");
        assert_eq!(out.len(), values);
        assert!(out.iter().all(|v| v.as_f64() == Some(3.5)));
    }

    #[tokio::test]
    async fn a_3_mb_multipart_image_is_classified_under_a_16_mib_limit() {
        // T-BODY-02: an incompressible 1024x1024 PNG is about 3.1 MB.
        let app = loaded("engine-demo-torchscript").await;
        let image = fixtures_noise::noise_png(1024, 1024);
        assert!(image.len() > 3_000_000, "{}", image.len());
        let mut body = format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"images\"; filename=\"i.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(&image);
        body.extend_from_slice(
            format!(
                "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\nengine-demo-torchscript\r\n--{BOUNDARY}--\r\n"
            )
            .as_bytes(),
        );
        let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
        let (status, _, value) = send(
            &app,
            Method::POST,
            "/classify",
            Body::from(body),
            &[("content-type", content_type.as_str())],
        )
        .await;
        assert_eq!(status, 200, "{value}");
        assert!(
            value["data"].is_array() || value["data"].is_object(),
            "{value}"
        );
    }
}
