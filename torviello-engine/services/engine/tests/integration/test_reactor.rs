// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! AC-ENG-28 / ENG-022: inference never runs on a reactor thread, health
//! answers while a long inference is running (T-REACT-*, T-PROBE-1; H1, F1).
#[path = "../support/engine.rs"]
mod engine;
#[path = "../support/poll_timer.rs"]
mod poll_timer;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

async fn status(app: &axum::Router, request: Request<Body>) -> StatusCode {
    app.clone()
        .oneshot(request)
        .await
        .expect("response")
        .status()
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
            "/block",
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
    assert_eq!(status(&app, engine::get("/block")).await, StatusCode::OK);
    assert!(
        poll_timer::max_poll() > poll_timer::T_POLL,
        "a handler that burns {:?} inside one poll must be flagged, saw {:?}",
        poll_timer::T_POLL * 3,
        poll_timer::max_poll()
    );
}
