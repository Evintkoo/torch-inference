// Copyright (c) 2026 Torviello.
//! ONNX Runtime execution adapter for classification (ticket 0065, L2, FR-2.1).
//! Opt-in behind the `onnx` feature. The HTTP layer never sees `ort` types;
//! the logits are softmaxed in the shared output path, as for `TorchScript`.
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;

use super::{
    AppError, AppResult, ImageSpec, MAX_CLASSES, ModelRecord, ONNX_FORMAT, Runtime,
    TASK_CLASSIFICATION, TensorInput, TensorOutput,
};

const MAX_IMAGE_DIM: u32 = 4_096;

struct OnnxModel {
    // `Session::run` needs `&mut`, so one model serves one forward at a time.
    session: Mutex<Session>,
    input_name: String,
    labels: Vec<String>,
    image_spec: ImageSpec,
}

/// ONNX Runtime allows one environment per process and cannot build another
/// after the first is dropped, so the process keeps the one it built.
fn environment() -> AppResult<Environment> {
    static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);
    let mut slot = ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner);
    if slot.is_none() {
        let built = ort::init()
            .with_telemetry(false)
            .build()
            .map_err(|_| AppError::BackendUnavailable)?;
        *slot = Some(built);
    }
    slot.clone().ok_or(AppError::BackendUnavailable)
}

/// Load a classifier. `intra_threads` is `inference_intra_threads`; 0 keeps
/// ONNX Runtime's own default.
pub(super) fn load(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    intra_threads: usize,
) -> AppResult<Arc<dyn Runtime>> {
    let image_spec = ImageSpec {
        channels: record.input_channels,
        height: record.input_height,
        width: record.input_width,
    };
    let metadata = std::fs::metadata(path).map_err(|_| AppError::ModelNotReady)?;
    if metadata.len() > max_bytes {
        return Err(AppError::ModelTooLarge);
    }
    let labels = &record.labels;
    if record.task != TASK_CLASSIFICATION
        || labels.is_empty()
        || labels.len() > MAX_CLASSES
        || labels.iter().any(String::is_empty)
        || image_spec.channels == 0
        || image_spec.height == 0
        || image_spec.width == 0
        || image_spec.height > MAX_IMAGE_DIM
        || image_spec.width > MAX_IMAGE_DIM
    {
        return Err(AppError::BackendUnavailable);
    }
    let environment = environment()?;
    let mut builder = Session::builder(&environment).map_err(|_| AppError::BackendUnavailable)?;
    if intra_threads > 0 {
        builder = builder
            .with_intra_threads(intra_threads)
            .map_err(|_| AppError::BackendUnavailable)?;
    }
    let session = builder
        .commit_from_file(path)
        .map_err(|_| AppError::BackendUnavailable)?;
    let input_name = session
        .inputs()
        .first()
        .map(|input| input.name().to_owned())
        .ok_or(AppError::BackendUnavailable)?;
    Ok(Arc::new(OnnxModel {
        session: Mutex::new(session),
        input_name,
        labels: record.labels.clone(),
        image_spec,
    }))
}

impl Runtime for OnnxModel {
    fn format(&self) -> &'static str {
        ONNX_FORMAT
    }

    fn labels(&self) -> &[String] {
        &self.labels
    }

    fn image_spec(&self) -> Option<ImageSpec> {
        Some(self.image_spec)
    }

    fn infer(&self, input: TensorInput<'_>) -> AppResult<TensorOutput> {
        let expected = input.shape.iter().try_fold(1_i64, |total, value| {
            total.checked_mul(*value).ok_or(AppError::InvalidInput)
        })?;
        if expected != i64::try_from(input.data.len()).map_err(|_| AppError::InvalidInput)?
            || input.shape.len() != 4
            || input.shape[0] < 1
            || input.shape[1] != i64::from(self.image_spec.channels)
            || input.shape[2] != i64::from(self.image_spec.height)
            || input.shape[3] != i64::from(self.image_spec.width)
            || !super::output::all_finite(input.data)
        {
            return Err(AppError::InvalidInput);
        }
        let tensor = Tensor::from_array((input.shape.to_vec(), input.data.to_vec()))
            .map_err(|_| AppError::Internal)?;
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let outputs = session
            .run(ort::inputs![self.input_name.as_str() => tensor])
            .map_err(|_| AppError::Internal)?;
        let (shape, logits) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|_| AppError::Internal)?;
        let shape: Vec<i64> = shape.iter().copied().collect();
        let classes = self.labels.len();
        let rows = usize::try_from(input.shape[0]).map_err(|_| AppError::Internal)?;
        if shape.len() != 2
            || shape[1] != i64::try_from(classes).map_err(|_| AppError::Internal)?
            || logits.len() != rows.checked_mul(classes).ok_or(AppError::Internal)?
            || !super::output::all_finite(logits)
        {
            return Err(AppError::Internal);
        }
        let mut data = logits.to_vec();
        super::output::softmax_rows_in_place(&mut data, classes);
        Ok(TensorOutput { data, shape })
    }
}

#[cfg(test)]
#[path = "onnx_tests.rs"]
mod tests;
