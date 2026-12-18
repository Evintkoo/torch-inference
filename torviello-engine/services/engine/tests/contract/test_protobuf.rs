// Copyright (c) 2026 Torviello.
//! T-WIRE-02, 03, 06, 07: the `torviello.v1` protobuf wire on every inference
//! route, against the real router and the bundled traced models (no mocks).
//! Each result is compared with the JSON or multipart twin of the same request.
#![cfg(feature = "torchscript")]

use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode};
use prost::Message;
use serde_json::{Value, json};

use torviello_engine::api::wire::pb;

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
    PROTOBUF, Reply, SYNTHESIZER, classify_message, json_request, png, protobuf_request, send,
};

fn decoded<M: Message + Default>(reply: &Reply) -> M {
    assert_eq!(reply.content_type(), PROTOBUF, "status {}", reply.status);
    M::decode(reply.body.clone()).expect("protobuf body")
}

fn with_accept(mut request: Request<Body>, accept: &str) -> Request<Body> {
    request
        .headers_mut()
        .insert("accept", accept.parse().expect("accept"));
    request
}

#[allow(clippy::cast_possible_truncation)]
fn json_f32(value: &Value) -> f32 {
    value.as_f64().expect("number") as f32
}

fn assert_meta(meta: Option<&pb::Meta>, json: &Value, model_id: &str) {
    let meta = meta.expect("meta");
    assert_eq!(meta.model_id, model_id);
    assert_eq!(meta.version, json["meta"]["version"]);
    assert_eq!(meta.backend, json["meta"]["backend"]);
    assert_ne!(meta.request_id, "");
}

