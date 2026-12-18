// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! AC-ENG-28 / ENG-022: inference never runs on a reactor thread, health
//! answers while a long inference is running (T-REACT-*, T-PROBE-1; H1, F1).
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
#[path = "../support/engine_multipart.rs"]
mod engine_multipart;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/fixtures_flat.rs"]
mod fixtures_flat;
#[path = "../support/poll_timer.rs"]
mod poll_timer;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use torviello_engine::runtime::pool::InferencePool;
use tower::ServiceExt;

/// A decode this large is real, CPU-bound work: seconds in a debug build.
const BIG_SIDE: u32 = 4_000;

async fn status(app: &axum::Router, request: Request<Body>) -> StatusCode {
    app.clone()
        .oneshot(request)
        .await
        .expect("response")
        .status()
}

/// Send one slow request and, once it holds an inference permit (or after 2 s
/// when it never takes one), one health probe, on a runtime with a single
/// worker, so a handler that blocks its poll stalls the probe too. Returns the
/// order in which they finished (1 = first).
async fn slow_then_probe(
    app: axum::Router,
    pool: &InferencePool,
    slow_request: Request<Body>,
) -> (u64, u64) {
    let clock = Arc::new(AtomicU64::new(0));
    let slow = {
        let (app, clock) = (app.clone(), Arc::clone(&clock));
        tokio::spawn(async move {
            let code = status(&app, slow_request).await;
            assert_eq!(code, StatusCode::OK);
            clock.fetch_add(1, Ordering::SeqCst) + 1
        })
    };
    let waited = std::time::Instant::now();
    while pool.in_flight() == 0 && waited.elapsed() < std::time::Duration::from_secs(2) {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    let probe = {
        let (app, clock) = (app.clone(), Arc::clone(&clock));
        tokio::spawn(async move {
            let code = status(&app, engine_get::get("/health/live")).await;
            assert_eq!(code, StatusCode::OK);
            clock.fetch_add(1, Ordering::SeqCst) + 1
        })
    };
    (slow.await.expect("slow"), probe.await.expect("probe"))
}

/// H1 for one route: load `model`, send `request`, and require that health
/// finished first and that no poll of either request future ran over `T_POLL`.
async fn assert_off_reactor(route: &str, model: &str, request: Request<Body>) {
    let state = torviello_engine::api::build_state(engine_config::config()).expect("state");
    let app = torviello_engine::api::router(&state)
        .layer(axum::middleware::from_fn(poll_timer::time_polls));
    engine_load::load(&app, model).await;
    poll_timer::reset();
    let (slow, probe) = slow_then_probe(app, &state.pool, request).await;
    let longest = poll_timer::max_poll();
    assert!(
        probe < slow && longest <= poll_timer::T_POLL,
        "H1 violated on {route}: health finished {probe} and {route} {slow} (health must be first); longest poll {longest:?} vs T_POLL {:?}: inference ran on the reactor",
        poll_timer::T_POLL
    );
}

/// The detector keeps process-wide state, so the tests in this file take turns.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// T-REACT-0: the instrument can fail. A real handler that sleeps inside its
/// poll (a blocking call on the reactor) must be reported over `T_POLL`.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn t_react_0_the_detector_flags_a_handler_that_blocks_its_poll() {
    let _turn = TURN.lock().await;
    let app = axum::Router::new()
        .route(
            "/health/live",
            axum::routing::get(|| async {
                // The CPU-bound stand-in: spin for longer than T_POLL on the reactor.
                let until = cpu_time::ThreadTime::now();
                while until.elapsed() < poll_timer::T_POLL * 3 {
                    std::hint::spin_loop();
                }
                "done"
            }),
        )
        .layer(axum::middleware::from_fn(poll_timer::time_polls));
    poll_timer::reset();
    assert_eq!(
        status(&app, engine_get::get("/health/live")).await,
        StatusCode::OK
    );
    assert!(
        poll_timer::max_poll() > poll_timer::T_POLL,
        "a handler that burns {:?} inside one poll must be flagged, saw {:?}",
        poll_timer::T_POLL * 3,
        poll_timer::max_poll()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn t_react_1_health_answers_before_a_long_classify_completes() {
    let _turn = TURN.lock().await;
    let body = engine_classify::classify_body(&[fixtures_flat::flat_png(BIG_SIDE, BIG_SIDE)]);
    assert_off_reactor(
        "classify",
        engine_classify::CLASSIFIER,
        engine_classify_request::classify_request(body),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn t_react_2_health_answers_before_a_long_detect_completes() {
    let _turn = TURN.lock().await;
    let body = engine_multipart::multipart(
        "image",
        "image/png",
        &fixtures_flat::flat_png(BIG_SIDE, BIG_SIDE),
        &[("model_id", engine_multipart::DETECTOR)],
    );
    let request = engine_multipart::post("/detect", &engine_multipart::multipart_type(), &body);
    assert_off_reactor("detect", engine_multipart::DETECTOR, request).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn t_react_3_health_answers_before_a_long_transcription_completes() {
    let _turn = TURN.lock().await;
    // Two minutes at 1 kHz: a 240 KB upload (its multipart scan stays well
    // under T_POLL even in a debug build) that is resampled to 1.92 million
    // samples at 16 kHz and run through the model, real CPU work.
    let body = engine_multipart::multipart(
        "file",
        "audio/wav",
        &engine_multipart::wav(1_000, 120),
        &[("model_id", engine_multipart::RECOGNIZER)],
    );
    let request = engine_multipart::post("/stt", &engine_multipart::multipart_type(), &body);
    assert_off_reactor("stt", engine_multipart::RECOGNIZER, request).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn t_react_4_health_answers_before_a_long_tensor_inference_completes() {
    let _turn = TURN.lock().await;
    // 512 x 512 floats: parsing, validating, and serializing are real CPU work.
    let data = vec!["0.5"; 512 * 512].join(",");
    let body = format!(
        r#"{{"model_id":"{}","input":{{"dtype":"float32","shape":[512,512],"data":[{data}]}}}}"#,
        engine_multipart::AFFINE
    );
    let request = engine_multipart::post("/infer", "application/json", body.as_bytes());
    assert_off_reactor("infer", engine_multipart::AFFINE, request).await;
}

/// T-SHED-1 (H2, FR2): with every permit held, each inference route answers
/// 429 `rate_limited` with `Retry-After` at once instead of queueing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t_shed_1_every_inference_route_sheds_with_429_when_the_pool_is_full() {
    let _turn = TURN.lock().await;
    let mut config = engine_config::config();
    config.inference_permits = 1;
    config.max_loaded_models = 5;
    let state = torviello_engine::api::build_state(config).expect("state");
    let app = torviello_engine::api::router(&state);
    for model in [
        engine_classify::CLASSIFIER,
        engine_multipart::DETECTOR,
        engine_multipart::RECOGNIZER,
        engine_multipart::AFFINE,
        "engine-demo-tts",
    ] {
        engine_load::load(&app, model).await;
    }
    let held = state.pool.admit("test-hold").expect("the only permit");
    let png = fixtures_flat::flat_png(8, 8);
    let requests = [
        (
            "/classify",
            engine_classify_request::classify_request(engine_classify::classify_body(
                std::slice::from_ref(&png),
            )),
        ),
        (
            "/detect",
            engine_multipart::post(
                "/detect",
                &engine_multipart::multipart_type(),
                &engine_multipart::multipart(
                    "image",
                    "image/png",
                    &png,
                    &[("model_id", engine_multipart::DETECTOR)],
                ),
            ),
        ),
        (
            "/stt",
            engine_multipart::post(
                "/stt",
                &engine_multipart::multipart_type(),
                &engine_multipart::multipart(
                    "file",
                    "audio/wav",
                    &engine_multipart::wav(16_000, 1),
                    &[("model_id", engine_multipart::RECOGNIZER)],
                ),
            ),
        ),
        (
            "/infer",
            engine_multipart::post(
                "/infer",
                "application/json",
                format!(
                    r#"{{"model_id":"{}","input":{{"dtype":"float32","shape":[1],"data":[1.0]}}}}"#,
                    engine_multipart::AFFINE
                )
                .as_bytes(),
            ),
        ),
        (
            "/tts",
            engine_multipart::post(
                "/tts",
                "application/json",
                br#"{"text":"hi","model_id":"engine-demo-tts"}"#,
            ),
        ),
    ];
    for (route, request) in requests {
        let response = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            app.clone().oneshot(request),
        )
        .await
        .unwrap_or_else(|_| panic!("{route} queued instead of shedding"))
        .expect("response");
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS, "{route}");
        assert_eq!(response.headers()["retry-after"], "1", "{route}");
        let body = axum::body::to_bytes(response.into_body(), 1 << 16)
            .await
            .expect("body");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("json");
        assert_eq!(json["code"], "rate_limited", "{route}: {json}");
    }
    drop(held);
    let response = app
        .clone()
        .oneshot(engine_classify_request::classify_request(
            engine_classify::classify_body(&[png]),
        ))
        .await
        .expect("response");
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "the permit is free again"
    );
}
