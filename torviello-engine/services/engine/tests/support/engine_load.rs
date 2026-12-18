// Copyright (c) 2026 Torviello.
//! Loads a bundled model through the real router.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

pub async fn load(app: &Router, model: &str) {
    let request = Request::builder()
        .method("POST")
        .uri(format!("/models/{model}/load"))
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::ACCEPTED);
}
