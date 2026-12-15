// Copyright (c) 2026 Torviello.
//! T-LOG-2: `prepare_owned` logs one `prepare_done` at debug with the route and
//! sizes and nothing about the content. In its own test binary: with other
//! tests of the classify path running in parallel in one process, the
//! thread-scoped subscriber here intermittently received no event (3 of 6 runs
//! of the shared binary), so this check runs alone where nothing else logs.
#![cfg(feature = "torchscript")]
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/engine_load.rs"]
mod engine_load;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;

use std::sync::{Arc, Mutex};

use image::{DynamicImage, ImageFormat};
use serde_json::Value;
use torviello_engine::api::classify::prepared::prepare_owned;
use torviello_engine::api::{build_state, router};

/// The bundled demo classifier (as `CLASSIFIER`).
const CLASSIFIER: &str = "engine-demo-torchscript";

fn png(width: u32, height: u32) -> Vec<u8> {
    fixtures_encode::encode(&DynamicImage::new_rgb8(width, height), ImageFormat::Png)
}

async fn app(prepare_slots: usize) -> torviello_engine::api::AppState {
    let mut config = engine_config::config();
    config.inference_prepare_slots = prepare_slots;
    let state = build_state(config).expect("state");
    engine_load::load(&router(&state), CLASSIFIER).await;
    state
}

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("sink").extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `prepare_owned` logs one `prepare_done` at debug naming the route, the
/// bytes in and the tensor length, and nothing about the content.
#[tokio::test]
async fn prepare_owned_logs_prepare_done_at_debug_with_its_sizes() {
    let state = app(2).await;
    let images: Vec<axum::body::Bytes> = [png(40, 30), png(8, 8)]
        .into_iter()
        .map(axum::body::Bytes::from)
        .collect();
    let sink = Sink::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer({
            let sink = sink.clone();
            move || sink.clone()
        })
        .finish();
    let guard = state.models.acquire(CLASSIFIER).expect("guard");
    let (_guard, prepared) = tracing::subscriber::with_default(subscriber, || {
        prepare_owned(guard, &images).expect("prepare")
    });
    let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
    let events: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("json line"))
        .filter(|record| record["fields"]["event"] == "prepare_done")
        .collect();
    assert_eq!(events.len(), 1, "{text}");
    let fields = &events[0]["fields"];
    assert_eq!(events[0]["level"], "DEBUG");
    assert_eq!(fields["route"], "classify");
    let bytes_in: usize = images.iter().map(axum::body::Bytes::len).sum();
    assert_eq!(fields["bytes_in"], bytes_in);
    assert_eq!(fields["tensor_len"], prepared.data.len());
    assert_eq!(prepared.data.len(), 2 * 3 * 32 * 32);
    assert!(fields["micros"].is_u64());
    // Q2: the two halves are reported and never exceed the whole.
    let (decode, resize) = (
        fields["decode_us"].as_u64().expect("decode_us"),
        fields["resize_us"].as_u64().expect("resize_us"),
    );
    assert!(decode + resize <= fields["micros"].as_u64().expect("micros"));
}
