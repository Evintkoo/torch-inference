// Copyright (c) 2026 Torviello.
//! Request builders and the reply reader shared by the protobuf wire tests.

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use image::RgbImage;
use prost::Message;
use serde_json::Value;
use tower::ServiceExt;

use torviello_engine::api::wire::pb;

use crate::engine_classify::CLASSIFIER;

pub const PROTOBUF: &str = "application/x-protobuf";
pub const SYNTHESIZER: &str = "engine-demo-tts";

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl Reply {
    #[must_use]
    pub fn content_type(&self) -> &str {
        self.headers
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }

    /// The body as JSON.
    ///
    /// # Panics
    /// When the body is not JSON.
    #[must_use]
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("json body")
    }
}

pub async fn send(app: &Router, request: Request<Body>) -> Reply {
    let response = app.clone().oneshot(request).await.expect("response");
    let (status, headers) = (response.status(), response.headers().clone());
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    Reply {
        status,
        headers,
        body,
    }
}

pub fn png(width: u32, height: u32, seed: u8) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        let mix = |value: u32| u8::try_from(value % 256).unwrap_or(0);
        image::Rgb([mix(x * 7 + u32::from(seed)), mix(y * 11), mix(x * y + 3)])
    });
    crate::fixtures_encode::encode(
        &image::DynamicImage::ImageRgb8(image),
        image::ImageFormat::Png,
    )
}

pub fn protobuf_request(path: &str, body: Vec<u8>, accept: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", PROTOBUF);
    if let Some(accept) = accept {
        builder = builder.header("accept", accept);
    }
    builder.body(Body::from(body)).expect("request")
}

pub fn json_request(path: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("request")
}

pub fn classify_message(images: &[Vec<u8>], top_k: Option<u32>) -> Vec<u8> {
    pb::ClassifyRequest {
        model_id: CLASSIFIER.to_owned(),
        images: images.iter().cloned().map(Bytes::from).collect(),
        top_k,
    }
    .encode_to_vec()
}
