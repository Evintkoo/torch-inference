// Copyright (c) 2026 Torviello.
//! ONNX Runtime execution adapter (ticket 0065, L2, FR-2.1; every task in iteration 5).
//! Opt-in behind the `onnx` feature. The HTTP layer never sees `ort` types; the heads
//! (classifier, detector, tensor, synthesis, speech) follow the `TorchScript` adapter's
//! rules in `head.rs`, so a model answers with the same shape on either backend, and
//! the logits of a classifier are softmaxed in the shared output path.
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use ort::environment::Environment;
use ort::session::Session;
use ort::value::TensorRef;

use super::coreml;
use super::detr;
use super::head::Head;
use super::sessions::Pool;
use super::{
    AppError, AppResult, DetectorOutput, ImageSpec, MAX_CLASSES, ModelRecord, ONNX_FORMAT, Runtime,
    TensorInput, TensorOutput,
};
use crate::api::classify::prep::ImagePrep;
use crate::config::OnnxSessions;

const MAX_IMAGE_DIM: u32 = 4_096;

struct OnnxModel {
    /// `Session::run` needs `&mut`: one forward at a time per session.
    sessions: Pool<Session>,
    input_name: String,
    head: Head,
    labels: Vec<String>,
    image_spec: ImageSpec,
    prep: ImagePrep,
    /// A detector that answers with `logits` and `pred_boxes`.
    detr: bool,
    /// The session runs on `CoreML`, whose graph is fixed to one image.
    coreml: bool,
}

/// ONNX Runtime allows one environment per process and cannot build another
/// after the first is dropped, so the process keeps the one it built.
pub(super) fn environment() -> AppResult<Environment> {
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

/// Load a model on the CPU.
#[cfg(test)]
fn load(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    intra_threads: usize,
) -> AppResult<Arc<dyn Runtime>> {
    let sessions = OnnxSessions { cpu: 1, coreml: 1 };
    load_on(record, path, max_bytes, (intra_threads, sessions), None)
}

/// Load a model. `intra_threads` is `inference_intra_threads`; 0 keeps
/// ONNX Runtime's own default, for each session. A classifier runs on `CoreML` when `request` asks for
/// it and `CoreML` takes the whole graph; other tasks stay on the CPU.
pub(super) fn load_on(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    (intra_threads, sessions): (usize, OnnxSessions),
    request: Option<&coreml::Request>,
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
    let head = Head::for_task(&record.task, record.sample_rate, record.language.clone())
        .ok_or(AppError::BackendUnavailable)?;
    let labels = &record.labels;
    let labels_ok =
        !head.needs_labels() || !(labels.is_empty() || labels.iter().any(String::is_empty));
    if !labels_ok
        || labels.len() > MAX_CLASSES
        || image_spec.channels == 0
        || image_spec.height == 0
        || image_spec.width == 0
        || image_spec.height > MAX_IMAGE_DIM
        || image_spec.width > MAX_IMAGE_DIM
    {
        return Err(AppError::BackendUnavailable);
    }
    let started = Instant::now();
    let environment = environment()?;
    let accelerated = match request.filter(|_| head == Head::Classifier) {
        Some(request) => match (0..sessions.coreml)
            .map(|_| coreml::session(&environment, &record.id, path, request, image_spec))
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(built) => Some(built),
            Err(_) if request.required => return Err(AppError::BackendUnavailable),
            Err(_) => None,
        },
        None => None,
    };
    let coreml = accelerated.is_some();
    let built = match accelerated {
        Some(built) => built,
        None => (0..sessions.cpu)
            .map(|_| cpu_session(&environment, path, intra_threads))
            .collect::<AppResult<Vec<_>>>()?,
    };
    let input_name = built
        .first()
        .and_then(|session| session.inputs().first())
        .map(|input| input.name().to_owned())
        .ok_or(AppError::BackendUnavailable)?;
    let detr = record.detector_output == Some(DetectorOutput::Detr);
    let named = |name| {
        built
            .iter()
            .all(|session| session.outputs().iter().any(|output| output.name() == name))
    };
    if detr {
        let missing: Vec<&str> = [detr::LOGITS, detr::BOXES]
            .into_iter()
            .filter(|name| !named(*name))
            .collect();
        if !missing.is_empty() {
            let output = missing.join(", ");
            tracing::error!(
                event = "detector_output_missing",
                model_id = %record.id,
                %output,
                "the model lacks an output a detr detector needs"
            );
            return Err(AppError::BackendUnavailable);
        }
    }
    let backend = if coreml { "coreml" } else { "cpu" };
    let sessions = built.len();
    let load_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    tracing::info!(
        event = "onnx_sessions_ready",
        model_id = %record.id,
        backend,
        sessions,
        load_ms,
        "ONNX sessions ready"
    );
    Ok(Arc::new(OnnxModel {
        sessions: Pool::new(built),
        input_name,
        head,
        labels: record.labels.clone(),
        image_spec,
        prep: ImagePrep::of(record),
        detr,
        coreml,
    }))
}