/// T-WIRE-03 (classify) and T-WIRE-02: equal results; `Accept` picks the wire.
#[tokio::test]
async fn classify_answers_the_same_on_both_wires_and_negotiates_the_response() {
    let app = app();
    load(&app, CLASSIFIER).await;
    let images = vec![png(32, 32, 1), png(48, 40, 2)];
    let twin = send(
        &app,
        post("/classify", &multipart_type(), &classify_body(&images)),
    )
    .await;
    assert_eq!(twin.status, StatusCode::OK);
    let json = twin.json();

    let reply = send(
        &app,
        protobuf_request("/classify", classify_message(&images, None), None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    let message: pb::ClassifyResponse = decoded(&reply);
    assert_eq!(message.data.len(), 2);
    for (classification, expected) in message
        .data
        .iter()
        .zip(json["data"].as_array().expect("data"))
    {
        assert_eq!(u64::from(classification.index), expected["index"]);
        let predictions = expected["predictions"].as_array().expect("predictions");
        assert_eq!(classification.predictions.len(), predictions.len());
        for (prediction, expected) in classification.predictions.iter().zip(predictions) {
            assert_eq!(prediction.label, expected["label"]);
            assert_eq!(
                prediction.score.to_bits(),
                json_f32(&expected["score"]).to_bits()
            );
        }
    }
    assert_meta(message.meta.as_ref(), &json, CLASSIFIER);

    // The same protobuf request, JSON asked for: JSON.
    let asked_json = send(
        &app,
        protobuf_request(
            "/classify",
            classify_message(&images, None),
            Some("application/json"),
        ),
    )
    .await;
    assert_eq!(asked_json.content_type(), "application/json");
    assert_eq!(asked_json.json()["data"], json["data"]);

    // A multipart request that asks for protobuf gets protobuf.
    let asked_protobuf = send(
        &app,
        with_accept(
            post("/classify", &multipart_type(), &classify_body(&images)),
            "application/x-protobuf",
        ),
    )
    .await;
    assert_eq!(
        decoded::<pb::ClassifyResponse>(&asked_protobuf).data,
        message.data
    );

    // T-WIRE-07: the versioned alias is the same handler.
    let alias = send(
        &app,
        protobuf_request("/api/v1/classify", classify_message(&images, None), None),
    )
    .await;
    assert_eq!(decoded::<pb::ClassifyResponse>(&alias).data, message.data);
}

/// T-WIRE-06: a request built byte by byte from the published field numbers
/// (no generated code) is the request the engine answers.
#[tokio::test]
async fn a_hand_encoded_classify_request_matches_the_published_field_numbers() {
    fn varint(mut value: u64, out: &mut Vec<u8>) {
        while value >= 0x80 {
            out.push(u8::try_from(value & 0x7f).expect("seven bits") | 0x80);
            value >>= 7;
        }
        out.push(u8::try_from(value).expect("seven bits"));
    }
    fn length_delimited(field: u64, bytes: &[u8], out: &mut Vec<u8>) {
        varint(field << 3 | 2, out);
        varint(u64::try_from(bytes.len()).expect("length"), out);
        out.extend_from_slice(bytes);
    }
    let app = app();
    load(&app, CLASSIFIER).await;
    let image = png(24, 24, 9);
    let mut body = Vec::new();
    length_delimited(1, CLASSIFIER.as_bytes(), &mut body); // model_id
    length_delimited(2, &image, &mut body); // images
    varint(3 << 3, &mut body); // top_k, varint
    varint(2, &mut body);

    let by_hand = send(&app, protobuf_request("/classify", body, None)).await;
    let generated = send(
        &app,
        protobuf_request("/classify", classify_message(&[image], Some(2)), None),
    )
    .await;
    let by_hand: pb::ClassifyResponse = decoded(&by_hand);
    assert_eq!(by_hand.data[0].predictions.len(), 2);
    assert_eq!(
        by_hand.data,
        decoded::<pb::ClassifyResponse>(&generated).data
    );
}

/// T-WIRE-03 (detect).
#[tokio::test]
async fn detect_answers_the_same_on_both_wires() {
    let app = app();
    load(&app, DETECTOR).await;
    let image = png(64, 48, 3);
    let twin = send(
        &app,
        post(
            "/detect",
            &multipart_type(),
            &multipart(
                "image",
                "image/png",
                &image,
                &[("model_id", DETECTOR), ("confidence_threshold", "0.1")],
            ),
        ),
    )
    .await;
    assert_eq!(twin.status, StatusCode::OK);
    let json = twin.json();
    let request = pb::DetectRequest {
        model_id: DETECTOR.to_owned(),
        image: Bytes::from(image),
        confidence_threshold: Some(0.1),
        ..pb::DetectRequest::default()
    };
    let reply = send(
        &app,
        protobuf_request("/detect", request.encode_to_vec(), None),
    )
    .await;
    let message: pb::DetectResponse = decoded(&reply);
    let data = message.data.expect("data");
    assert_eq!(
        u64::from(data.detection_count),
        json["data"]["detection_count"]
    );
    let expected = json["data"]["detections"].as_array().expect("detections");
    assert_eq!(data.detections.len(), expected.len());
    for (detection, expected) in data.detections.iter().zip(expected) {
        assert_eq!(u64::from(detection.class_id), expected["class_id"]);
        assert_eq!(detection.label, expected["label"]);
        assert_eq!(
            detection.confidence.to_bits(),
            json_f32(&expected["confidence"]).to_bits()
        );
        let bounds = detection.r#box.as_ref().expect("box");
        let boxed = &expected["box"];
        for (actual, name) in [
            (bounds.x, "x"),
            (bounds.y, "y"),
            (bounds.width, "width"),
            (bounds.height, "height"),
        ] {
            assert_eq!(actual.to_bits(), json_f32(&boxed[name]).to_bits(), "{name}");
        }
    }
    assert_meta(message.meta.as_ref(), &json, DETECTOR);
}

/// T-WIRE-03 (stt): the envelope, and `response_format` "text" on protobuf.
#[tokio::test]
async fn transcribe_answers_the_same_on_both_wires() {
    let app = app();
    load(&app, RECOGNIZER).await;
    let audio = wav(16_000, 1);
    let twin = send(
        &app,
        post(
            "/stt",
            &multipart_type(),
            &multipart("file", "audio/wav", &audio, &[("model_id", RECOGNIZER)]),
        ),
    )
    .await;
    assert_eq!(twin.status, StatusCode::OK);
    let json = twin.json();
    let mut request = pb::TranscribeRequest {
        model_id: RECOGNIZER.to_owned(),
        file: Bytes::from(audio),
        ..pb::TranscribeRequest::default()
    };
    let reply = send(
        &app,
        protobuf_request("/stt", request.encode_to_vec(), None),
    )
    .await;
    let message: pb::TranscribeResponse = decoded(&reply);
    let transcript = message.data.expect("data");
    assert_eq!(transcript.text, json["data"]["text"]);
    assert_eq!(transcript.language, json["data"]["language"]);
    assert_eq!(transcript.duration_ms, json["data"]["duration_ms"]);
    assert_meta(message.meta.as_ref(), &json, RECOGNIZER);

    request.response_format = Some("text".to_owned());
    let text = send(
        &app,
        protobuf_request("/stt", request.encode_to_vec(), None),
    )
    .await;
    assert_eq!(text.content_type(), "text/plain; charset=utf-8");
    assert_eq!(text.body, transcript.text.as_bytes());
}

/// T-WIRE-03 (infer): exact floats and shape on both wires.
#[tokio::test]
async fn infer_answers_the_same_on_both_wires() {
    let app = app();
    load(&app, AFFINE).await;
    let data = [0.0_f32, 1.0, 2.0, -1.0, 0.5, 4.0];
    let twin = send(
        &app,
        json_request(
            "/infer",
            &json!({"model_id": AFFINE, "input": {"dtype": "float32", "shape": [2, 3], "data": data}}),
        ),
    )
    .await;
    assert_eq!(twin.status, StatusCode::OK);
    let json = twin.json();
    let request = pb::InferRequest {
        model_id: AFFINE.to_owned(),
        input: Some(pb::Tensor {
            dtype: "float32".to_owned(),
            shape: vec![2, 3],
            data: data.to_vec(),
        }),
    };
    let reply = send(
        &app,
        protobuf_request("/infer", request.encode_to_vec(), None),
    )
    .await;
    let message: pb::InferResponse = decoded(&reply);
    let tensor = message.data.expect("data");
    assert_eq!(tensor.dtype, "float32");
    let shape: Vec<i64> = serde_json::from_value(json["data"]["shape"].clone()).expect("shape");
    assert_eq!(tensor.shape, shape);
    let expected: Vec<u32> = json["data"]["data"]
        .as_array()
        .expect("data")
        .iter()
        .map(|value| json_f32(value).to_bits())
        .collect();
    assert_eq!(
        tensor
            .data
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>(),
        expected
    );
    assert_meta(message.meta.as_ref(), &json, AFFINE);
}

/// T-WIRE-03 (tts): the same audio bytes and headers on both wires.
#[tokio::test]
async fn synthesis_answers_the_same_audio_on_both_wires() {
    let app = app();
    load(&app, SYNTHESIZER).await;
    for (path, format) in [("/tts", Some("wav")), ("/tts", None), ("/tts/stream", None)] {
        let mut body = json!({"text": "hello there", "model_id": SYNTHESIZER});
        if let Some(format) = format {
            body["format"] = json!(format);
        }
        let twin = send(&app, json_request(path, &body)).await;
        assert_eq!(twin.status, StatusCode::OK);
        let request = pb::SynthesizeRequest {
            text: "hello there".to_owned(),
            model_id: SYNTHESIZER.to_owned(),
            format: format.map(str::to_owned),
            ..pb::SynthesizeRequest::default()
        };
        let reply = send(
            &app,
            protobuf_request(
                path,
                request.encode_to_vec(),
                Some("application/x-protobuf"),
            ),
        )
        .await;
        assert_eq!(reply.status, StatusCode::OK, "{path} {format:?}");
        assert_eq!(
            reply.content_type(),
            twin.content_type(),
            "{path} {format:?}"
        );
        assert_eq!(reply.headers["x-sample-rate"], "24000");
        assert_eq!(reply.body, twin.body, "{path} {format:?}");
    }
}

/// T-TEN-01 (F8): `/infer` marks its input validated, so the model skips its
/// own input scan; the API boundary must therefore refuse a non-finite value.
/// Only the protobuf wire can carry NaN and infinity.
#[tokio::test]
async fn a_non_finite_infer_input_is_refused_at_the_api_boundary() {
    let app = app();
    load(&app, AFFINE).await;
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let request = pb::InferRequest {
            model_id: AFFINE.to_owned(),
            input: Some(pb::Tensor {
                dtype: "float32".to_owned(),
                shape: vec![1, 3],
                data: vec![1.0, bad, 2.0],
            }),
        };
        let reply = send(
            &app,
            protobuf_request("/infer", request.encode_to_vec(), Some("application/json")),
        )
        .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(reply.json()["code"], "invalid_input", "{bad}");
    }
}
