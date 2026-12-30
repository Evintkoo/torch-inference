// Copyright (c) 2026 Torviello.
//! Effective runtime information for ENG-019. Only values safe to disclose
//! to an administrator appear here: no secrets, credentials, or host paths.
use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Extension, State};
use serde::Serialize;

use crate::api::catalog::summary;
use crate::api::schemas::ModelSummary;
use crate::api::{AppState, RequestContext};
use crate::error::AppResult;

#[derive(Debug, Serialize)]
pub struct SystemInfo {
    pub version: &'static str,
    pub build_profile: &'static str,
    pub backend: String,
    pub device: String,
    pub precision: String,
    pub uptime_ms: u64,
    pub models: Vec<ModelSummary>,
    pub limits: BTreeMap<&'static str, u64>,
}

pub async fn info(
    State(state): State<AppState>,
    Extension(_context): Extension<RequestContext>,
) -> AppResult<Json<SystemInfo>> {
    let registry = state.registry.snapshot();
    let mut models = Vec::with_capacity(registry.all().len());
    for record in registry.all() {
        models.push(summary(&state, record).await);
    }
    // Report what a loaded runtime actually uses; fall back to the device
    // chosen at startup so an idle engine still answers truthfully.
    let loaded = registry
        .all()
        .iter()
        .filter_map(|record| state.models.slot_state(&record.id).ok())
        .find(|slot| slot.backend.is_some());
    let (backend, device, precision) = match loaded {
        Some(slot) => (
            slot.backend.unwrap_or_default(),
            slot.device.unwrap_or_default(),
            slot.precision.unwrap_or_default(),
        ),
        None => (
            "none".to_owned(),
            state.models.device_decision().selected.to_owned(),
            "none".to_owned(),
        ),
    };
    Ok(Json(SystemInfo {
        version: env!("CARGO_PKG_VERSION"),
        build_profile: build_profile(cfg!(debug_assertions)),
        backend,
        device,
        precision,
        uptime_ms: u64::try_from(state.started.elapsed().as_millis()).unwrap_or(u64::MAX),
        models,
        limits: limits(&state),
    }))
}

fn limits(state: &AppState) -> BTreeMap<&'static str, u64> {
    let config = &state.config;
    let count = |value: usize| u64::try_from(value).unwrap_or(u64::MAX);
    BTreeMap::from([
        ("max_body_bytes", count(config.max_body_bytes)),
        ("max_frame_bytes", count(config.max_frame_bytes)),
        ("max_batch_size", count(config.max_batch_size)),
        ("max_queue_depth", count(config.max_queue_depth)),
        ("max_loaded_models", count(config.max_loaded_models)),
        ("max_model_bytes", config.max_model_bytes),
        ("max_size_bytes", config.max_size_bytes),
        (
            "decompression_max_expansion_bytes",
            config.decompression_max_expansion_bytes,
        ),
        ("timeout_ms", config.timeout_ms),
        ("download_timeout_ms", config.download_timeout_ms),
        ("shutdown_timeout_ms", config.shutdown_timeout_ms),
        ("retention_max_age_days", config.retention_max_age_days),
        ("download_concurrency", count(config.download_concurrency)),
        (
            "rate_limit_per_minute",
            u64::from(config.rate_limit_per_minute),
        ),
    ])
}

/// The build profile name reported by `/system/info`.
fn build_profile(debug_assertions: bool) -> &'static str {
    if debug_assertions { "debug" } else { "release" }
}

#[cfg(test)]
mod build_profile_tests {
    #[test]
    fn names_both_profiles() {
        assert_eq!(super::build_profile(true), "debug");
        assert_eq!(super::build_profile(false), "release");
    }
}
