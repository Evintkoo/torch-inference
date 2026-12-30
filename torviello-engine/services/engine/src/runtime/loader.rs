// Copyright (c) 2026 Torviello.
//! Picks the execution adapter for a registry record and says which one it chose.
use std::path::Path;
use std::sync::Arc;

use super::device::DeviceDecision;
#[cfg(feature = "onnx")]
use super::device::FallbackPolicy;
use super::layout::InputLayout;
use super::reference::LinearClassifier;
use super::{
    AppError, AppResult, ModelRecord, ONNX_FORMAT, REFERENCE_FORMAT, Runtime, TORCHSCRIPT_FORMAT,
};
use crate::config::OnnxSessions;

pub(super) fn load_runtime(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    decision: &DeviceDecision,
    (threads, layout): ((usize, OnnxSessions), InputLayout),
    digest: &str,
) -> AppResult<Arc<dyn Runtime>> {
    let (runtime, backend) = match record.format.as_str() {
        REFERENCE_FORMAT => return Ok(Arc::new(LinearClassifier::load(path, max_bytes)?)),
        TORCHSCRIPT_FORMAT => (
            load_torchscript(record, path, max_bytes, decision, layout)?,
            "torchscript",
        ),
        ONNX_FORMAT => (
            load_onnx(record, path, max_bytes, threads, (decision, digest))?,
            "onnx",
        ),
        _ => return Err(AppError::BackendUnavailable),
    };
    tracing::info!(
        event = "backend_selected",
        model_id = %record.id,
        backend,
        "backend selected for a model load"
    );
    Ok(runtime)
}

#[cfg(feature = "torchscript")]
fn load_torchscript(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    decision: &DeviceDecision,
    layout: InputLayout,
) -> AppResult<Arc<dyn Runtime>> {
    super::torchscript::load(record, path, max_bytes, decision, layout)
}

#[cfg(not(feature = "torchscript"))]
fn load_torchscript(
    _record: &ModelRecord,
    _path: &Path,
    _max_bytes: u64,
    _decision: &DeviceDecision,
    _layout: InputLayout,
) -> AppResult<Arc<dyn Runtime>> {
    Err(AppError::BackendUnavailable)
}

#[cfg(feature = "onnx")]
fn load_onnx(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    threads: (usize, OnnxSessions),
    (decision, digest): (&DeviceDecision, &str),
) -> AppResult<Arc<dyn Runtime>> {
    let coreml = (decision.selected == "coreml").then(|| {
        let required = decision.fallback_policy == FallbackPolicy::Fail;
        super::coreml::Request::new(path, digest, required)
    });
    super::onnx::load_on(record, path, max_bytes, threads, coreml.as_ref())
}

#[cfg(not(feature = "onnx"))]
fn load_onnx(
    _record: &ModelRecord,
    _path: &Path,
    _max_bytes: u64,
    _threads: (usize, OnnxSessions),
    _coreml: (&DeviceDecision, &str),
) -> AppResult<Arc<dyn Runtime>> {
    Err(AppError::BackendUnavailable)
}
