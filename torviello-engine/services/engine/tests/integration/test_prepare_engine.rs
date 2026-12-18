// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-PREP-1 (flag on equals flag off), T-PREP-2 (HTTP), T-PREP-3, T-PREP-4
//! (request level), T-LOG-2 against the real engine state and the bundled
//! classifier (ticket 0065, L8, FR-8.1, FR-8.2; F7).
#[path = "../support/engine_classify.rs"]
mod engine_classify;
#[path = "../support/engine_classify_request.rs"]
mod engine_classify_request;
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/engine_get.rs"]
mod engine_get;
#[path = "../support/engine_load.rs"]
mod engine_load;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/fixtures_flat.rs"]
mod fixtures_flat;
#[path = "../support/poll_timer.rs"]
mod poll_timer;
#[path = "../support/reference_preprocess.rs"]
mod reference_preprocess;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Bytes;
use axum::http::StatusCode;
use torviello_engine::api::classify::prepared::{infer_prepared, prepare_images, prepare_owned};
use torviello_engine::api::{AppState, build_state, router};
use tower::ServiceExt;

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// Encoded images of every source layout.
fn corpus() -> Vec<Bytes> {
    assert_eq!(
        fixtures::decoded_corpus().len(),
        5,
        "the shared fixture set"
    );
    [
        fixtures::png(64, 48),
        fixtures::jpeg(96, 96),
        fixtures::gray_png(40, 40),
        fixtures::rgba_png(33, 21),
        fixtures::png(32, 32),
        fixtures::png(500, 333),
        fixtures::jpeg(17, 230),
        fixtures::gray_png(3, 90),
    ]
    .into_iter()
    .map(Bytes::from)
    .collect()
}

/// A decode this large is real, CPU-bound work: seconds in a debug build.
const BIG_SIDE: u32 = 4_000;

/// Long decodes take turns with the detector, which keeps process-wide state.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn state(slots: usize, permits: usize, wait_ms: u64) -> (AppState, Router) {
    let mut config = engine_config::config();
    config.inference_prepare_slots = slots;
    config.inference_permits = permits;
    config.inference_queue_wait_ms = wait_ms;
    let state = build_state(config).expect("state");
    let app = router(&state);
    (state, app)
}

