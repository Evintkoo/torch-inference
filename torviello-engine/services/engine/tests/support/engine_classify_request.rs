// Copyright (c) 2026 Torviello.
//! The classify POST around a body from `engine_classify::classify_body`.

use axum::body::Body;
use axum::http::Request;

use crate::engine_classify::BOUNDARY;

#[must_use]
pub fn classify_request(body: Vec<u8>) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/classify")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
        .expect("request")
}
