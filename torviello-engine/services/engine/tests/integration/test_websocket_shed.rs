// Copyright (c) 2026 Torviello.
//! T-SHED-2 (H2, FR2): WebSocket media goes through the same bounded pool as
//! HTTP, against the real engine process and a real WebSocket client.
#![cfg(feature = "torchscript")]
#[path = "../support/engine_classify.rs"]
mod engine_classify;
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
use serde_json::json;
use ws_session::{connect, load, next_json, png, send, start_with_env, token};

/// A classify carrying a large flat PNG: seconds of decode on the inference
/// pool in a debug build, so it holds a permit while the test runs. It can
/// itself be shed, when it arrives while a message holds the permit; it then
/// asks again.
async fn slow_classify(port: u16, body: Vec<u8>) -> u16 {
    loop {
        let status = reqwest::Client::new()
            .post(format!("http://127.0.0.1:{port}/classify"))
            .bearer_auth(token())
            .header(
                "content-type",
                format!(
                    "multipart/form-data; boundary={}",
                    engine_classify::BOUNDARY
                ),
            )
            .body(body.clone())
            .send()
            .await
            .expect("slow classify")
            .status()
            .as_u16();
        if status != 429 {
            return status;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// With its only permit busy, an image message is answered with an `error` message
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
    // Encoded here: it takes long enough to stall the messages below.
    let body = engine_classify::classify_body(&[fixtures_flat::flat_png(4_000, 4_000)]);
    let slow = tokio::spawn(slow_classify(engine.port, body));
    let image = STANDARD.encode(png([255, 0, 0]));
    let mut shed = None;
    // Until the slow classify is over, however long it takes to get there.
    for attempt in 0.. {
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