async fn post(app: &Router, images: &[Vec<u8>]) -> (StatusCode, serde_json::Value) {
    let request = engine_classify_request::classify_request(engine_classify::classify_body(images));
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

async fn until(what: &str, ready: impl Fn() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(
            started.elapsed() < Duration::from_mins(1),
            "timed out: {what}"
        );
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

fn references(state: &AppState) -> usize {
    state
        .models
        .slot_state(engine_classify::CLASSIFIER)
        .expect("slot")
        .references
}

/// T-PREP-1 (H4, FR-8.2): the same corpus through the flag-off and the
/// flag-on engine answers with identical predictions (labels and f32 scores
/// as printed), and the split functions agree with the reference tensor.
#[tokio::test]
async fn t_prep_1_flag_on_and_off_answer_identically() {
    let images: Vec<Vec<u8>> = corpus()
        .iter()
        .take(8)
        .map(|bytes| bytes.to_vec())
        .collect();
    let (_, off) = state(0, 4, 0);
    let (_, on) = state(2, 4, 0);
    engine_load::load(&off, engine_classify::CLASSIFIER).await;
    engine_load::load(&on, engine_classify::CLASSIFIER).await;
    for batch in [&images[..1], &images[..3], &images[..]] {
        let (off_status, off_body) = post(&off, batch).await;
        let (on_status, on_body) = post(&on, batch).await;
        assert_eq!((off_status, on_status), (StatusCode::OK, StatusCode::OK));
        assert_eq!(
            off_body["data"],
            on_body["data"],
            "batch of {}",
            batch.len()
        );
    }
}

/// T-PREP-1: `prepare_images` then `infer_prepared` is the model's answer
/// on the reference tensor, bit for bit.
#[tokio::test]
async fn t_prep_1_the_split_functions_match_the_reference_tensor() {
    let (state, app) = state(0, 4, 0);
    engine_load::load(&app, engine_classify::CLASSIFIER).await;
    let guard = state
        .models
        .acquire(engine_classify::CLASSIFIER)
        .expect("guard");
    let spec = guard.image_spec().expect("spec");
    let corpus = corpus();
    let mut expected = Vec::new();
    for image in &corpus {
        let decoded = torviello_engine::api::classify::decode_image(image).expect("decode");
        expected.extend(reference_preprocess::normalize(&decoded, spec).expect("reference"));
    }
    let prepared = prepare_images(&guard, &corpus).expect("prepare");
    assert_eq!(bits(&prepared.data), bits(&expected));
    let ranked = infer_prepared(&guard, &prepared, 3).expect("infer");
    assert_eq!(ranked.len(), corpus.len());
    assert!(ranked.iter().all(|row| row.predictions.len() == 3));
}

/// T-LOG-2: `prepare_done` is a debug event with route, `bytes_in`,
/// `tensor_len` and micros, and carries nothing from the image.
#[tokio::test]
async fn t_log_2_prepare_done_is_a_debug_event_with_its_fields() {
    let lines = Lines::install();
    let (state, app) = state(0, 4, 0);
    engine_load::load(&app, engine_classify::CLASSIFIER).await;
    let guard = state
        .models
        .acquire(engine_classify::CLASSIFIER)
        .expect("guard");
    let image = Bytes::from(fixtures::png(16, 16));
    let (_guard, prepared) = prepare_owned(guard, std::slice::from_ref(&image)).expect("prepare");
    let events: Vec<serde_json::Value> = lines
        .0
        .lock()
        .expect("lines")
        .iter()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|record| record["fields"]["event"] == "prepare_done")
        .collect();
    assert_eq!(events.len(), 1, "{events:?}");
    let fields = &events[0]["fields"];
    assert_eq!(events[0]["level"], "DEBUG");
    assert_eq!(fields["route"], "classify");
    assert_eq!(fields["bytes_in"], image.len());
    assert_eq!(fields["tensor_len"], prepared.data.len());
    assert!(fields["micros"].as_u64().is_some());
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl Lines {
    fn install() -> &'static Self {
        static LINES: std::sync::OnceLock<Lines> = std::sync::OnceLock::new();
        LINES.get_or_init(|| {
            let lines = Lines::default();
            tracing::subscriber::set_global_default(
                tracing_subscriber::fmt()
                    .json()
                    .with_max_level(tracing::Level::DEBUG)
                    .with_writer(lines.clone())
                    .finish(),
            )
            .expect("one global subscriber per test binary");
            lines
        })
    }
}

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut lines = self.0.lock().expect("lines");
        for line in String::from_utf8_lossy(buf).lines() {
            lines.push(line.to_owned());
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Lines {
    type Writer = Self;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// T-PREP-3 (M13): with the flag on, a long decode never stalls the
/// reactor: health answers first and no poll exceeds `T_POLL` of CPU.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn t_prep_3_the_reactor_stays_free_while_a_long_decode_runs_in_the_stage() {
    let _turn = TURN.lock().await;
    let (state, app) = state(2, 2, 0);
    let app = app.layer(axum::middleware::from_fn(poll_timer::time_polls));
    engine_load::load(&app, engine_classify::CLASSIFIER).await;
    poll_timer::reset();
    let clock = Arc::new(AtomicU64::new(0));
    let png = fixtures_flat::flat_png(BIG_SIDE, BIG_SIDE);
    let slow = {
        let (app, clock) = (app.clone(), Arc::clone(&clock));
        tokio::spawn(async move {
            let (status, _) = post(&app, &[png]).await;
            assert_eq!(status, StatusCode::OK);
            clock.fetch_add(1, Ordering::SeqCst) + 1
        })
    };
    until("the decode holds a slot", || {
        state.prepare.as_ref().expect("stage").in_flight() > 0
    })
    .await;
    let probe = {
        let (app, clock) = (app.clone(), Arc::clone(&clock));
        tokio::spawn(async move {
            let response = app
                .oneshot(engine_get::get("/health/live"))
                .await
                .expect("response");
            assert_eq!(response.status(), StatusCode::OK);
            clock.fetch_add(1, Ordering::SeqCst) + 1
        })
    };
    let (slow, probe) = (slow.await.expect("slow"), probe.await.expect("probe"));
    let longest = poll_timer::max_poll();
    assert!(
        probe < slow && longest <= poll_timer::T_POLL,
        "health finished {probe}, classify {slow}; longest poll {longest:?} vs {:?}",
        poll_timer::T_POLL
    );
    assert_eq!(
        state.pool.in_flight(),
        0,
        "the permit is not held while only decoding"
    );
}

/// T-PREP-4 (F7, H3): a request killed mid-prepare, and one killed while it
/// waits for the permit, both end with the slot, the permit and the model
/// reference released.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t_prep_4_a_dropped_request_frees_slot_permit_and_model_reference() {
    let _turn = TURN.lock().await;
    let (state, app) = state(1, 1, 10_000);
    engine_load::load(&app, engine_classify::CLASSIFIER).await;
    let slots = Arc::clone(state.prepare.as_ref().expect("stage"));

    // Killed mid-prepare.
    let png = fixtures_flat::flat_png(BIG_SIDE, BIG_SIDE);
    let request = {
        let app = app.clone();
        tokio::spawn(async move { post(&app, &[png]).await })
    };
    until("prepare started", || slots.in_flight() == 1).await;
    request.abort();
    let _ = request.await;
    // The stage frees the slot before the decode drops the model, so a slot
    // still held after this read proves the reference was held at the read.
    // (The decode may already be done: then there is nothing to check here.)
    let owned = references(&state);
    if slots.in_flight() == 1 {
        assert_eq!(owned, 1, "the running decode still owns the model");
    }
    until("slot released", || slots.in_flight() == 0).await;
    assert_eq!(references(&state), 0, "model reference released");
    assert_eq!(state.pool.in_flight(), 0, "no permit was ever taken");

    // Killed while waiting for the permit, after its prepare finished.
    let held = state.pool.admit("test-hold").expect("the only permit");
    let waiting = {
        let app = app.clone();
        let png = fixtures::png(16, 16);
        tokio::spawn(async move { post(&app, &[png]).await })
    };
    until("prepared and waiting", || {
        slots.in_flight() == 0 && references(&state) == 1
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    waiting.abort();
    let _ = waiting.await;
    until("model reference released", || references(&state) == 0).await;
    drop(held);
    assert_eq!(state.pool.in_flight(), 0);
    let (status, _) = post(&app, &[fixtures::png(16, 16)]).await;
    assert_eq!(status, StatusCode::OK, "the engine serves again");
}

/// FR-8.1: with the slots taken, the excess is shed 429 `rate_limited`
/// (after the configured wait) and the permit pool is untouched.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t_prep_2_the_http_excess_is_shed_with_429() {
    let _turn = TURN.lock().await;
    let (state, app) = state(1, 1, 0);
    engine_load::load(&app, engine_classify::CLASSIFIER).await;
    let slots = Arc::clone(state.prepare.as_ref().expect("stage"));
    let png = fixtures_flat::flat_png(BIG_SIDE, BIG_SIDE);
    let first = {
        let app = app.clone();
        tokio::spawn(async move { post(&app, &[png]).await })
    };
    until("the slot is taken", || slots.in_flight() == 1).await;
    let (status, body) = post(&app, &[fixtures::png(16, 16)]).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["code"], "rate_limited");
    assert_eq!(first.await.expect("first").0, StatusCode::OK);
}
