// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-COPY-*: payload bytes allocated on the request thread per classify
//! request; the baseline was measured once on the original code (ticket 0060).
#[path = "../support/engine.rs"]
mod engine;
#[path = "../support/fixtures.rs"]
mod fixtures;

use allocation_counter::measure;
use axum::http::StatusCode;
use tower::ServiceExt;

/// Measured once on the original code (ticket 0060, 2026-11-24): 6,220,717
/// bytes (5.76 payloads) allocated on the request thread for a 1,080,748 byte
/// payload, including the decode the old handler ran there.
const BASELINE_BYTES: u64 = 6_220_717;

/// `T_COPY` (frozen 2026-11-24, enforced from Task 4): at most 1.25 payloads
/// (one copy plus overhead) may be allocated on the request thread, as the
/// ratio `T_COPY_NUM / T_COPY_DEN`.
const T_COPY_NUM: u64 = 5;
const T_COPY_DEN: u64 = 4;

/// T-COPY-1 (H5, F6): one classify request allocates at most `T_COPY` payloads
/// on the request thread; decode and preprocessing run on the inference pool.
#[test]
fn t_copy_1_the_request_thread_allocates_at_most_t_copy_payloads() {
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
    let payload = payload.len() as u64;
    eprintln!(
        "request thread: {} bytes in {} allocations for a {payload} byte payload (baseline {BASELINE_BYTES})",
        info.bytes_total, info.count_total
    );
    assert!(
        info.bytes_total * T_COPY_DEN <= payload * T_COPY_NUM,
        "H5 violated: the request thread allocated {} bytes, over T_COPY = {T_COPY_NUM}/{T_COPY_DEN} of the {payload} byte payload",
        info.bytes_total
    );
}
