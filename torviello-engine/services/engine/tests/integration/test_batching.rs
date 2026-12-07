// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-BATCH-1..6, T-LOG-3, T-LOG-4, T-LOG-6: opt-in micro-batching for classify
//! (ticket 0065, L6, FR-6.1, FR-6.2; F2, F4). Real engine state, the bundled
//! classifier, the real pool, real timers; the only injected fault is the
//! forward function of T-BATCH-4 (a real panic on a real blocking thread).
#[path = "../support/engine_classify.rs"]
mod engine_classify;
#[path = "../support/engine_classify_request.rs"]
mod engine_classify_request;
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/engine_load.rs"]
mod engine_load;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use torviello_engine::AppError;
use torviello_engine::api::classify::prepared::{Prepared, infer_prepared, prepare_images};
use torviello_engine::api::classify::{Classification, Prediction};
use torviello_engine::api::{AppState, build_state, router};
use torviello_engine::runtime::batch::Batcher;
use torviello_engine::runtime::{ModelGuard, TensorInput, TensorOutput};

type Outcome = Result<Vec<Classification>, AppError>;

/// Relative tolerance of the parity gate (`T_PARITY`).
const T_PARITY: f32 = 5e-5;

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

    fn events(&self, name: &str) -> Vec<serde_json::Value> {
        let lines = self.0.lock().expect("lines");
        lines
            .iter()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|record| record["fields"]["event"] == name)
            .collect()
    }
}

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut lines = self.0.lock().expect("lines");
        lines.extend(String::from_utf8_lossy(buf).lines().map(str::to_owned));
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

/// Distinct images of several layouts; the first two are the same picture (a tie).
fn corpus() -> Vec<Bytes> {
    assert_eq!(
        fixtures::decoded_corpus().len(),
        5,
        "the shared fixture set"
    );
    [
        fixtures::png(64, 48),
        fixtures::png(64, 48),
        fixtures::jpeg(96, 96),
        fixtures::gray_png(40, 40),
        fixtures::rgba_png(33, 21),
        fixtures::png(32, 32),
        fixtures::png(500, 333),
        fixtures::jpeg(17, 230),
    ]
    .into_iter()
    .map(Bytes::from)
    .collect()
}

async fn engine(permits: usize, batch_max: usize, wait_us: u64, queue: usize) -> AppState {
    let mut config = engine_config::config();
    config.inference_permits = permits;
    config.inference_prepare_slots = permits;
    config.inference_batch_max = batch_max;
    config.inference_batch_wait_us = wait_us;
    config.inference_batch_queue = queue;
    let state = build_state(config).expect("state");
    engine_load::load(&router(&state), engine_classify::CLASSIFIER).await;
    until("the model is ready", || {
        state.models.acquire(engine_classify::CLASSIFIER).is_ok()
    })
    .await;
    state
}

fn model(state: &AppState) -> ModelGuard {
    state
        .models
        .acquire(engine_classify::CLASSIFIER)
        .expect("guard")
}

fn references(state: &AppState) -> usize {
    state
        .models
        .slot_state(engine_classify::CLASSIFIER)
        .expect("slot")
        .references
}

