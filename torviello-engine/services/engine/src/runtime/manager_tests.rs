// Copyright (c) 2026 Torviello.
//! Model slot lifecycle and trait defaults, against real files and the real
//! reference adapter (no stand-ins for the manager or the store).
use std::sync::Arc;
use std::time::Duration;

use super::test_support::{LINEAR_BODY, capture, config, manager, record};
use super::{AppError, AppResult, LoadState, ModelManager, REFERENCE_FORMAT, Runtime};
use crate::api::classify::prep::Resample;
use crate::runtime::layout::InputLayout;

const ID: &str = "linear";

fn linear() -> (ModelManager, std::sync::Arc<crate::asset::AssetStore>) {
    manager(
        vec![(
            record(ID, REFERENCE_FORMAT, "classification", &["a", "b"]),
            LINEAR_BODY.as_bytes().to_vec(),
        )],
        |_| {},
    )
}

#[tokio::test]
async fn a_loaded_runtime_answers_with_the_trait_defaults() {
    let (manager, _store) = linear();
    manager.load(ID).await.expect("load");
    let guard = manager.acquire(ID).expect("acquire");
    assert_eq!(guard.task(), "classification");
    assert!(guard.require_task("classification").is_ok());
    assert!(matches!(
        guard.require_task("tensor"),
        Err(AppError::TaskMismatch)
    ));
    assert_eq!(guard.sample_rate(), None);
    assert_eq!(guard.language(), None);
    assert_eq!(guard.image_spec(), None);
    assert_eq!(guard.input_layout(), InputLayout::Nchw);
    assert_eq!(guard.backend(), "cpu");
    assert_eq!(guard.slot().device.as_deref(), Some("cpu"));
}

#[tokio::test]
async fn unloading_an_unloaded_slot_changes_nothing() {
    let (manager, _store) = linear();
    let slot = manager.unload(ID).await.expect("unload");
    assert_eq!(slot.state, LoadState::Unloaded);
    assert_eq!(slot.error_code, None);
}

#[tokio::test]
async fn unloading_a_failed_slot_keeps_its_error_code() {
    let (manager, _store) = linear();
    manager
        .slot(ID)
        .expect("slot")
        .fail("open", "model.digest_mismatch");
    let slot = manager.unload(ID).await.expect("unload");
    assert_eq!(slot.state, LoadState::Failed);
    assert_eq!(slot.error_code, Some("model.digest_mismatch"));
}

#[tokio::test]
async fn unloading_a_slot_that_is_not_settled_is_busy() {
    let (manager, _store) = linear();
    for state in [LoadState::Queued, LoadState::Loading, LoadState::Draining] {
        manager.slot(ID).expect("slot").lock().state = state;
        assert!(matches!(manager.unload(ID).await, Err(AppError::ModelBusy)));
        assert_eq!(manager.slot_state(ID).expect("state").state, state);
    }
}

#[tokio::test]
async fn a_drain_that_outlasts_the_timeout_restores_ready_and_keeps_the_reference() {
    let (mut manager, _store) = linear();
    manager.drain_timeout = Duration::from_millis(30);
    manager.load(ID).await.expect("load");
    let guard = manager.acquire(ID).expect("acquire");
    assert!(matches!(manager.unload(ID).await, Err(AppError::ModelBusy)));
    let slot = manager.slot_state(ID).expect("state");
    assert_eq!((slot.state, slot.references), (LoadState::Ready, 1));
    drop(guard);
    let slot = manager.unload(ID).await.expect("unload after release");
    assert_eq!(slot.state, LoadState::Unloaded);
    assert!(matches!(manager.acquire(ID), Err(AppError::ModelNotReady)));
}

#[test]
fn a_refused_accelerator_stops_startup_and_logs_it() {
    let mut refused = config();
    refused.accelerators.vulkan = true;
    refused.accelerator_fallback = "fail".to_owned();
    let dir = super::test_support::scratch("refused");
    let store = std::sync::Arc::new(crate::asset::AssetStore::new(&dir, 1024).expect("store"));
    let registry = std::sync::Arc::default();
    let (result, events) = capture(|| ModelManager::new(&refused, store, registry));
    assert!(matches!(result, Err(AppError::BackendUnavailable)));
    let event = events
        .iter()
        .find(|event| event["fields"]["event"] == "accelerator_refused")
        .expect("accelerator_refused logged");
    assert_eq!(event["fields"]["requested"], "vulkan");
}

#[test]
fn the_device_decision_is_logged_with_its_compiled_backends() {
    let ((manager, _store), events) = capture(linear);
    let selected = events
        .iter()
        .find(|event| event["fields"]["event"] == "accelerator_selected")
        .expect("accelerator_selected logged");
    assert_eq!(
        selected["fields"]["compiled"],
        manager.device_decision().compiled.join(",")
    );
}

