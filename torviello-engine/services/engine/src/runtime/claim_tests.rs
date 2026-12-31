// Copyright (c) 2026 Torviello.
//! A claimed slot keeps loads and unloads out, and a retired one is gone to them.
use std::sync::Arc;

use super::{LoadState, ModelManager};
use crate::error::AppError;
use crate::runtime::test_support::{LINEAR_BODY, manager, record};

async fn waiting_load(manager: &Arc<ModelManager>) -> tokio::task::JoinHandle<AppError> {
    let manager = Arc::clone(manager);
    let load = tokio::spawn(async move { manager.load("m").await.expect_err("refused") });
    tokio::task::yield_now().await;
    assert!(!load.is_finished(), "waits for the claim");
    load
}

fn engine() -> Arc<ModelManager> {
    let model = record("m", "torviello-tensor-v1", "classification", &[]);
    Arc::new(manager(vec![(model, LINEAR_BODY.into())], |_| {}).0)
}

#[tokio::test]
async fn a_retired_slot_is_no_model_to_a_load_or_an_unload_that_waited() {
    let manager = engine();
    let claim = manager.claim("m").expect("claim");
    assert!(matches!(manager.claim("m"), Err(AppError::ModelBusy)));
    let load = waiting_load(&manager).await;
    let other = Arc::clone(&manager);
    let unload = tokio::spawn(async move { other.unload("m").await });
    tokio::task::yield_now().await;
    manager.retire(claim);
    assert!(matches!(load.await.expect("join"), AppError::ModelNotFound));
    let unload = unload.await.expect("join");
    assert!(matches!(unload, Err(AppError::ModelNotFound)), "{unload:?}");
    assert!(matches!(manager.claim("m"), Err(AppError::ModelNotFound)));
    manager.add("m");
    assert_eq!(
        manager.load("m").await.expect("load").state,
        LoadState::Ready
    );
    assert!(
        matches!(manager.claim("m"), Err(AppError::ModelBusy)),
        "loaded"
    );
}

#[tokio::test]
async fn a_reset_slot_is_as_at_start() {
    let manager = engine();
    manager
        .slot("m")
        .expect("slot")
        .fail("open", "model.not_ready");
    let claim = manager.claim("m").expect("claim");
    claim.reset();
    drop(claim);
    let slot = manager.slot_state("m").expect("slot");
    assert_eq!((slot.state, slot.error_code), (LoadState::Unloaded, None));
    assert_eq!(
        manager.load("m").await.expect("load").state,
        LoadState::Ready
    );
}
