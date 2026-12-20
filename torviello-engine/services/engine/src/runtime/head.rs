// Copyright (c) 2026 Torviello.
//! What each task head takes in and gives out, for adapters that run a generic graph
//! (the ONNX adapter). The rules are those of the `TorchScript` adapter, so one model gives
//! the same answer shape on either backend. Pure: tested without a runtime.
use super::{
    AppError, AppResult, ImageSpec, TASK_CLASSIFICATION, TASK_DETECTION, TASK_SYNTHESIS,
    TASK_TENSOR, TASK_TRANSCRIPTION,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Head {
    /// `[batch, classes]` logits, softmaxed by the adapter.
    Classifier,
    /// `[batch, rows, 5 + classes]` raw rows, decoded by the detection route.
    Detector,
    /// Any float tensor in, any float tensor out (rank 1 to 8).
    Tensor,
    /// `[1, tokens]` float ids in, `[1, samples]` waveform out.
    Synthesis {
        sample_rate: u32,
        language: Option<String>,
    },
    /// `[1, samples]` waveform in, `[1, frames, vocab]` CTC logits out.
    Speech {
        sample_rate: u32,
        language: Option<String>,
    },
}

impl Head {
    /// The head that serves `task`, or `None` for a task no adapter serves.
    pub(super) fn for_task(task: &str, sample_rate: u32, language: Option<String>) -> Option<Self> {
        match task {
            TASK_CLASSIFICATION => Some(Self::Classifier),
            TASK_DETECTION => Some(Self::Detector),
            TASK_TENSOR => Some(Self::Tensor),
            TASK_SYNTHESIS => Some(Self::Synthesis {
                sample_rate,
                language,
            }),
            TASK_TRANSCRIPTION => Some(Self::Speech {
                sample_rate,
                language,
            }),
            _ => None,
        }
    }

    pub(super) const fn task(&self) -> &'static str {
        match self {
            Self::Classifier => TASK_CLASSIFICATION,
            Self::Detector => TASK_DETECTION,
            Self::Tensor => TASK_TENSOR,
            Self::Synthesis { .. } => TASK_SYNTHESIS,
            Self::Speech { .. } => TASK_TRANSCRIPTION,
        }
    }

    /// Whether a model of this head has a label set (a tensor model has none).
    pub(super) fn needs_labels(&self) -> bool {
        *self != Self::Tensor
    }

    /// Whether the head reads an image, so the record's image spec describes its input.
    pub(super) const fn reads_image(&self) -> bool {
        matches!(self, Self::Classifier | Self::Detector)
    }

    pub(super) fn accepts(&self, spec: ImageSpec, shape: &[i64]) -> bool {
        match self {
            Self::Synthesis { .. } => {
                shape.len() == 2 && shape[0] == 1 && (1..=1_000).contains(&shape[1])
            }
            Self::Tensor => (1..=8).contains(&shape.len()) && shape.iter().all(|dim| *dim > 0),
            Self::Speech { .. } => shape.len() == 2 && shape[0] == 1 && shape[1] > 0,
            Self::Classifier | Self::Detector => {
                shape.len() == 4
                    && shape[0] >= 1
                    && shape[1] == i64::from(spec.channels)
                    && shape[2] == i64::from(spec.height)
                    && shape[3] == i64::from(spec.width)
            }
        }
    }

    /// Validate an output shape against the head and return (rows, columns) of the flattened data.
    pub(super) fn output_dims(&self, labels: usize, shape: &[i64]) -> AppResult<(usize, usize)> {
        let dims = shape
            .iter()
            .map(|dim| usize::try_from(*dim).map_err(|_| AppError::Internal))
            .collect::<AppResult<Vec<usize>>>()?;
        match (self, dims.as_slice()) {
            (Self::Tensor, dims) if (1..=8).contains(&dims.len()) => {
                Ok((dims.iter().product::<usize>(), 1))
            }
            (Self::Classifier, [rows, columns]) if *columns == labels => Ok((*rows, *columns)),
            (Self::Synthesis { .. }, [1, samples]) => Ok((1, *samples)),
            (Self::Speech { .. }, [1, frames, vocab]) if *vocab == labels => Ok((*frames, *vocab)),
            (Self::Detector, [batch, boxes, width]) if *width == 5 + labels => {
                Ok((batch.checked_mul(*boxes).ok_or(AppError::Internal)?, *width))
            }
            _ => Err(AppError::Internal),
        }
    }
}

#[cfg(test)]
#[path = "head_tests.rs"]
mod tests;