#[tokio::test]
async fn an_unknown_format_is_refused_at_the_loader() {
    let (manager, _store) = manager(
        vec![(
            record("odd", "mystery", "classification", &["a"]),
            b"x".to_vec(),
        )],
        |_| {},
    );
    assert!(matches!(
        manager.load("odd").await,
        Err(AppError::BackendUnavailable)
    ));
    let slot = manager.slot_state("odd").expect("state");
    assert_eq!(slot.state, LoadState::Failed);
    assert_eq!(slot.error_code, Some("model.backend_unavailable"));
}

/// A build without libjpeg-turbo cannot decode as Pillow does, so it says so
/// instead of answering from other pixels.
#[tokio::test]
async fn a_pillow_model_loads_only_where_libjpeg_turbo_is_built_in() {
    let mut model = record(ID, REFERENCE_FORMAT, "classification", &["a", "b"]);
    model.resample = Some(Resample::Pillow);
    let (manager, _store) = manager(vec![(model, LINEAR_BODY.as_bytes().to_vec())], |_| {});
    let (loaded, events) = capture(|| futures_util::FutureExt::now_or_never(manager.load(ID)));
    let refusal = events
        .iter()
        .find(|event| event["fields"]["event"] == "resample_unavailable");
    if cfg!(feature = "turbojpeg") {
        assert!(refusal.is_none(), "{events:?}");
        manager.load(ID).await.expect("load");
        return;
    }
    let answer = loaded.expect("answered").expect_err("refused");
    assert_eq!(answer.code(), "model.backend_unavailable");
    assert!(answer.to_string().contains("turbojpeg"), "{answer}");
    let refusal = refusal.expect("the reason is logged");
    assert_eq!(refusal["level"], "ERROR");
    assert_eq!(refusal["fields"]["model_id"], ID);
    let reason = refusal["fields"]["reason"].as_str().expect("reason");
    assert!(reason.contains("turbojpeg"), "{reason}");
    assert!(manager.acquire(ID).is_err());
}

/// Why a load failed is on record: the caller is told less, and may remove the
/// model before anybody asks it again.
#[test]
fn a_failed_load_is_logged_once_with_its_code() {
    let (manager, _store) = manager(
        vec![(
            record(ID, REFERENCE_FORMAT, "classification", &["a", "b"]),
            b"not a model".to_vec(),
        )],
        |_| {},
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("runtime");
    let (code, events) = capture(|| {
        runtime.block_on(async {
            let error = manager.load(ID).await.expect_err("load");
            manager.unload(ID).await.expect("unload");
            error.code()
        })
    });
    let failed: Vec<_> = events
        .iter()
        .filter(|line| line["fields"]["event"] == "model_load_failed")
        .collect();
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0]["fields"]["model_id"], ID);
    assert_eq!(failed[0]["fields"]["error_code"], code);
    assert_eq!(failed[0]["fields"]["stage"], "open");
}

/// A panic in the load must not leave the model "loading" for ever.
#[tokio::test]
async fn a_load_that_panics_fails_the_slot_and_says_so() {
    let (manager, _store) = linear();
    let slot = manager.slot(ID).expect("slot");
    let joined = tokio::task::spawn_blocking(|| -> AppResult<Arc<dyn Runtime>> {
        panic!("in the load");
    })
    .await;
    let (ended, events) = capture(|| slot.settle(joined));
    assert!(matches!(ended, Err(AppError::Internal)), "{ended:?}");
    let now = manager.slot_state(ID).expect("slot");
    assert_eq!(
        (now.state, now.error_code),
        (LoadState::Failed, Some("internal"))
    );
    let failed = &events[0]["fields"];
    assert_eq!(failed["event"], "model_load_failed", "{events:?}");
    assert_eq!(failed["error_code"], "internal");
}

/// Unload waits for the requests in flight, which end by their own limit and
/// not by the one a download has.
#[tokio::test]
async fn unload_does_not_wait_as_long_as_a_download_may_take() {
    let (manager, _store) = manager(
        vec![(
            record(ID, REFERENCE_FORMAT, "classification", &["a", "b"]),
            LINEAR_BODY.as_bytes().to_vec(),
        )],
        |config| {
            config.timeout_ms = 100;
            config.download_timeout_ms = 600_000;
        },
    );
    manager.load(ID).await.expect("load");
    let _held = manager.acquire(ID).expect("acquire");
    let ended = tokio::time::timeout(std::time::Duration::from_secs(5), manager.unload(ID))
        .await
        .expect("bounded");
    assert!(matches!(ended, Err(AppError::ModelBusy)), "{ended:?}");
}
