// Copyright (c) 2026 Torviello.
//! Runtime-facing types: the adapter trait, its tensors and the slot snapshot.
use serde::{Deserialize, Serialize};

use super::LoadState;
use super::layout::InputLayout;
use crate::api::classify::prep::{AS_TODAY, ImagePrep};
use crate::error::AppResult;

/// Reference adapter format. It is a small linear classifier, not `TorchScript`.
pub const REFERENCE_FORMAT: &str = "torviello-tensor-v1";
/// `TorchScript` format executed through libtorch on CPU.
pub const TORCHSCRIPT_FORMAT: &str = "torchscript";
/// ONNX Runtime format (feature `onnx`); serves every task.
pub const ONNX_FORMAT: &str = "onnx";
/// Task names the adapters serve.
pub const TASK_CLASSIFICATION: &str = "classification";
pub const TASK_DETECTION: &str = "detection";
pub const TASK_TRANSCRIPTION: &str = "stt";
pub const TASK_TENSOR: &str = "tensor";
pub const TASK_SYNTHESIS: &str = "tts";

/// What a detection model answers with (registry key `detector_output`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DetectorOutput {
    /// One tensor of `5 + classes` rows that overlap and need removal.
    Rows,
    /// `logits` and `pred_boxes`, one box per object (D-FINE, RT-DETR).
    Detr,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelSlot {
    pub model_id: String,
    pub state: LoadState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precision: Option<String>,
    pub references: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loaded_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSpec {
    pub channels: u32,
    pub height: u32,
    pub width: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct TensorInput<'a> {
    pub data: &'a [f32],
    pub shape: &'a [i64],
    /// The API boundary already checked every value is finite, so a backend
    /// may skip its own input scan. Only [`TensorInput::validated`] sets it.
    pub validated: bool,
}

impl<'a> TensorInput<'a> {
    /// An input whose values have not been checked; backends scan it.
    #[must_use]
    pub const fn new(data: &'a [f32], shape: &'a [i64]) -> Self {
        Self {
            data,
            shape,
            validated: false,
        }
    }

    /// An input whose values the caller has already checked to be finite
    /// (`/infer` validates at the API boundary).
    #[must_use]
    pub const fn validated(data: &'a [f32], shape: &'a [i64]) -> Self {
        Self {
            data,
            shape,
            validated: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TensorOutput {
    pub data: Vec<f32>,
    pub shape: Vec<i64>,
}

pub trait Runtime: Send + Sync {
    fn backend(&self) -> &'static str {
        "cpu"
    }

    fn device(&self) -> &'static str {
        "cpu"
    }

    fn format(&self) -> &'static str;

    /// Task the loaded model serves; routes refuse models of another task.
    fn task(&self) -> &'static str {
        "classification"
    }

    fn labels(&self) -> &[String];

    fn image_spec(&self) -> Option<ImageSpec> {
        None
    }

    /// How the picture is prepared for this model.
    fn image_prep(&self) -> &ImagePrep {
        &AS_TODAY
    }

    /// Whether a detector's boxes still need overlap removal.
    fn suppresses_overlaps(&self) -> bool {
        true
    }

    /// Sample rate in Hz for audio models.
    fn sample_rate(&self) -> Option<u32> {
        None
    }

    /// Language an audio model transcribes.
    fn language(&self) -> Option<&str> {
        None
    }

    fn infer(&self, input: TensorInput<'_>) -> AppResult<TensorOutput>;

    /// Memory order the classifier's image input must be written in.
    fn input_layout(&self) -> InputLayout {
        InputLayout::Nchw
    }
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