fn cpu_session(environment: &Environment, path: &Path, intra_threads: usize) -> AppResult<Session> {
    let mut builder =
        Session::builder(environment).map_err(|error| session_failed("builder", error.code()))?;
    if intra_threads > 0 {
        builder = builder
            .with_intra_threads(intra_threads)
            .map_err(|error| session_failed("threads", error.code()))?;
    }
    builder
        .commit_from_file(path)
        .map_err(|error| session_failed("commit", error.code()))
}

/// ONNX Runtime's code says what kind of failure it was; its message can hold a
/// path and is not logged.
fn session_failed(stage: &'static str, code: ort::ErrorCode) -> AppError {
    tracing::warn!(
        event = "onnx_session_failed",
        stage,
        ort_code = ?code,
        "ONNX Runtime could not build a session"
    );
    AppError::BackendUnavailable
}

impl OnnxModel {
    /// One session run; returns the first output's values and shape, or for a
    /// `detr` model the rows made from its two outputs.
    fn forward(&self, data: &[f32], shape: &[i64]) -> AppResult<(Vec<f32>, Vec<i64>)> {
        let tensor =
            TensorRef::from_array_view((shape.to_vec(), data)).map_err(|_| AppError::Internal)?;
        let mut session = self.sessions.take();
        let outputs = session
            .run(ort::inputs![self.input_name.as_str() => tensor])
            .map_err(|_| AppError::Internal)?;
        let extract = |value: &ort::value::DynValue| {
            let (shape, values) = value
                .try_extract_tensor::<f32>()
                .map_err(|_| AppError::Internal)?;
            Ok::<_, AppError>((shape.iter().copied().collect::<Vec<i64>>(), values.to_vec()))
        };
        if self.detr {
            let named = |name| extract(outputs.get(name).ok_or(AppError::Internal)?);
            let (logit_shape, logits) = named(detr::LOGITS)?;
            let (box_shape, boxes) = named(detr::BOXES)?;
            return detr::rows(
                (&logit_shape, &logits),
                (&box_shape, &boxes),
                self.labels.len(),
                self.image_spec,
            );
        }
        let (shape, values) = extract(&outputs[0])?;
        Ok((values, shape))
    }

    /// One run per image, joined into the rows a batch run would give.
    fn forward_each(&self, data: &[f32], shape: &[i64]) -> AppResult<(Vec<f32>, Vec<i64>)> {
        let images = usize::try_from(shape[0]).map_err(|_| AppError::InvalidInput)?;
        let one = [&[1], &shape[1..]].concat();
        let (mut values, mut out_shape) = (Vec::new(), Vec::new());
        for image in data.chunks_exact(data.len() / images) {
            let (row, row_shape) = self.forward(image, &one)?;
            values.extend(row);
            out_shape = row_shape;
        }
        *out_shape.first_mut().ok_or(AppError::Internal)? = shape[0];
        Ok((values, out_shape))
    }
}

impl Runtime for OnnxModel {
    fn backend(&self) -> &'static str {
        if self.coreml { "coreml" } else { "cpu" }
    }

    fn device(&self) -> &'static str {
        self.backend()
    }

    fn format(&self) -> &'static str {
        ONNX_FORMAT
    }

    fn task(&self) -> &'static str {
        self.head.task()
    }

    fn labels(&self) -> &[String] {
        &self.labels
    }

    fn image_spec(&self) -> Option<ImageSpec> {
        self.head.reads_image().then_some(self.image_spec)
    }

    fn image_prep(&self) -> &ImagePrep {
        &self.prep
    }

    fn suppresses_overlaps(&self) -> bool {
        !self.detr
    }

    fn sample_rate(&self) -> Option<u32> {
        match &self.head {
            Head::Speech { sample_rate, .. } | Head::Synthesis { sample_rate, .. } => {
                Some(*sample_rate)
            }
            _ => None,
        }
    }

    fn language(&self) -> Option<&str> {
        match &self.head {
            Head::Speech { language, .. } | Head::Synthesis { language, .. } => language.as_deref(),
            _ => None,
        }
    }

    fn infer(&self, input: TensorInput<'_>) -> AppResult<TensorOutput> {
        let expected = input.shape.iter().try_fold(1_i64, |total, value| {
            total.checked_mul(*value).ok_or(AppError::InvalidInput)
        })?;
        if expected != i64::try_from(input.data.len()).map_err(|_| AppError::InvalidInput)?
            || !self.head.accepts(self.image_spec, input.shape)
            || (!input.validated && !super::output::all_finite(input.data))
        {
            return Err(AppError::InvalidInput);
        }
        let (mut data, shape) = if self.coreml && input.shape[0] > 1 {
            self.forward_each(input.data, input.shape)?
        } else {
            self.forward(input.data, input.shape)?
        };
        let (rows, columns) = self.head.output_dims(self.labels.len(), &shape)?;
        if data.len() != rows.checked_mul(columns).ok_or(AppError::Internal)?
            || !super::output::all_finite(&data)
        {
            return Err(AppError::Internal);
        }
        if self.head == Head::Classifier {
            super::output::softmax_rows_in_place(&mut data, columns);
        }
        Ok(TensorOutput { data, shape })
    }
}

#[cfg(test)]
#[path = "onnx_tests.rs"]
mod tests;
