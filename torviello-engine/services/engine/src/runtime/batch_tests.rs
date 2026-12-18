// Copyright (c) 2026 Torviello.
//! The batcher against a real manager, pool and reference model.
use std::sync::Arc;
use std::time::Duration;

use super::{Batcher, Forward};
use crate::api::classify::Prepared;
use crate::error::AppError;
use crate::runtime::pool::InferencePool;
use crate::runtime::test_support::{LINEAR_BODY, capture, config, manager, record};
use crate::runtime::{ModelGuard, REFERENCE_FORMAT, TensorInput, TensorOutput};

const ID: &str = "linear";

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
}

async fn guard() -> ModelGuard {
    let (manager, _store) = manager(
        vec![(
            record(ID, REFERENCE_FORMAT, "classification", &["a", "b"]),
            LINEAR_BODY.as_bytes().to_vec(),
        )],
        |_| {},
    );
    manager.load(ID).await.expect("load");
    let guard = manager.acquire(ID).expect("acquire");
    // The manager and store may go out of scope: the guard holds the runtime.
    std::mem::forget(manager);
    guard
}

fn row(data: Vec<f32>) -> Prepared {
    Prepared {
        data,
        shape: [1, 1, 1, 2],
        rows: 1,
    }
}

fn batcher(max: usize) -> (Batcher, Arc<InferencePool>) {
    let pool = Arc::new(InferencePool::new(2).expect("pool"));
    let batcher = Batcher::new(max, Duration::ZERO, 4)
        .expect("batcher")
        .with_pool(Arc::clone(&pool));
    (batcher, pool)
}

fn formed(events: &[serde_json::Value]) -> Vec<&serde_json::Value> {
    events
        .iter()
        .filter(|event| event["fields"]["event"] == "batch_formed")
        .collect()
}

#[test]
fn limits_outside_one_to_sixty_four_rows_or_an_empty_queue_are_refused() {
    for (max, queue) in [(0, 4), (65, 4), (2, 0)] {
        assert!(
            matches!(
                Batcher::new(max, Duration::ZERO, queue),
                Err(AppError::InvalidInput)
            ),
            "max {max} queue {queue}"
        );
    }
    assert!(Batcher::new(1, Duration::ZERO, 1).is_ok());
    assert!(Batcher::new(64, Duration::ZERO, 1).is_ok());
}

#[test]
fn from_config_is_off_at_one_and_refuses_what_new_refuses() {
    let pool = Arc::new(InferencePool::new(1).expect("pool"));
    let mut settings = config();
    settings.inference_batch_max = 1;
    assert!(
        Batcher::from_config(&settings, &pool)
            .expect("off")
            .is_none()
    );
    settings.inference_batch_max = 8;
    settings.inference_batch_wait_us = 250;
    let on = Batcher::from_config(&settings, &pool)
        .expect("ok")
        .expect("some");
    assert_eq!(
        (on.max, on.wait, on.capacity),
        (8, Duration::from_micros(250), 4)
    );
    settings.inference_batch_max = 65;
    assert!(matches!(
        Batcher::from_config(&settings, &pool),
        Err(AppError::InvalidInput)
    ));
    settings.inference_batch_max = 2;
    settings.inference_batch_queue = 0;
    assert!(matches!(
        Batcher::from_config(&settings, &pool),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_batch_that_reaches_max_is_logged_full_and_one_short_of_it_timeout() {
    let ((full, short), events) = capture(|| {
        runtime().block_on(async {
            let (full, _) = batcher(1);
            let full = full.submit(guard().await, row(vec![2.0, 1.0]), 2).await;
            let (short, pool) = batcher(4);
            let short = short.submit(guard().await, row(vec![1.0, 2.0]), 1).await;
            assert_eq!(pool.in_flight(), 0, "the permit is back with the answer");
            (full.expect("full"), short.expect("short"))
        })
    });
    assert_eq!(full[0].predictions[0].label, "a");
    assert_eq!(full[0].predictions.len(), 2);
    assert_eq!(short[0].predictions[0].label, "b");
    assert_eq!(short[0].predictions.len(), 1);
    let batches = formed(&events);
    let reasons: Vec<_> = batches
        .iter()
        .map(|e| e["fields"]["reason"].clone())
        .collect();
    assert_eq!(reasons, ["full", "timeout"]);
    assert!(batches.iter().all(|event| event["fields"]["size"] == 1));
}

#[test]
fn a_failing_forward_answers_its_error_to_the_request_and_frees_the_permit() {
    runtime().block_on(async {
        let (batcher, pool) = batcher(2);
        let answer = batcher
            .submit(guard().await, row(vec![f32::NAN, 1.0]), 1)
            .await;
        assert!(matches!(answer, Err(AppError::InvalidInput)));
        assert_eq!(pool.in_flight(), 0);
        assert_eq!(batcher.queued(), 0);
    });
}

#[allow(clippy::unnecessary_wraps)] // the `Forward` signature returns a result
fn short_output(_: &ModelGuard, _: TensorInput<'_>) -> Result<TensorOutput, AppError> {
    Ok(TensorOutput {
        data: vec![0.5],
        shape: vec![1, 1],
    })
}

#[test]
fn an_output_that_does_not_match_rows_times_labels_is_internal() {
    runtime().block_on(async {
        let (batcher, _pool) = batcher(2);
        let batcher = batcher.with_forward(short_output as Forward);
        let answer = batcher.submit(guard().await, row(vec![1.0, 1.0]), 1).await;
        assert!(matches!(answer, Err(AppError::Internal)));
    });
}
