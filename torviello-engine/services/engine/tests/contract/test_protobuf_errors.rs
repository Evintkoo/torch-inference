// Copyright (c) 2026 Torviello.
//! T-WIRE-04, 05, 08, 09: invalid, undecodable and oversize protobuf requests
//! on the inference routes, against the real router and the bundled traced
//! models (no mocks). Each failure is compared with its JSON or multipart twin.
#![cfg(feature = "torchscript")]

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode};
use prost::Message;
use serde_json::json;

use torviello_engine::api::wire::pb;
use torviello_engine::api::{build_state, router};

#[path = "../support/engine_app.rs"]
mod engine_app;
#[path = "../support/engine_classify.rs"]
mod engine_classify;
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/engine_load.rs"]
mod engine_load;
#[path = "../support/engine_multipart.rs"]
mod engine_multipart;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/wire_requests.rs"]
mod wire_requests;

use engine_app::app;
use engine_classify::{CLASSIFIER, classify_body};
use engine_load::load;
use engine_multipart::{AFFINE, DETECTOR, RECOGNIZER, multipart, multipart_type, post, wav};
use wire_requests::{
    Reply, SYNTHESIZER, classify_message, json_request, png, protobuf_request, send,
};

/// A problem+json error with this status and code.
fn assert_problem(reply: &Reply, status: StatusCode, code: &str) {
    assert_eq!(
        reply.status,
        status,
        "{}",
        String::from_utf8_lossy(&reply.body)
    );
    assert_eq!(reply.content_type(), "application/problem+json");
    assert_eq!(reply.json()["code"], code);
}

