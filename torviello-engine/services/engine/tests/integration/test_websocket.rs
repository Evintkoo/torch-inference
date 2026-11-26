// Copyright (c) 2026 Torviello.
//! `torviello.v1` WebSocket sessions against the real engine process using a
//! real WebSocket client (no mocks). Models are the planted `TorchScript`
//! fixtures, executed by real libtorch.
#![cfg(feature = "torchscript")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

const SECRET: &str = "websocket-test-secret-0123456789-abcdefgh";
const MAX_FRAME: usize = 65_536;

struct Engine {
    child: Child,
    port: u16,
    root: PathBuf,
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn models_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models")
}

fn registry() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/model-registry.toml")
}

fn token() -> String {
    let claims =
        json!({"sub": "ws-test", "roles": ["operator", "inference"], "exp": 4_102_444_800_u64});
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token")
}

async fn start(limit: usize) -> Engine {
    start_with(limit, None).await
}

async fn start_with(limit: usize, ping_ms: Option<u64>) -> Engine {
    start_with_env(limit, ping_ms, &[]).await
}

async fn start_with_env(limit: usize, ping_ms: Option<u64>, env: &[(&str, &str)]) -> Engine {
    let port = TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    let root = std::env::temp_dir().join(format!("torviello-ws-{port}"));
    std::fs::create_dir_all(&root).expect("dir");
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-engine"));
    if let Some(millis) = ping_ms {
        command.env("TORCH_WS_PING_INTERVAL_MS", millis.to_string());
    }
    command.envs(env.iter().copied());
    let child = command
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", models_root())
        .env("TORCH_MODEL_REGISTRY", registry())
        .env("TORCH_MAX_FRAME_BYTES", MAX_FRAME.to_string())
        .env("INFERENCE_MAX_QUEUE_DEPTH", limit.to_string())
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", root.display()),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let engine = Engine { child, port, root };
    for _ in 0..100 {
        if reqwest::get(format!("http://127.0.0.1:{port}/health/live"))
            .await
            .is_ok()
        {
            return engine;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine did not start");
}

async fn load(engine: &Engine, model: &str) {
    let response = reqwest::Client::new()
        .post(format!(
            "http://127.0.0.1:{}/models/{model}/load",
            engine.port
        ))
        .bearer_auth(token())
        .send()
        .await
        .expect("load");
    assert_eq!(response.status(), 202, "{model}");
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect(engine: &Engine, path: &str) -> Socket {
    let mut request = format!("ws://127.0.0.1:{}{path}", engine.port)
        .into_client_request()
        .expect("request");
    request.headers_mut().insert(
        "sec-websocket-protocol",
        "torviello.v1".parse().expect("header"),
    );
    request.headers_mut().insert(
        "authorization",
        format!("Bearer {}", token()).parse().expect("header"),
    );
    let (socket, response) = tokio_tungstenite::connect_async(request)
        .await
        .expect("upgrade");
    assert_eq!(response.headers()["sec-websocket-protocol"], "torviello.v1");
    socket
}

async fn send(socket: &mut Socket, value: &Value) {
    socket
        .send(Message::Text(value.to_string().into()))
        .await
        .expect("send");
}

async fn next_json(socket: &mut Socket) -> Value {
    loop {
        match tokio::time::timeout(Duration::from_secs(10), socket.next())
            .await
            .expect("timely frame")
        {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(text.as_str()).expect("json");
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            other => panic!("expected a text frame, got {other:?}"),
        }
    }
}

async fn expect_close(socket: &mut Socket, code: u16) {
    loop {
        match tokio::time::timeout(Duration::from_secs(10), socket.next())
            .await
            .expect("timely close")
        {
            Some(Ok(Message::Close(Some(frame)))) => {
                assert_eq!(u16::from(frame.code), code, "{}", frame.reason);
                return;
            }
            Some(Ok(Message::Text(_) | Message::Ping(_) | Message::Pong(_))) => {}
            other => panic!("expected close {code}, got {other:?}"),
        }
    }
}

fn wav(seconds: f32) -> Vec<u8> {
    let frames = (16_000.0 * seconds) as usize;
    let mut data: Vec<u8> = Vec::new();
    for index in 0..frames {
        let sample = (((index as f32) / 20.0).sin() * 8000.0) as i16;
        data.extend_from_slice(&sample.to_le_bytes());
    }
    let length = u32::try_from(data.len()).expect("length");
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(36 + length).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&16_000_u32.to_le_bytes());
    out.extend_from_slice(&32_000_u32.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&data);
    out
}

fn png(color: [u8; 3]) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(64, 64, image::Rgb(color));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

#[tokio::test]
async fn an_audio_session_returns_a_transcript_with_the_client_id_and_correlation_id() {
    let engine = start(8).await;
    load(&engine, "engine-demo-stt").await;
    let mut socket = connect(&engine, "/ws/audio").await;
    send(
        &mut socket,
        &json!({"v": 1, "type": "config", "id": "c1", "model_id": "engine-demo-stt"}),
    )
    .await;
    let ready = next_json(&mut socket).await;
    assert_eq!(ready["type"], "ready", "{ready}");
    assert_eq!(ready["id"], "c1");
    let correlation = ready["correlation_id"]
        .as_str()
        .expect("correlation")
        .to_owned();
    assert!(!correlation.is_empty());

    for index in 0..2 {
        let id = format!("a{index}");
        send(
            &mut socket,
            &json!({"v": 1, "type": "audio", "id": id, "data": STANDARD.encode(wav(0.5))}),
        )
        .await;
        let reply = next_json(&mut socket).await;
        assert_eq!(reply["type"], "transcript", "{reply}");
        assert_eq!(reply["id"], id);
        assert_eq!(reply["text"], "hi yo");
        assert_eq!(reply["language"], "en");
        assert_eq!(reply["duration_ms"], 500);
        assert_eq!(
            reply["correlation_id"], correlation,
            "same connection, same correlation id"
        );
    }
    send(&mut socket, &json!({"v": 1, "type": "ping", "id": "p"})).await;
    let pong = next_json(&mut socket).await;
    assert_eq!(
        (pong["type"].as_str(), pong["id"].as_str()),
        (Some("pong"), Some("p"))
    );
    send(&mut socket, &json!({"v": 1, "type": "close"})).await;
    expect_close(&mut socket, 1000).await;
}

#[tokio::test]
async fn image_sessions_classify_and_detect() {
    let engine = start(8).await;
    load(&engine, "engine-demo-torchscript").await;
    load(&engine, "engine-demo-detector").await;
    let mut classify = connect(&engine, "/ws/classify").await;
    send(
        &mut classify,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-torchscript"}),
    )
    .await;
    assert_eq!(next_json(&mut classify).await["type"], "ready");
    send(&mut classify, &json!({"v": 1, "type": "image", "id": "i1", "top_k": 2, "data": STANDARD.encode(png([255, 0, 0]))})).await;
    let reply = next_json(&mut classify).await;
    assert_eq!(reply["type"], "classification", "{reply}");
    assert_eq!(reply["predictions"][0]["label"], "red");
    assert_eq!(
        reply["predictions"].as_array().expect("predictions").len(),
        2
    );

    let mut detect = connect(&engine, "/ws/detect").await;
    send(
        &mut detect,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-detector"}),
    )
    .await;
    assert_eq!(next_json(&mut detect).await["type"], "ready");
    send(
        &mut detect,
        &json!({"v": 1, "type": "image", "id": "d1", "data": STANDARD.encode(png([1, 2, 3]))}),
    )
    .await;
    let reply = next_json(&mut detect).await;
    assert_eq!(reply["type"], "detections", "{reply}");
    assert_eq!(reply["detection_count"], 2);
    assert_eq!(reply["detections"][0]["label"], "square");
}

#[tokio::test]
async fn request_level_errors_keep_the_session_open_and_protocol_violations_close_it() {
    let engine = start(8).await;
    load(&engine, "engine-demo-stt").await;

    // Recoverable: bad base64, then a good message still works.
    let mut socket = connect(&engine, "/ws/audio").await;
    send(
        &mut socket,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-stt"}),
    )
    .await;
    next_json(&mut socket).await;
    send(
        &mut socket,
        &json!({"v": 1, "type": "audio", "id": "bad", "data": "***not base64***"}),
    )
    .await;
    let error = next_json(&mut socket).await;
    assert_eq!(
        (
            error["type"].as_str(),
            error["code"].as_str(),
            error["id"].as_str()
        ),
        (Some("error"), Some("invalid_input"), Some("bad"))
    );
    send(
        &mut socket,
        &json!({"v": 1, "type": "audio", "id": "ok", "data": STANDARD.encode(wav(0.2))}),
    )
    .await;
    assert_eq!(next_json(&mut socket).await["type"], "transcript");

    // Unloaded model at config time is an error frame, not a close.
    let mut cold = connect(&engine, "/ws/audio").await;
    send(
        &mut cold,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-affine"}),
    )
    .await;
    let error = next_json(&mut cold).await;
    assert_eq!(error["type"], "error");
    assert!(
        ["model.not_ready", "model.task_mismatch"]
            .contains(&error["code"].as_str().unwrap_or_default()),
        "{error}"
    );

    // Violations close with 4400.
    for frame in [
        "{not json".to_owned(),
        json!({"v": 2, "type": "config", "model_id": "engine-demo-stt"}).to_string(),
        json!({"v": 1, "type": "teleport"}).to_string(),
        json!({"v": 1, "type": "audio", "data": STANDARD.encode(wav(0.1))}).to_string(),
        json!({"v": 1, "type": "image", "data": "AA=="}).to_string(),
    ] {
        let mut violator = connect(&engine, "/ws/audio").await;
        violator
            .send(Message::Text(frame.clone().into()))
            .await
            .expect("send");
        let error = next_json(&mut violator).await;
        assert_eq!(error["type"], "error", "{frame}");
        expect_close(&mut violator, 4400).await;
    }
}

#[tokio::test]
async fn binary_and_oversize_frames_close_with_the_documented_codes() {
    let engine = start(8).await;
    let mut binary = connect(&engine, "/ws/audio").await;
    binary
        .send(Message::Binary(vec![1, 2, 3].into()))
        .await
        .expect("send");
    expect_close(&mut binary, u16::from(CloseCode::Unsupported)).await;

    let mut big = connect(&engine, "/ws/audio").await;
    big.send(Message::Text("x".repeat(MAX_FRAME + 1).into()))
        .await
        .expect("send");
    expect_close(&mut big, u16::from(CloseCode::Size)).await;
}

#[tokio::test]
async fn the_upgrade_requires_a_token_the_subprotocol_and_a_free_slot() {
    let engine = start(1).await;
    // No token: refused with 401 before the socket opens.
    let mut request = format!("ws://127.0.0.1:{}/ws/audio", engine.port)
        .into_client_request()
        .expect("request");
    request.headers_mut().insert(
        "sec-websocket-protocol",
        "torviello.v1".parse().expect("header"),
    );
    let error = tokio_tungstenite::connect_async(request)
        .await
        .expect_err("refused");
    assert!(error.to_string().contains("401"), "{error}");
    // No subprotocol: 400.
    let mut request = format!("ws://127.0.0.1:{}/ws/audio", engine.port)
        .into_client_request()
        .expect("request");
    request.headers_mut().insert(
        "authorization",
        format!("Bearer {}", token()).parse().expect("header"),
    );
    let error = tokio_tungstenite::connect_async(request)
        .await
        .expect_err("refused");
    assert!(error.to_string().contains("400"), "{error}");
    // One slot: the second concurrent session is refused with 503.
    let _first = connect(&engine, "/ws/audio").await;
    let mut request = format!("ws://127.0.0.1:{}/ws/audio", engine.port)
        .into_client_request()
        .expect("request");
    request.headers_mut().insert(
        "sec-websocket-protocol",
        "torviello.v1".parse().expect("header"),
    );
    request.headers_mut().insert(
        "authorization",
        format!("Bearer {}", token()).parse().expect("header"),
    );
    let error = tokio_tungstenite::connect_async(request)
        .await
        .expect_err("refused");
    assert!(error.to_string().contains("503"), "{error}");
}

#[tokio::test]
async fn a_client_that_never_answers_pings_is_closed_as_going_away() {
    let engine = start_with(8, Some(200)).await;
    let mut socket = connect(&engine, "/ws/audio").await;
    // Do not read: no pong can be sent while the client is idle.
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    expect_close(&mut socket, u16::from(CloseCode::Away)).await;
}

#[tokio::test]
async fn a_responsive_client_stays_connected_across_many_pings() {
    let engine = start_with(8, Some(200)).await;
    load(&engine, "engine-demo-stt").await;
    let mut socket = connect(&engine, "/ws/audio").await;
    send(
        &mut socket,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-stt"}),
    )
    .await;
    assert_eq!(next_json(&mut socket).await["type"], "ready");
    // Keep reading for well over two ping intervals; the client library pongs.
    let deadline = tokio::time::Instant::now() + Duration::from_millis(1_500);
    while tokio::time::Instant::now() < deadline {
        let _ = tokio::time::timeout(Duration::from_millis(100), socket.next()).await;
    }
    send(
        &mut socket,
        &json!({"v": 1, "type": "ping", "id": "still-here"}),
    )
    .await;
    assert_eq!(next_json(&mut socket).await["id"], "still-here");
}

/// A classify carrying a large flat PNG: seconds of decode on the inference
/// pool in a debug build, so it holds a permit while the test runs.
async fn slow_classify(port: u16) -> u16 {
    let image = image::RgbImage::from_pixel(4_000, 4_000, image::Rgb([200, 30, 30]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("png");
    let boundary = "torviello-ws-shed";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"images\"; filename=\"big.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(&png.into_inner());
    body.extend_from_slice(
        format!(
            "\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\nengine-demo-torchscript\r\n--{boundary}--\r\n"
        )
        .as_bytes(),
    );
    reqwest::Client::new()
        .post(format!("http://127.0.0.1:{port}/classify"))
        .bearer_auth(token())
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .expect("slow classify")
        .status()
        .as_u16()
}

/// T-SHED-2 (H2, FR2): WebSocket media goes through the same bounded pool. With
/// its only permit busy, an image message is answered with an `error` message
/// coded `rate_limited` and the session stays open for the next message.
#[tokio::test]
async fn a_media_message_is_shed_with_rate_limited_while_every_permit_is_busy() {
    let engine = start_with_env(8, None, &[("TORCH_INFERENCE_PERMITS", "1")]).await;
    load(&engine, "engine-demo-torchscript").await;
    let mut socket = connect(&engine, "/ws/classify").await;
    send(
        &mut socket,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-torchscript"}),
    )
    .await;
    assert_eq!(next_json(&mut socket).await["type"], "ready");
    let slow = tokio::spawn(slow_classify(engine.port));
    let image = STANDARD.encode(png([255, 0, 0]));
    let mut shed = None;
    for attempt in 0..200 {
        send(
            &mut socket,
            &json!({"v": 1, "type": "image", "id": format!("i{attempt}"), "data": image}),
        )
        .await;
        let reply = next_json(&mut socket).await;
        if reply["type"] == "error" {
            shed = Some(reply);
            break;
        }
        assert_eq!(reply["type"], "classification", "{reply}");
        if slow.is_finished() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let shed = shed.expect("a message sent while the slow classify held the permit is shed");
    assert_eq!(shed["code"], "rate_limited", "{shed}");
    assert_eq!(slow.await.expect("join"), 200);
    send(
        &mut socket,
        &json!({"v": 1, "type": "image", "id": "after", "data": image}),
    )
    .await;
    let reply = next_json(&mut socket).await;
    assert_eq!(
        reply["type"], "classification",
        "the session stays open: {reply}"
    );
}
