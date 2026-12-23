// Copyright (c) 2026 Torviello.
//! Rate-limit budgets (API-05.03) and the probe exemption (ENG-018), on the
//! shipped `config/default.toml`.
use std::path::Path;
use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

use torviello_engine::api::{build_state, router};
use torviello_engine::auth::LocalKey;
use torviello_engine::config::Config;

const SECRET: &str = "a-test-secret-of-at-least-32-bytes!";

/// Auth on with a real local key, so valid and invalid tokens both exist.
fn app(rate: u32, private: &[&str]) -> axum::Router {
    let mut config =
        Config::from_path(Path::new("../../config/default.toml")).expect("default config");
    "../../config/model-registry.toml".clone_into(&mut config.model_registry);
    "../../models".clone_into(&mut config.model_root);
    config.rate_limit_per_minute = rate;
    config.access_control.private_routes = private.iter().map(|&r| r.to_owned()).collect();
    let mut state = build_state(config).expect("state");
    state.local_key = LocalKey::from_secret(SECRET).map(Arc::new);
    router(&state)
}

fn bearer() -> String {
    let claims = serde_json::json!({
        "sub": "operator", "roles": ["operator", "inference"], "exp": 4_102_444_800_u64,
    });
    let key = jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes());
    let token = jsonwebtoken::encode(&jsonwebtoken::Header::default(), &claims, &key);
    format!("Bearer {}", token.expect("token"))
}

async fn status(app: &axum::Router, uri: &str, authorization: Option<&str>) -> u16 {
    let mut request = Request::builder().uri(uri);
    if let Some(value) = authorization {
        request = request.header("authorization", value);
    }
    app.clone()
        .oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("response")
        .status()
        .as_u16()
}

#[tokio::test]
async fn anonymous_and_bad_tokens_never_spend_the_authenticated_budget() {
    let app = app(2, &[]);
    let bad = Some("Bearer not-a-token");
    assert_eq!(status(&app, "/models", None).await, 401);
    assert_eq!(status(&app, "/models", bad).await, 401);
    assert_eq!(status(&app, "/models", bad).await, 429);
    assert_eq!(status(&app, "/models", None).await, 429);
    assert_eq!(status(&app, "/docs", None).await, 429);

    let valid = bearer();
    assert_eq!(status(&app, "/models", Some(&valid)).await, 200);
    assert_eq!(status(&app, "/models", Some(&valid)).await, 200);
    assert_eq!(status(&app, "/models", Some(&valid)).await, 429);
}

#[tokio::test]
async fn authenticated_traffic_does_not_spend_the_anonymous_budget() {
    let app = app(1, &[]);
    let valid = bearer();
    assert_eq!(status(&app, "/models", Some(&valid)).await, 200);
    assert_eq!(status(&app, "/models", Some(&valid)).await, 429);
    assert_eq!(status(&app, "/models", None).await, 401);
}

#[tokio::test]
async fn probes_and_metrics_are_never_rate_limited() {
    let app = app(1, &[]);
    assert_eq!(status(&app, "/models", None).await, 401);
    assert_eq!(status(&app, "/models", None).await, 429);
    for _ in 0..3 {
        for route in ["/health", "/health/live", "/api/v1/health", "/metrics"] {
            assert_eq!(status(&app, route, None).await, 200, "{route}");
        }
        // Not ready (no model loaded), but answered.
        assert_eq!(status(&app, "/health/ready", None).await, 503);
    }
}

/// The exemption is for open probes only: a route made private stays limited.
#[tokio::test]
async fn a_private_metrics_route_is_still_rate_limited() {
    let app = app(1, &["/metrics"]);
    assert_eq!(status(&app, "/metrics", None).await, 401);
    assert_eq!(status(&app, "/metrics", None).await, 429);
}