/// T-WIRE-04: every invalid protobuf request fails like its twin, as problem+json.
#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn invalid_protobuf_requests_fail_like_their_twins() {
    let app = app();
    load(&app, CLASSIFIER).await;
    load(&app, DETECTOR).await;
    let image = png(16, 16, 5);
    let nine: Vec<Vec<u8>> = (0..9).map(|seed| png(8, 8, seed)).collect();
    let classify = |images: Vec<Bytes>, model_id: &str, top_k: Option<u32>| {
        pb::ClassifyRequest {
            model_id: model_id.to_owned(),
            images,
            top_k,
        }
        .encode_to_vec()
    };
    let one = vec![Bytes::from(image.clone())];
    let classify_form = |fields: &[(&str, &str)]| {
        post(
            "/classify",
            &multipart_type(),
            &multipart("images", "image/png", &image, fields),
        )
    };
    let rows: Vec<(&str, Request<Body>, Request<Body>)> = vec![
        (
            "top_k 0 (F2)",
            protobuf_request(
                "/classify",
                classify(one.clone(), CLASSIFIER, Some(0)),
                None,
            ),
            classify_form(&[("model_id", CLASSIFIER), ("top_k", "0")]),
        ),
        (
            "top_k 1001",
            protobuf_request(
                "/classify",
                classify(one.clone(), CLASSIFIER, Some(1_001)),
                None,
            ),
            classify_form(&[("model_id", CLASSIFIER), ("top_k", "1001")]),
        ),
        (
            "more images than the batch (F3)",
            protobuf_request(
                "/classify",
                classify(
                    nine.iter().cloned().map(Bytes::from).collect(),
                    CLASSIFIER,
                    None,
                ),
                None,
            ),
            post("/classify", &multipart_type(), &classify_body(&nine)),
        ),
        (
            "no images",
            protobuf_request("/classify", classify(Vec::new(), CLASSIFIER, None), None),
            post("/classify", &multipart_type(), &classify_body(&[])),
        ),
        (
            "an empty image",
            protobuf_request(
                "/classify",
                classify(vec![Bytes::new()], CLASSIFIER, None),
                None,
            ),
            post(
                "/classify",
                &multipart_type(),
                &classify_body(&[Vec::new()]),
            ),
        ),
        (
            "no model id",
            protobuf_request("/classify", classify(one.clone(), "", None), None),
            classify_form(&[]),
        ),
        (
            "an unknown model (F9)",
            protobuf_request(
                "/classify",
                classify(one.clone(), "no-such-model", None),
                None,
            ),
            classify_form(&[("model_id", "no-such-model")]),
        ),
        (
            "a confidence above 1 (F5)",
            protobuf_request(
                "/detect",
                pb::DetectRequest {
                    model_id: DETECTOR.to_owned(),
                    image: Bytes::from(image.clone()),
                    confidence_threshold: Some(1.5),
                    ..pb::DetectRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            post(
                "/detect",
                &multipart_type(),
                &multipart(
                    "image",
                    "image/png",
                    &image,
                    &[("model_id", DETECTOR), ("confidence_threshold", "1.5")],
                ),
            ),
        ),
        (
            "an iou below 0",
            protobuf_request(
                "/detect",
                pb::DetectRequest {
                    model_id: DETECTOR.to_owned(),
                    image: Bytes::from(image.clone()),
                    iou_threshold: Some(-0.1),
                    ..pb::DetectRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            post(
                "/detect",
                &multipart_type(),
                &multipart(
                    "image",
                    "image/png",
                    &image,
                    &[("model_id", DETECTOR), ("iou_threshold", "-0.1")],
                ),
            ),
        ),
        (
            "max detections 0",
            protobuf_request(
                "/detect",
                pb::DetectRequest {
                    model_id: DETECTOR.to_owned(),
                    image: Bytes::from(image.clone()),
                    max_detections: Some(0),
                    ..pb::DetectRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            post(
                "/detect",
                &multipart_type(),
                &multipart(
                    "image",
                    "image/png",
                    &image,
                    &[("model_id", DETECTOR), ("max_detections", "0")],
                ),
            ),
        ),
        (
            "no detect image",
            protobuf_request(
                "/detect",
                pb::DetectRequest {
                    model_id: DETECTOR.to_owned(),
                    ..pb::DetectRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            post(
                "/detect",
                &multipart_type(),
                &multipart("other", "image/png", &image, &[("model_id", DETECTOR)]),
            ),
        ),
        (
            "an unknown response format (F6)",
            protobuf_request(
                "/stt",
                pb::TranscribeRequest {
                    model_id: RECOGNIZER.to_owned(),
                    file: Bytes::from(wav(16_000, 1)),
                    response_format: Some("xml".to_owned()),
                    ..pb::TranscribeRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            post(
                "/stt",
                &multipart_type(),
                &multipart(
                    "file",
                    "audio/wav",
                    &wav(16_000, 1),
                    &[("model_id", RECOGNIZER), ("response_format", "xml")],
                ),
            ),
        ),
        (
            "no audio file",
            protobuf_request(
                "/stt",
                pb::TranscribeRequest {
                    model_id: RECOGNIZER.to_owned(),
                    ..pb::TranscribeRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            post(
                "/stt",
                &multipart_type(),
                &multipart("other", "audio/wav", b"x", &[("model_id", RECOGNIZER)]),
            ),
        ),
        (
            "a shape that disagrees with the data (F4)",
            protobuf_request(
                "/infer",
                pb::InferRequest {
                    model_id: AFFINE.to_owned(),
                    input: Some(pb::Tensor {
                        dtype: "float32".to_owned(),
                        shape: vec![2, 2],
                        data: vec![1.0; 3],
                    }),
                }
                .encode_to_vec(),
                None,
            ),
            json_request(
                "/infer",
                &json!({"model_id": AFFINE, "input": {"dtype": "float32", "shape": [2, 2], "data": [1.0, 1.0, 1.0]}}),
            ),
        ),
        (
            "no input tensor",
            protobuf_request(
                "/infer",
                pb::InferRequest {
                    model_id: AFFINE.to_owned(),
                    input: None,
                }
                .encode_to_vec(),
                None,
            ),
            json_request("/infer", &json!({"model_id": AFFINE})),
        ),
        (
            "an unsupported voice (F7)",
            protobuf_request(
                "/tts",
                pb::SynthesizeRequest {
                    text: "hello".to_owned(),
                    model_id: SYNTHESIZER.to_owned(),
                    voice: Some("other".to_owned()),
                    ..pb::SynthesizeRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            json_request(
                "/tts",
                &json!({"text": "hello", "model_id": SYNTHESIZER, "voice": "other"}),
            ),
        ),
        (
            "empty text",
            protobuf_request(
                "/tts/stream",
                pb::SynthesizeRequest {
                    model_id: SYNTHESIZER.to_owned(),
                    ..pb::SynthesizeRequest::default()
                }
                .encode_to_vec(),
                None,
            ),
            json_request(
                "/tts/stream",
                &json!({"text": " ", "model_id": SYNTHESIZER}),
            ),
        ),
    ];
    for (name, protobuf, twin) in rows {
        let (protobuf, twin) = (send(&app, protobuf).await, send(&app, twin).await);
        assert!(!twin.status.is_success(), "{name}: the twin succeeded");
        let code = twin.json()["code"].as_str().expect("code").to_owned();
        assert_problem(&protobuf, twin.status, &code);
    }
}

/// T-WIRE-04 (F1) and T-WIRE-09: a body that is not a message is 400 on
/// every route, and the wire metric counts decoded and rejected bodies.
#[tokio::test]
async fn undecodable_bodies_are_invalid_input_and_counted() {
    let app = app();
    load(&app, CLASSIFIER).await;
    let before = wire_count(&app, "classify", "rejected").await;
    for path in [
        "/classify",
        "/detect",
        "/stt",
        "/infer",
        "/tts",
        "/tts/stream",
        "/api/v1/stt",
    ] {
        let truncated = classify_message(&[png(8, 8, 1)], None);
        let truncated = truncated[..truncated.len() - 1].to_vec();
        let reply = send(&app, protobuf_request(path, truncated, None)).await;
        assert_problem(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    assert!(wire_count(&app, "classify", "rejected").await > before);
    let before = wire_count(&app, "classify", "decoded").await;
    let ok = send(
        &app,
        protobuf_request("/classify", classify_message(&[png(8, 8, 2)], None), None),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert!(wire_count(&app, "classify", "decoded").await > before);
}

/// The `wire_requests_total` sample for a classify outcome on the protobuf wire.
async fn wire_count(app: &Router, route: &str, outcome: &str) -> u64 {
    let request = Request::builder()
        .uri("/metrics")
        .body(Body::empty())
        .expect("request");
    let text = String::from_utf8(send(app, request).await.body.to_vec()).expect("utf-8");
    text.lines()
        .find(|line| {
            line.starts_with("wire_requests_total{")
                && line.contains(&format!("route=\"{route}\""))
                && line.contains(&format!("outcome=\"{outcome}\""))
                && line.contains("wire=\"protobuf\"")
        })
        .and_then(|line| line.rsplit(' ').next())
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// T-WIRE-05 (F8): a protobuf body above the configured limit is 413.
#[tokio::test]
async fn an_oversize_protobuf_body_is_payload_too_large() {
    let mut config = engine_config::config();
    config.max_body_bytes = 2_048;
    let app = router(&build_state(config).expect("state"));
    let body = classify_message(&[vec![1_u8; 4_096]], None);
    let reply = send(&app, protobuf_request("/classify", body, None)).await;
    assert_problem(&reply, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
}
