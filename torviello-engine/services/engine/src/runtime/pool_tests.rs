// Copyright (c) 2026 Torviello.
//! Pool behaviour that needs the pool's own state: a closed pool under a real batcher.
use std::sync::Arc;
use std::time::Duration;

use super::InferencePool;
use crate::api::classify::Prepared;
use crate::error::AppError;
use crate::runtime::REFERENCE_FORMAT;
use crate::runtime::batch::Batcher;
use crate::runtime::test_support::{LINEAR_BODY, capture, manager, record};

#[test]
fn a_closed_pool_answers_every_queued_request_internal_and_the_batcher_recovers() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        let (manager, _store) = manager(
            vec![(
                record("m", REFERENCE_FORMAT, "classification", &["a", "b"]),
                LINEAR_BODY.as_bytes().to_vec(),
            )],
            |_| {},
        );
        manager.load("m").await.expect("load");
        let pool = Arc::new(InferencePool::new(1).expect("pool"));
        pool.permits.close();
        let batcher = Batcher::new(2, Duration::ZERO, 4)
            .expect("batcher")
            .with_pool(Arc::clone(&pool));
        let prepared = || Prepared {
            data: vec![1.0, 2.0],
            shape: [1, 1, 1, 2],
            rows: 1,
        };
        // A second submit would hang if the first flusher had left `flushing` set.
        for _ in 0..2 {
            let guard = manager.acquire("m").expect("acquire");
            let answer =
                tokio::time::timeout(Duration::from_secs(5), batcher.submit(guard, prepared(), 1))
                    .await
                    .expect("the request is answered, not left waiting");
            assert!(matches!(answer, Err(AppError::Internal)));
            assert_eq!(batcher.queued(), 0);
        }
        assert_eq!(manager.slot_state("m").expect("slot").references, 0);
        assert!(matches!(
            pool.admit_patient("classify").await,
            Err(AppError::Internal)
        ));
    });
}

#[test]
fn an_adaptive_config_gives_a_lone_request_the_whole_budget() {
    let mut settings = crate::runtime::test_support::config();
    settings.inference_adaptive_threads = true;
    settings.inference_intra_threads = 6;
    let pool = InferencePool::from_config(&settings).expect("pool");
    assert_eq!(pool.adaptive_budget, 6);
    assert_eq!(pool.admit("classify").expect("admit").threads(), Some(6));
    settings.inference_adaptive_threads = false;
    let fixed = InferencePool::from_config(&settings).expect("pool");
    assert_eq!(fixed.adaptive_budget, 0);
    assert_eq!(fixed.admit("classify").expect("admit").threads(), None);
}

#[test]
fn a_shed_logs_the_depth_and_limit_it_found() {
    let (error, events) = capture(|| {
        let pool = InferencePool::new(1).expect("pool");
        let _held = pool.admit("classify").expect("admit");
        pool.admit("classify").err().expect("shed")
    });
    assert!(matches!(error, AppError::TooManyRequests { .. }));
    let shed = events
        .iter()
        .find(|event| event["fields"]["event"] == "inference_shed")
        .expect("inference_shed logged");
    assert_eq!(shed["fields"]["queue_depth"], 1);
    assert_eq!(shed["fields"]["limit"], 1);
}

#[test]
fn an_expired_wait_logs_how_long_it_waited() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let ((), events) = capture(|| {
        rt.block_on(async {
            let pool = InferencePool::with_wait(1, Duration::from_millis(40), 1).expect("pool");
            let _held = pool.admit("classify").expect("admit");
            assert!(pool.admit_wait("classify").await.is_err());
        });
    });
    let expired = events
        .iter()
        .find(|event| event["fields"]["event"] == "inference_wait_expired")
        .expect("inference_wait_expired logged");
    assert!(expired["fields"]["waited_ms"].as_u64().expect("number") >= 40);
}

/// With adaptation on, the blocking thread that runs a request is set to that
/// request's share of the budget before its work starts.
#[cfg(feature = "torchscript")]
#[test]
fn a_request_runs_with_the_thread_count_it_was_admitted_with() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let pool = InferencePool::new(2)
        .expect("pool")
        .with_adaptive_threads(4);
    let (alone, beside) = rt.block_on(async {
        let first = pool.admit("classify").expect("first");
        assert_eq!(first.threads(), Some(4));
        let second = pool.admit("classify").expect("second");
        assert_eq!(
            second.threads(),
            Some(2),
            "the share halves with two in flight"
        );
        let beside = second
            .run(|| Ok(tch::get_num_threads()))
            .await
            .expect("run");
        let (_, stepped) = first
            .step(|| Ok(tch::get_num_threads()))
            .await
            .expect("step");
        (stepped, beside)
    });
    assert_eq!((alone, beside), (4, 2));
}

#[test]
fn a_config_with_no_permits_builds_no_pool() {
    let mut settings = crate::runtime::test_support::config();
    settings.inference_permits = 0;
    assert!(matches!(
        InferencePool::from_config(&settings),
        Err(AppError::InvalidInput)
    ));
}