fn prepared(state: &AppState, images: &[Bytes]) -> Prepared {
    prepare_images(&model(state), images).expect("prepare")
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
fn close(left: &Prediction, right: &Prediction) -> bool {
    let scale = left
        .score
        .abs()
        .max(right.score.abs())
        .max(f32::MIN_POSITIVE);
    left.label == right.label && (left.score - right.score).abs() / scale <= T_PARITY
}

fn assert_parity(batched: &[Classification], single: &[Classification], context: &str) {
    assert_eq!(batched.len(), single.len(), "{context}: rows");
    for (row, (b, s)) in batched.iter().zip(single).enumerate() {
        assert_eq!(b.index, s.index, "{context}: index of row {row}");
        assert_eq!(b.predictions.len(), s.predictions.len(), "{context}: top_k");
        for (left, right) in b.predictions.iter().zip(&s.predictions) {
            assert!(
                close(left, right),
                "{context}: row {row}: {left:?} vs {right:?}"
            );
        }
    }
}

fn ok(outcome: Outcome) -> Vec<Classification> {
    outcome.expect("answered")
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// T-BATCH-1 (H3, FR-6.2, F4): eight concurrent requests share one forward and
/// each gets its own rows in order, ranked with its own `top_k`, within
/// `T_PARITY` of the single answer (ties, a two-image request, a batch of one).
#[tokio::test(flavor = "current_thread")]
async fn t_batch_1_batched_rows_match_single_requests_in_order() {
    let state = engine(1, 16, 0, 32).await;
    let batcher = Arc::clone(state.batcher.as_ref().expect("batcher"));
    let images = corpus();
    let groups: Vec<&[Bytes]> = vec![
        &images[0..1],
        &images[1..2],
        &images[2..4],
        &images[4..5],
        &images[5..6],
        &images[6..7],
        &images[7..8],
        &images[2..3],
    ];
    let top_ks = [1_u32, 2, 3, 5, 1, 4, 2, 3];
    let singles: Vec<_> = groups
        .iter()
        .zip(top_ks)
        .map(|(group, k)| {
            infer_prepared(&model(&state), &prepared(&state, group), k).expect("single")
        })
        .collect();
    let rows: usize = groups.iter().map(|group| group.len()).sum();
    let futures = groups.iter().zip(top_ks).map(|(group, k)| {
        let (guard, prepared) = (model(&state), prepared(&state, group));
        let batcher = Arc::clone(&batcher);
        async move { batcher.submit(guard, prepared, k).await }
    });
    let answers: Vec<Outcome> = futures_util::future::join_all(futures).await;
    assert_eq!(batcher.largest_batch(), rows, "one forward for every row");
    for (index, (answer, single)) in answers.into_iter().zip(&singles).enumerate() {
        assert_parity(&ok(answer), single, &format!("request {index}"));
    }
    assert!(
        torviello_engine::observability::metrics_endpoint().contains("batch_size_bucket"),
        "the batch_size histogram is exported"
    );
    // A batch of one is the single request.
    let alone = batcher
        .submit(model(&state), prepared(&state, &images[3..4]), 5)
        .await;
    let single =
        infer_prepared(&model(&state), &prepared(&state, &images[3..4]), 5).expect("single");
    assert_parity(&ok(alone), &single, "batch of one");
    assert_eq!(references(&state), 0);
}

/// T-BATCH-2 (M8, S4): a lone request is not held for the batch window; its
/// added latency (medians, real clock) stays within `wait_us / 1000 + 1.0` ms.
#[tokio::test(flavor = "current_thread")]
async fn t_batch_2_a_lone_request_waits_at_most_the_window_plus_a_millisecond() {
    let wait_us = 2_000;
    let state = engine(1, 8, wait_us, 8).await;
    let batcher = Arc::clone(state.batcher.as_ref().expect("batcher"));
    let images = corpus();
    let (mut single, mut through) = (Vec::new(), Vec::new());
    for _ in 0..15 {
        let (guard, input) = (model(&state), prepared(&state, &images[2..3]));
        let started = Instant::now();
        state
            .pool
            .run("classify", move || infer_prepared(&guard, &input, 5))
            .await
            .expect("single");
        single.push(started.elapsed().as_secs_f64() * 1_000.0);
        let (guard, input) = (model(&state), prepared(&state, &images[2..3]));
        let started = Instant::now();
        batcher.submit(guard, input, 5).await.expect("batched");
        through.push(started.elapsed().as_secs_f64() * 1_000.0);
    }
    let added = median(through) - median(single);
    eprintln!("T-BATCH-2 added latency of a lone request: {added:.3} ms");
    assert!(
        added <= f64::from(u32::try_from(wait_us).expect("small")) / 1_000.0 + 1.0,
        "{added}"
    );
}

/// T-BATCH-3 (FR-6.1, H7): `batch_max = 1` builds no batcher, so the 0060
/// path (and its allocation budgets, frozen in `request_path`) is untouched,
/// and the HTTP answer is the model's own, bit for bit.
#[tokio::test]
async fn t_batch_3_batch_max_one_bypasses_the_batcher() {
    let state = engine(2, 1, 0, 2).await;
    assert!(state.batcher.is_none());
    let images = corpus();
    let direct =
        infer_prepared(&model(&state), &prepared(&state, &images[2..4]), 3).expect("direct");
    let body = engine_classify::classify_body(&[images[2].to_vec(), images[3].to_vec()]);
    let response = tower::ServiceExt::oneshot(
        router(&state),
        engine_classify_request::classify_request(body),
    )
    .await
    .expect("response");
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    for (row, expected) in direct.iter().enumerate() {
        for (rank, prediction) in expected.predictions.iter().enumerate() {
            let got = &json["data"][row]["predictions"][rank];
            assert_eq!(got["label"], prediction.label.as_str());
            #[allow(clippy::cast_possible_truncation)]
            let score = got["score"].as_f64().expect("score") as f32;
            assert_eq!(score.to_bits(), prediction.score.to_bits());
        }
    }
}

fn boom(_: &ModelGuard, _: TensorInput<'_>) -> Result<TensorOutput, AppError> {
    panic!("forward crashed");
}

/// T-BATCH-4 (F-panic): a panicking forward answers every row's request 500
/// and releases the permit and every model reference; the batcher still serves
/// afterwards. A dropped request does not strand the batch.
#[tokio::test(flavor = "current_thread")]
async fn t_batch_4_a_panicking_forward_answers_every_request_and_releases_everything() {
    let state = engine(1, 8, 0, 32).await;
    let images = corpus();
    let pool = Arc::clone(&state.pool);
    let broken = Arc::new(
        Batcher::new(8, Duration::ZERO, 32)
            .expect("batcher")
            .with_pool(Arc::clone(&pool))
            .with_forward(boom),
    );
    let futures = (0..8).map(|index| {
        let (guard, input) = (model(&state), prepared(&state, &images[index..=index]));
        let broken = Arc::clone(&broken);
        async move { broken.submit(guard, input, 3).await }
    });
    for answer in futures_util::future::join_all(futures).await {
        assert!(matches!(answer, Err(AppError::Internal)), "{answer:?}");
    }
    until("everything is released", || {
        pool.in_flight() == 0 && references(&state) == 0
    })
    .await;
    // The real batcher on the same pool still answers.
    let healthy = Arc::clone(state.batcher.as_ref().expect("batcher"));
    ok(healthy
        .submit(model(&state), prepared(&state, &images[2..3]), 3)
        .await);

    // A dropped request: its row is discarded, the other is answered, nothing leaks.
    let held = pool.admit("classify").expect("permit");
    let first = tokio::spawn({
        let (healthy, guard, input) = (
            Arc::clone(&healthy),
            model(&state),
            prepared(&state, &images[2..3]),
        );
        async move { healthy.submit(guard, input, 3).await }
    });
    let second = tokio::spawn({
        let (healthy, guard, input) = (
            Arc::clone(&healthy),
            model(&state),
            prepared(&state, &images[3..4]),
        );
        async move { healthy.submit(guard, input, 3).await }
    });
    until("both are queued", || healthy.queued() == 2).await;
    first.abort();
    drop(held);
    ok(second.await.expect("joined"));
    until("everything is released", || {
        pool.in_flight() == 0 && references(&state) == 0
    })
    .await;
}

/// T-BATCH-5, T-LOG-4: a full queue sheds 429 at once, and logs one
/// `batch_shed` warning per second with the queue length.
#[tokio::test(flavor = "current_thread")]
async fn t_batch_5_a_full_queue_sheds_429_and_logs_once() {
    let lines = Lines::install();
    let state = engine(1, 2, 0, 1).await;
    let batcher = Arc::clone(state.batcher.as_ref().expect("batcher"));
    let images = corpus();
    let held = state.pool.admit("classify").expect("permit");
    let queued = tokio::spawn({
        let (batcher, guard, input) = (
            Arc::clone(&batcher),
            model(&state),
            prepared(&state, &images[2..3]),
        );
        async move { batcher.submit(guard, input, 3).await }
    });
    until("one request waits", || batcher.queued() == 1).await;
    for _ in 0..3 {
        let shed = batcher
            .submit(model(&state), prepared(&state, &images[3..4]), 3)
            .await;
        assert!(
            matches!(shed, Err(AppError::TooManyRequests { .. })),
            "{shed:?}"
        );
    }
    let events = lines.events("batch_shed");
    assert_eq!(events.len(), 1, "at most one per second: {events:?}");
    assert_eq!(events[0]["level"], "WARN");
    assert_eq!(events[0]["fields"]["queue_len"], 1);
    drop(held);
    ok(queued.await.expect("joined"));
    until("everything is released", || {
        state.pool.in_flight() == 0 && references(&state) == 0
    })
    .await;
}

/// T-BATCH-6 (M10): a batch of 8 against 8 single forwards, wall time. Only a
/// generous bound is asserted; the ratio is recorded for ticket 0065.
#[tokio::test]
async fn t_batch_6_a_batch_of_eight_is_not_slower_than_eight_singles_by_much() {
    let state = engine(1, 8, 0, 8).await;
    let images = corpus();
    let guard = model(&state);
    let singles: Vec<Prepared> = images
        .iter()
        .map(|image| prepare_images(&guard, std::slice::from_ref(image)).expect("one"))
        .collect();
    let all = prepare_images(&guard, &images).expect("eight");
    let time = |work: &dyn Fn()| {
        (0..3)
            .map(|_| {
                let started = Instant::now();
                work();
                started.elapsed().as_secs_f64() * 1_000.0
            })
            .fold(f64::INFINITY, f64::min)
    };
    let eight_singles = time(&|| {
        for one in &singles {
            infer_prepared(&guard, one, 5).expect("single");
        }
    });
    let batch = time(&|| {
        infer_prepared(&guard, &all, 5).expect("batch");
    });
    eprintln!(
        "T-BATCH-6 batch of 8: {batch:.1} ms, 8 singles: {eight_singles:.1} ms, ratio {:.2}",
        batch / eight_singles
    );
    assert!(batch <= eight_singles * 1.5, "{batch} vs {eight_singles}");
}

/// T-LOG-3: `batch_formed` is a debug event with size, `wait_us` and reason
/// (`full` when the batch reached `batch_max`, `timeout` when the window ended).
#[tokio::test(flavor = "current_thread")]
async fn t_log_3_batch_formed_names_size_wait_and_reason() {
    let lines = Lines::install();
    let state = engine(1, 3, 5_000, 16).await;
    let batcher = Arc::clone(state.batcher.as_ref().expect("batcher"));
    let images = corpus();
    for count in [3_usize, 2] {
        let futures = (0..count).map(|index| {
            let (guard, input) = (
                model(&state),
                prepared(&state, &images[index + 2..index + 3]),
            );
            let batcher = Arc::clone(&batcher);
            async move { batcher.submit(guard, input, 1).await }
        });
        for answer in futures_util::future::join_all(futures).await {
            ok(answer);
        }
    }
    let events: Vec<_> = lines
        .events("batch_formed")
        .into_iter()
        .filter(|record| {
            record["fields"]["size"]
                .as_u64()
                .is_some_and(|size| size >= 2)
        })
        .collect();
    let reasons: Vec<_> = events
        .iter()
        .map(|e| (e["fields"]["size"].as_u64(), e["fields"]["reason"].as_str()))
        .collect();
    assert!(reasons.contains(&(Some(3), Some("full"))), "{reasons:?}");
    assert!(reasons.contains(&(Some(2), Some("timeout"))), "{reasons:?}");
    assert!(
        events
            .iter()
            .all(|e| e["level"] == "DEBUG" && e["fields"]["wait_us"].is_u64())
    );
}

/// T-LOG-6: `stage_config` is one info event at startup with the stage settings.
#[tokio::test]
async fn t_log_6_stage_config_is_logged_once_at_startup() {
    let lines = Lines::install();
    let mut config = engine_config::config();
    config.inference_prepare_slots = 3;
    config.inference_batch_max = 5;
    config.inference_batch_wait_us = 777;
    config.inference_batch_queue = 5;
    build_state(config).expect("state");
    let events: Vec<_> = lines
        .events("stage_config")
        .into_iter()
        .filter(|record| record["fields"]["batch_wait_us"] == 777)
        .collect();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["level"], "INFO");
    assert_eq!(events[0]["fields"]["prepare_slots"], 3);
    assert_eq!(events[0]["fields"]["batch_max"], 5);
}
