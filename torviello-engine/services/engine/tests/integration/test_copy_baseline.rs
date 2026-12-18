// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-COPY-*: payload bytes allocated on the request thread per classify
//! request; the baseline was measured once on the original code (ticket 0060).
#[path = "../support/engine_app.rs"]
mod engine_app;
#[path = "../support/engine_classify.rs"]
mod engine_classify;
#[path = "../support/engine_classify_request.rs"]
mod engine_classify_request;
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/engine_load.rs"]
mod engine_load;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/fixtures_noise.rs"]
mod fixtures_noise;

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
    let app = engine_app::app();
    runtime.block_on(engine_load::load(&app, engine_classify::CLASSIFIER));
    let payload = fixtures_noise::noise_png(600, 600);
    let body = engine_classify::classify_body(std::slice::from_ref(&payload));
    let request = engine_classify_request::classify_request(body);
    let mut status = StatusCode::INTERNAL_SERVER_ERROR;
    let info = measure(|| {
        status = runtime
            .block_on(app.clone().oneshot(request))
            .expect("response")
            .status();
    });
    assert_eq!(status, StatusCode::OK);
    let payload = payload.len() as u64;
    assert!(
        info.bytes_total * T_COPY_DEN <= payload * T_COPY_NUM,
        "H5 violated: the request thread allocated {} bytes in {} allocations, over T_COPY = {T_COPY_NUM}/{T_COPY_DEN} of the {payload} byte payload (baseline {BASELINE_BYTES})",
        info.bytes_total,
        info.count_total
    );
}
