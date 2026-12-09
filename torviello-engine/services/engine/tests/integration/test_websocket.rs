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

#[path = "../support/api_ws.rs"]
mod api_ws;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/fixtures_flat.rs"]
mod fixtures_flat;
#[path = "../support/process.rs"]
mod process;
#[path = "../support/ws_session.rs"]
mod ws_session;

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use ws_session::{
    Engine, MAX_FRAME, Socket, connect, load, next_json, png, send, start_with_env, token,
};

async fn start(limit: usize) -> Engine {
    start_with(limit, None).await
}

async fn start_with(limit: usize, ping_ms: Option<u64>) -> Engine {
    start_with_env(limit, ping_ms, &[]).await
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

/// The client's own control frames: a ping is answered with a pong carrying the
/// same bytes, and a close frame ends the session, which hands its slot back.
#[tokio::test]
async fn client_pings_are_answered_and_a_client_close_frees_the_slot() {
    let engine = start(1).await;
    let mut socket = connect(&engine, "/ws/audio").await;
    socket
        .send(Message::Ping(b"are-you-there".to_vec().into()))
        .await
        .expect("ping");
    loop {
        match tokio::time::timeout(Duration::from_secs(10), socket.next())
            .await
            .expect("timely pong")
        {
            Some(Ok(Message::Pong(payload))) => {
                assert_eq!(payload.as_ref(), b"are-you-there");
                break;
            }
            Some(Ok(Message::Ping(_))) => {}
            other => panic!("expected a pong, got {other:?}"),
        }
    }
    // Still the same open session: it answers a protocol ping too.
    send(&mut socket, &json!({"v": 1, "type": "ping", "id": "p1"})).await;
    assert_eq!(next_json(&mut socket).await["id"], "p1");

    socket.send(Message::Close(None)).await.expect("close");
    expect_end(&mut socket).await;
    // `start(1)` allows one session: a new one is admitted only once the slot is free.
    let mut next = None;
    for _ in 0..50 {
        next = api_ws::try_connect(&engine, "/ws/audio").await;
        if next.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(next.is_some(), "the slot was not released after the close");
}

async fn expect_end(socket: &mut Socket) {
    loop {
        match tokio::time::timeout(Duration::from_secs(10), socket.next())
            .await
            .expect("timely end")
        {
            Some(Ok(Message::Close(_)) | Err(_)) | None => return,
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            other => panic!("expected the session to end, got {other:?}"),
        }
    }
}

/// A client that resets the connection while its image is still being decoded
/// never gets the reply; the session ends and its slot is handed back.
#[tokio::test]
async fn a_reply_to_a_client_that_has_gone_ends_the_session() {
    let engine = start(1).await;
    load(&engine, "engine-demo-torchscript").await;
    let mut socket = connect(&engine, "/ws/classify").await;
    send(
        &mut socket,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-torchscript"}),
    )
    .await;
    assert_eq!(next_json(&mut socket).await["type"], "ready");
    // Tens of milliseconds of decode in a debug build, tens of KB on the wire.
    let slow = STANDARD.encode(fixtures_flat::flat_png(1_500, 1_500));
    assert!(
        slow.len() < MAX_FRAME,
        "the message must fit one frame: {}",
        slow.len()
    );
    send(&mut socket, &json!({"v": 1, "type": "image", "data": slow})).await;
    // Let the server take the message and start decoding before the reset;
    // a reset sooner would discard it unread.
    tokio::time::sleep(Duration::from_millis(30)).await;
    api_ws::reset_on_drop(&mut socket);
    drop(socket);

    let mut next = None;
    for _ in 0..300 {
        next = api_ws::try_connect(&engine, "/ws/classify").await;
        if next.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let mut next = next.expect("the abandoned session never released its slot");
    send(
        &mut next,
        &json!({"v": 1, "type": "config", "model_id": "engine-demo-torchscript"}),
    )
    .await;
    assert_eq!(
        next_json(&mut next).await["type"],
        "ready",
        "the engine still serves"
    );
}

/// A plain GET that is not an upgrade (and one that offers no subprotocol) is refused.
#[tokio::test]
async fn a_request_that_is_not_a_websocket_upgrade_is_refused() {
    let engine = start(8).await;
    let response = reqwest::Client::new()
        .get(format!("http://127.0.0.1:{}/ws/classify", engine.port))
        .bearer_auth(token())
        .send()
        .await
        .expect("get");
    assert_eq!(response.status(), 400);
    let problem: serde_json::Value =
        serde_json::from_str(&response.text().await.expect("body")).expect("problem");
    assert_eq!(problem["code"], "invalid_input");
}
