// Copyright (c) 2026 Torviello.
//! T-HDR-1: the header `x-model-id` names the model a request was answered by.
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::admin::test_support::{Engine, linear};
#[cfg(feature = "torchscript")]
use crate::admin::test_support::{config_in, send};
#[cfg(feature = "torchscript")]
use crate::api::{build_state, router};
use crate::runtime::test_support::LINEAR_BODY;

const MODEL: &str = "Tensor_1.linear-x";
const BOUNDARY: &str = "b";

/// A multipart body with `model_id` and `file` under `field`.
fn form(field: &str, model: &str, file: &[u8]) -> (String, Vec<u8>) {
    let mut body = format!(
        "--{BOUNDARY}\r\ncontent-disposition: form-data; name=\"model_id\"\r\n\r\n{model}\r\n\
         --{BOUNDARY}\r\ncontent-disposition: form-data; name=\"{field}\"; filename=\"f\"\r\n\r\n"
    )
    .into_bytes();
    body.extend(file);
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").into_bytes());
    (format!("multipart/form-data; boundary={BOUNDARY}"), body)
}

fn json_body(body: &Value) -> (String, Vec<u8>) {
    ("application/json".to_owned(), body.to_string().into_bytes())
}

fn tensor(model: &str, shape: &[i64], data: &[f32]) -> (String, Vec<u8>) {
    let input = json!({"dtype": "float32", "shape": shape, "data": data});
    json_body(&json!({"model_id": model, "input": input}))
}

fn picture() -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(64, 64)
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("png");
    png.into_inner()
}

async fn answer(app: &Router, uri: &str, body: (String, Vec<u8>)) -> (StatusCode, Option<String>) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", body.0)
        .body(Body::from(body.1))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let named = response
        .headers()
        .get("x-model-id")
        .map(|value| value.to_str().expect("text").to_owned());
    let _ = response.into_body().collect().await;
    (status, named)
}

#[tokio::test]
async fn every_inference_route_names_the_model_once_it_is_resolved() {
    let engine = Engine::new("header");
    engine.offer("m.bin", LINEAR_BODY.as_bytes());
    let mut request = linear(MODEL, LINEAR_BODY.as_bytes());
    request["import_file"] = json!("m.bin");
    let (status, body) = engine.register(request).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let app = &engine.app;
    let picture = picture();

    // Not loaded: the request never got a model.
    let not_loaded = answer(app, "/classify", form("images", MODEL, &picture)).await;
    assert_eq!(not_loaded, (StatusCode::CONFLICT, None));
    let (status, body) = engine.load(MODEL).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");

    // A linear classifier takes no pictures and serves no other task: every
    // route refuses it, after it got hold of it.
    let named = Some(MODEL.to_owned());
    let speech = json_body(&json!({"model_id": MODEL, "text": "hi"}));
    for (uri, body, status) in [
        ("/classify", form("images", MODEL, &picture), 503),
        ("/api/v1/classify", form("images", MODEL, &picture), 503),
        ("/infer", tensor(MODEL, &[1, 2], &[1.0, 0.0]), 409),
        ("/detect", form("image", MODEL, &picture), 409),
        ("/stt", form("file", MODEL, b"wav"), 409),
        ("/tts", speech.clone(), 409),
        ("/tts/stream", speech, 409),
    ] {
        let (refused, header) = answer(app, uri, body).await;
        assert_eq!((refused.as_u16(), header), (status, named.clone()), "{uri}");
    }
    let unknown = answer(app, "/infer", tensor("unknown", &[1, 2], &[1.0, 0.0])).await;
    assert_eq!(unknown.1, None, "{unknown:?}");
    engine.clean();
}

#[cfg(feature = "torchscript")]
#[tokio::test]
async fn every_answer_names_the_model() {
    let engine = Engine::new("header-answers");
    let mut config = config_in(&engine.dir);
    config.model_registry = "../../config/model-registry.toml".to_owned();
    config.model_root = "../../models".to_owned();
    config.max_loaded_models = 8;
    config.max_body_bytes = 1 << 20;
    let app = &router(&build_state(config).expect("state"));
    for id in [
        "engine-demo-torchscript",
        "engine-demo-detector",
        "engine-demo-affine",
        "engine-demo-stt",
        "engine-demo-tts",
    ] {
        let (status, body) = send(app, "POST", &format!("/models/{id}/load"), None).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{id} {body}");
    }
    let picture = picture();
    let wav = crate::audio::wav_from_pcm16(&[0; 6_400], 16_000);
    let speech = json_body(&json!({"model_id": "engine-demo-tts", "text": "hello"}));
    for (uri, id, body) in [
        ("/classify", "engine-demo-torchscript", None),
        ("/detect", "engine-demo-detector", None),
        ("/stt", "engine-demo-stt", None),
        (
            "/infer",
            "engine-demo-affine",
            Some(tensor("engine-demo-affine", &[2, 3], &[1.0; 6])),
        ),
        ("/tts", "engine-demo-tts", Some(speech.clone())),
        ("/tts/stream", "engine-demo-tts", Some(speech)),
    ] {
        let body = body.unwrap_or_else(|| match uri {
            "/classify" => form("images", id, &picture),
            "/detect" => form("image", id, &picture),
            _ => form("file", id, &wav),
        });
        let answered = answer(app, uri, body).await;
        assert_eq!(answered, (StatusCode::OK, Some(id.to_owned())), "{uri}");
    }
    engine.clean();
}
