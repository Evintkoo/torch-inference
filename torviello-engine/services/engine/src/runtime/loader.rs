// Copyright (c) 2026 Torviello.
//! Picks the execution adapter for a registry record and says which one it chose.
use std::path::Path;
use std::sync::Arc;

use super::device::DeviceDecision;
use super::layout::InputLayout;
use super::reference::LinearClassifier;
use super::{
    AppError, AppResult, ModelRecord, ONNX_FORMAT, REFERENCE_FORMAT, Runtime, TORCHSCRIPT_FORMAT,
};

pub(super) fn load_runtime(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    decision: &DeviceDecision,
    (intra_threads, layout): (usize, InputLayout),
) -> AppResult<Arc<dyn Runtime>> {
    let (runtime, backend) = match record.format.as_str() {
        REFERENCE_FORMAT => return Ok(Arc::new(LinearClassifier::load(path, max_bytes)?)),
        TORCHSCRIPT_FORMAT => (
            load_torchscript(record, path, max_bytes, decision, layout)?,
            "torchscript",
        ),
        ONNX_FORMAT => (load_onnx(record, path, max_bytes, intra_threads)?, "onnx"),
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
    intra_threads: usize,
) -> AppResult<Arc<dyn Runtime>> {
    super::onnx::load(record, path, max_bytes, intra_threads)
}

#[cfg(not(feature = "onnx"))]
fn load_onnx(
    _record: &ModelRecord,
    _path: &Path,
    _max_bytes: u64,
    _intra_threads: usize,
) -> AppResult<Arc<dyn Runtime>> {
    Err(AppError::BackendUnavailable)
}
