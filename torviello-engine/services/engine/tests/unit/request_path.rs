// Copyright (c) 2026 Torviello.
//! T-REQ-*: per-request allocations on the metrics and authentication path
//! (ticket 0060, Task 7; H5). Counts are per thread and deterministic; the
//! frozen baseline and budgets live in `support/request_budget.rs`.
#[path = "../support/engine_app.rs"]
mod engine_app;
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/engine_get.rs"]
mod engine_get;
#[path = "../support/request_budget.rs"]
mod request_budget;

use std::sync::Arc;

use allocation_counter::{AllocationInfo, measure};
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use jsonwebtoken::{EncodingKey, Header, encode};
use request_budget::{
    BASELINE_AUTHENTICATE, BASELINE_REQUEST_FINISHED, BUDGET_AUTHENTICATE, BUDGET_REQUEST_FINISHED,
};
use torviello_engine::api::{build_state, router};
use torviello_engine::auth::{LocalKey, authenticate};
use torviello_engine::config::AuthMode;
use torviello_engine::error::AppError;
use torviello_engine::observability::{metrics_endpoint, request_finished};
use tower::ServiceExt;

const SECRET: &str = "0123456789abcdef0123456789abcdef";

fn token(roles: &[&str]) -> String {
    let claims = serde_json::json!({"sub": "user-1", "roles": roles, "exp": 4_000_000_000u64});
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token")
}

fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        "authorization",
        format!("Bearer {token}").parse().expect("header"),
    );
    headers
}

fn within(label: &str, info: &AllocationInfo, budget: u64, baseline: (u64, u64)) {
    assert!(
        info.count_total <= budget,
        "{label}: {} allocations / {} bytes over the budget {budget} (baseline {} / {})",
        info.count_total,
        info.bytes_total,
        baseline.0,
        baseline.1
    );
}

fn measure_request(app: &Router, request: impl Fn() -> Request<Body>) -> AllocationInfo {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let warm = runtime
        .block_on(app.clone().oneshot(request()))
        .expect("response");
    assert_eq!(warm.status(), StatusCode::OK);
    measure(|| {
        let status = runtime
            .block_on(app.clone().oneshot(request()))
            .expect("response")
            .status();
        assert_eq!(status, StatusCode::OK);
    })
}

/// T-REQ-1: recording a finished request whose label set has been seen before
/// allocates nothing (the status label is not formatted per request), and the
/// status label is still exported as before.
#[test]
fn t_req_1_recording_a_request_allocates_nothing() {
    request_finished("GET", "/t-req-1", 200, 0.01);
    let info = measure(|| request_finished("GET", "/t-req-1", 200, 0.01));
    within(
        "request_finished",
        &info,
        BUDGET_REQUEST_FINISHED,
        BASELINE_REQUEST_FINISHED,
    );
    request_finished("POST", "/t-req-1", 429, 0.01);
    let exported = metrics_endpoint();
    assert!(
        exported.contains(r#"http_requests_total{method="GET",path="/t-req-1",status="200"} 2"#)
    );
    assert!(
        exported.contains(r#"http_requests_total{method="POST",path="/t-req-1",status="429"} 1"#)
    );
}

/// T-REQ-2: a local token check with the key built once at startup allocates
/// within the budget and still accepts and rejects exactly as before.
#[test]
fn t_req_2_a_local_token_check_uses_the_cached_key() {
    let key = LocalKey::from_secret(SECRET).expect("a 32-byte secret is accepted");
    let headers = bearer(&token(&["inference"]));
    let principal = authenticate(&headers, Some(&key)).expect("authenticated");
    assert_eq!(principal.subject, "user-1");
    assert_eq!(principal.roles, vec!["inference".to_owned()]);
    let info = measure(|| {
        authenticate(&headers, Some(&key)).expect("authenticated");
    });
    within(
        "authenticate",
        &info,
        BUDGET_AUTHENTICATE,
        BASELINE_AUTHENTICATE,
    );

    assert!(LocalKey::from_secret("short").is_none());
    assert!(matches!(
        authenticate(&headers, None),
        Err(AppError::Unauthorized)
    ));
    let other = LocalKey::from_secret("fedcba9876543210fedcba9876543210").expect("key");
    assert!(matches!(
        authenticate(&headers, Some(&other)),
        Err(AppError::Unauthorized)
    ));
    assert!(matches!(
        authenticate(&bearer(&token(&[])), Some(&key)),
        Err(AppError::Unauthorized)
    ));
}

/// T-REQ-3: the cached key never prints its secret.
#[test]
fn t_req_3_the_cached_key_debug_is_redacted() {
    let key = LocalKey::from_secret(SECRET).expect("key");
    let printed = format!("{key:?} {key:#?}");
    assert!(!printed.contains(SECRET), "{printed}");
    assert!(!printed.contains("0123456789"), "{printed}");
    assert!(printed.contains("[redacted]"), "{printed}");
}

/// T-REQ-4: one in-process `GET /health/live` through the full middleware
/// stack, after one warm-up, allocates within the budget.
#[test]
fn t_req_4_a_health_request_allocates_within_the_budget() {
    let app = engine_app::app();
    let info = measure_request(&app, || engine_get::get("/health/live"));
    let (budget, baseline) = request_budget::health_live();
    within("GET /health/live", &info, budget, baseline);
}

/// T-REQ-5: an authenticated `GET /models` (local mode, key cached at startup)
/// allocates within the budget; a wrong token is still refused with 401.
#[test]
fn t_req_5_an_authenticated_request_allocates_within_the_budget() {
    let mut config = engine_config::config();
    config.auth_enabled = true;
    config.auth_mode = AuthMode::Local;
    let mut state = build_state(config).expect("state");
    state.local_key = LocalKey::from_secret(SECRET).map(Arc::new);
    let app = router(&state);
    let value = format!("Bearer {}", token(&["inference"]));
    let request = || {
        Request::builder()
            .uri("/models")
            .header("authorization", value.as_str())
            .body(Body::empty())
            .expect("request")
    };
    let info = measure_request(&app, request);
    let (budget, baseline) = request_budget::models_authenticated();
    within("GET /models authenticated", &info, budget, baseline);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let refused = runtime
        .block_on(
            app.oneshot(
                Request::builder()
                    .uri("/models")
                    .header("authorization", "Bearer not-a-token")
                    .body(Body::empty())
                    .expect("request"),
            ),
        )
        .expect("response");
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
}

/// T-REQ-6: cloning the application state (done per extractor and middleware layer on every request) shares the
/// configuration instead of copying it, so it allocates nothing.
#[test]
fn t_req_6_cloning_the_state_allocates_nothing() {
    let state = build_state(engine_config::config()).expect("state");
    drop(state.clone());
    let info = measure(|| drop(state.clone()));
    assert!(
        info.count_total <= request_budget::BUDGET_STATE_CLONE,
        "state clone: {} allocations / {} bytes over the budget {}",
        info.count_total,
        info.bytes_total,
        request_budget::BUDGET_STATE_CLONE
    );
}
