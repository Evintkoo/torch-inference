// Copyright (c) 2026 Torviello.
//! A bodyless GET request.

use axum::body::Body;
use axum::http::Request;

#[must_use]
pub fn get(path: &str) -> Request<Body> {
    Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("request")
}
