// Copyright (c) 2026 Torviello.
//! `/detect` against a tiny `detr` model on the real ONNX Runtime: two identical
//! boxes, so the answer shows whether overlaps were removed.
use std::io::Cursor;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use prost::Message;
use serde_json::Value;
use tower::ServiceExt;

use crate::api::wire::pb;
use crate::api::{build_state, router};
use crate::asset::AssetStore;
use crate::runtime::test_support::{config, plant, scratch};

const BOUNDARY: &str = "torviello-detr-test";
const WARNING: &str = "iou_threshold is ignored: this model's boxes are not filtered for overlap";
const MODEL: &[u8] = include_bytes!("../../../tests/fixtures/tiny-detr.onnx");

fn app() -> Router {
    app_asking("")
}

fn app_asking(more: &str) -> Router {
    let dir = scratch("detr");
    let store = AssetStore::new(&dir.join("models"), 1_048_576).expect("store");
    plant(&store, "tiny-detr", MODEL);
    let entry = format!(
        "[[models]]\nid = \"tiny-detr\"\nversion = \"1.0.0\"\ncontent_hash = \"sha256:{}\"\n\
         source_url = \"https://models.example/m.onnx\"\ntask = \"detection\"\nformat = \"onnx\"\n\
         detector_output = \"detr\"\nlabels = [\"cat\", \"dog\"]\ninput_height = 32\ninput_width = 32\n{more}",
        "0".repeat(64)
    );
    std::fs::write(dir.join("registry.toml"), entry).expect("registry");
    let mut config = config();
    config.auth_enabled = false;
    config.timeout_ms = 30_000;
    config.max_body_bytes = 65_536;
    config.model_registry = dir.join("registry.toml").display().to_string();
    config.model_root = dir.join("models").display().to_string();
    router(&build_state(config).expect("state"))
}

async fn post(app: &Router, uri: &str, kind: &str, body: Vec<u8>) -> (StatusCode, Vec<u8>) {
    let request = Request::post(uri)
        .header("content-type", kind)
        .body(Body::from(body))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response.into_body().collect().await.expect("body");
    (status, bytes.to_bytes().to_vec())
}

fn png() -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::new(100, 50))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

fn multipart(fields: &[(&str, &str)]) -> Vec<u8> {
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"a.png\"\r\n\
         Content-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend(png());
    for (name, value) in [("model_id", "tiny-detr")].iter().chain(fields) {
        body.extend(
            format!(
                "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}"
            )
            .into_bytes(),
        );
    }
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").into_bytes());
    body
}

#[cfg(feature = "turbojpeg")]
fn multipart_of(image: &[u8], kind: &str) -> Vec<u8> {
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\ntiny-detr\r\n\
         --{BOUNDARY}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"a\"\r\n\
         Content-Type: {kind}\r\n\r\n"
    )
    .into_bytes();
    body.extend(image);
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").into_bytes());
    body
}

/// `/detect` reads a JPEG the way the model asks: half a file is refused where
/// libjpeg-turbo reads it, and taken by the engine's own decoder.
#[cfg(feature = "turbojpeg")]
#[tokio::test(flavor = "multi_thread")]
async fn a_pillow_detector_reads_a_jpeg_with_libjpeg_turbo() {
    let photo = include_bytes!("../../../tests/fixtures/pillow/photo.jpg");
    for (more, expected) in [
        ("", StatusCode::OK),
        ("resample = \"pillow\"\n", StatusCode::BAD_REQUEST),
    ] {
        let app = app_asking(more);
        let (status, _) = post(
            &app,
            "/models/tiny-detr/load",
            "application/json",
            Vec::new(),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let kind = format!("multipart/form-data; boundary={BOUNDARY}");
        let body = multipart_of(&photo[..photo.len() / 2], "image/jpeg");
        let (status, body) = post(&app, "/detect", &kind, body).await;
        assert_eq!(
            status,
            expected,
            "{more}: {}",
            String::from_utf8_lossy(&body)
        );
    }
}

async fn detect(app: &Router, fields: &[(&str, &str)]) -> Value {
    let kind = format!("multipart/form-data; boundary={BOUNDARY}");
    let (status, body) = post(app, "/detect", &kind, multipart(fields)).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    serde_json::from_slice(&body).expect("json")
}

async fn loaded() -> Router {
    let app = app();
    let (status, body) = post(
        &app,
        "/models/tiny-detr/load",
        "application/json",
        Vec::new(),
    )
    .await;
    let text = String::from_utf8_lossy(&body);
    assert_eq!(status, StatusCode::ACCEPTED, "{text}");
    app
}

#[tokio::test(flavor = "multi_thread")]
async fn overlapping_boxes_of_a_detr_model_are_kept() {
    let app = loaded().await;
    let answer = detect(&app, &[]).await;
    assert_eq!(answer["data"]["detection_count"], 2, "{answer}");
    let found = &answer["data"]["detections"];
    assert_eq!(found[0]["box"], found[1]["box"]);
    // Centre .5 .5, size .2 .4 on a 100 by 50 picture.
    for (side, pixels) in [("x", 40.0), ("y", 15.0), ("width", 20.0), ("height", 20.0)] {
        let value = found[0]["box"][side].as_f64().expect("number");
        assert!((value - pixels).abs() < 1e-4, "{side} {value}");
    }
    assert_eq!(answer["meta"]["warnings"], serde_json::json!([]));

    let capped = detect(&app, &[("max_detections", "1")]).await;
    assert_eq!(capped["data"]["detection_count"], 1);
    let sure = detect(&app, &[("confidence_threshold", "0.8")]).await;
    assert_eq!(sure["data"]["detection_count"], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_named_overlap_threshold_is_answered_with_a_warning_on_both_wires() {
    let app = loaded().await;
    let answer = detect(&app, &[("iou_threshold", "0.1")]).await;
    assert_eq!(answer["data"]["detection_count"], 2, "{answer}");
    assert_eq!(answer["meta"]["warnings"], serde_json::json!([WARNING]));

    let request = pb::DetectRequest {
        image: png().into(),
        model_id: "tiny-detr".to_owned(),
        iou_threshold: Some(0.1),
        ..Default::default()
    };
    let (status, body) = post(
        &app,
        "/detect",
        "application/x-protobuf",
        request.encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let answer = pb::DetectResponse::decode(body.as_slice()).expect("protobuf");
    assert_eq!(answer.data.expect("data").detection_count, 2);
    assert_eq!(answer.meta.expect("meta").warnings, [WARNING]);
}
