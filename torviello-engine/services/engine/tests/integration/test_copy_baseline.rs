// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-COPY-0: baseline of payload bytes allocated on the request thread per
//! classify request, measured once on the original code (ticket 0060).
#[path = "../support/engine.rs"]
mod engine;
#[path = "../support/fixtures.rs"]
mod fixtures;

use allocation_counter::measure;
use axum::http::StatusCode;
use tower::ServiceExt;

#[test]
fn baseline_payload_bytes_allocated_on_the_request_thread() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let app = engine::app();
    runtime.block_on(engine::load(&app, engine::CLASSIFIER));
    let payload = fixtures::noise_png(600, 600);
    let body = engine::classify_body(std::slice::from_ref(&payload));
    let request = engine::classify_request(body);
    let mut status = StatusCode::INTERNAL_SERVER_ERROR;
    let info = measure(|| {
        status = runtime
            .block_on(app.clone().oneshot(request))
            .expect("response")
            .status();
    });
    assert_eq!(status, StatusCode::OK);
    // Measured once on the original code: 6_220_717 bytes (5.76 payloads) for a
    // 1_080_748 byte payload. That includes the decode the old handler ran on
    // the request thread. T_COPY (frozen now, enforced from Task 4): at most
    // 1.25 payloads (one copy plus overhead) may be allocated on the request thread.
    assert!(
        info.bytes_total >= 2 * payload.len() as u64,
        "the original code copies the payload at least twice, saw {} bytes",
        info.bytes_total
    );
}
