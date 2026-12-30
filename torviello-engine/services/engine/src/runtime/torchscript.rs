// Copyright (c) 2026 Torviello.
//! `TorchScript` execution adapter. The HTTP layer never depends on `tch` types.
use std::path::Path;
use std::sync::Arc;

use super::device::DeviceDecision;
use super::layout::InputLayout;
use super::{
    AppError, AppResult, ImageSpec, MAX_CLASSES, ModelRecord, Runtime, TASK_CLASSIFICATION,
    TASK_DETECTION, TASK_SYNTHESIS, TASK_TENSOR, TASK_TRANSCRIPTION, TORCHSCRIPT_FORMAT,
    TensorInput, TensorOutput,
};
use crate::api::classify::prep::ImagePrep;

const MAX_IMAGE_DIM: u32 = 4_096;

pub(super) fn load(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    decision: &DeviceDecision,
    layout: InputLayout,
) -> AppResult<Arc<dyn Runtime>> {
    let spec = ImageSpec {
        channels: record.input_channels,
        height: record.input_height,
        width: record.input_width,
    };
    let head = match record.task.as_str() {
        TASK_CLASSIFICATION => Head::Classifier,
        TASK_DETECTION => Head::Detector,
        TASK_TENSOR => Head::Tensor,
        TASK_SYNTHESIS => Head::Synthesis {
            sample_rate: record.sample_rate,
            language: record.language.clone(),
        },
        TASK_TRANSCRIPTION => Head::Speech {
            sample_rate: record.sample_rate,
            language: record.language.clone(),
        },
        _ => return Err(AppError::BackendUnavailable),
    };
    Ok(Arc::new(
        TorchScriptModel::load(path, record.labels.clone(), spec, head, max_bytes, decision)?
            .with_layout(layout)
            .with_prep(ImagePrep::of(record)),
    ))
}

/// What the traced module returns. A classifier yields `[batch, classes]` logits
/// that are softmaxed here; a detector yields `[batch, rows, 5 + classes]` raw
/// rows that the detection route decodes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Head {
    Classifier,
    Detector,
    /// `[1, tokens]` float ids in, `[1, samples]` waveform out.
    Synthesis {
        sample_rate: u32,
        language: Option<String>,
    },
    /// Any float tensor in, any float tensor out (rank 1 to 8).
    Tensor,
    /// `[1, samples]` waveform in, `[1, frames, vocab]` CTC logits out.
    Speech {
        sample_rate: u32,
        language: Option<String>,
    },
}

pub(super) struct TorchScriptModel {
    head: Head,
    module: tch::CModule,
    labels: Vec<String>,
    image_spec: ImageSpec,
    prep: ImagePrep,
    device: tch::Device,
    /// Memory order of a classifier's image input; `Nchw` for every other head.
    layout: InputLayout,
}

fn tch_device(decision: &DeviceDecision) -> tch::Device {
    match decision.selected {
        #[cfg(all(feature = "metal", target_os = "macos"))]
        "metal" => tch::Device::Mps,
        #[cfg(feature = "vulkan")]
        "vulkan" => tch::Device::Vulkan,
        _ => tch::Device::Cpu,
    }
}

/// Load on the CPU, then move to an accelerator as fp32. Loading straight onto
/// MPS fails for any module that stores float64 constants ("MPS framework
/// doesn't support float64", libtorch 2.15), including the bundled demo
/// classifier; casting after a CPU load works and keeps the declared precision.
fn load_module(path: &Path, device: tch::Device) -> AppResult<tch::CModule> {
    let mut module = tch::CModule::load_on_device(path, tch::Device::Cpu)
        .map_err(|_| AppError::BackendUnavailable)?;
    if device != tch::Device::Cpu {
        module.to(device, tch::Kind::Float, false);
    }
    Ok(module)
}

impl TorchScriptModel {
    fn load(
        path: &Path,
        labels: Vec<String>,
        image_spec: ImageSpec,
        head: Head,
        max_bytes: u64,
        decision: &DeviceDecision,
    ) -> AppResult<Self> {
        let metadata = std::fs::metadata(path).map_err(|_| AppError::ModelNotReady)?;
        if metadata.len() > max_bytes {
            return Err(AppError::ModelTooLarge);
        }
        let labels_ok =
            head == Head::Tensor || !(labels.is_empty() || labels.iter().any(String::is_empty));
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
        let device = tch_device(decision);
        let module = load_module(path, device)?;
        Ok(Self {
            head,
            module,
            labels,
            image_spec,
            prep: ImagePrep::default(),
            device,
            layout: InputLayout::Nchw,
        })
    }

    fn with_prep(mut self, prep: ImagePrep) -> Self {
        self.prep = prep;
        self
    }

    /// Only a classifier reads its image input in another layout.
    fn with_layout(mut self, layout: InputLayout) -> Self {
        if self.head == Head::Classifier {
            self.layout = layout;
        }
        self
    }
}

impl Runtime for TorchScriptModel {
    fn backend(&self) -> &'static str {
        self.device()
    }

    fn device(&self) -> &'static str {
        match self.device {
            tch::Device::Vulkan => "vulkan",
            tch::Device::Mps => "metal",
            _ => "cpu",
        }
    }

    fn format(&self) -> &'static str {
        TORCHSCRIPT_FORMAT
    }

    fn task(&self) -> &'static str {
        match &self.head {
            Head::Classifier => TASK_CLASSIFICATION,
            Head::Detector => TASK_DETECTION,
            Head::Tensor => TASK_TENSOR,
            Head::Synthesis { .. } => TASK_SYNTHESIS,
            Head::Speech { .. } => TASK_TRANSCRIPTION,
        }
    }

    fn labels(&self) -> &[String] {
        &self.labels
    }

    fn image_spec(&self) -> Option<ImageSpec> {
        match &self.head {
            Head::Speech { .. } | Head::Synthesis { .. } | Head::Tensor => None,
            _ => Some(self.image_spec),
        }
    }

    fn image_prep(&self) -> &ImagePrep {
        &self.prep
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

    fn input_layout(&self) -> InputLayout {
        self.layout
    }

    fn infer(&self, input: TensorInput<'_>) -> AppResult<TensorOutput> {
        let expected = input.shape.iter().try_fold(1_i64, |total, value| {
            total.checked_mul(*value).ok_or(AppError::InvalidInput)
        })?;
        let shape_ok = match &self.head {
            Head::Synthesis { .. } => {
                input.shape.len() == 2
                    && input.shape[0] == 1
                    && (1..=1_000).contains(&input.shape[1])
            }
            Head::Tensor => {
                (1..=8).contains(&input.shape.len()) && input.shape.iter().all(|dim| *dim > 0)
            }
            Head::Speech { .. } => {
                input.shape.len() == 2 && input.shape[0] == 1 && input.shape[1] > 0
            }
            _ => {
                input.shape.len() == 4
                    && input.shape[1] == i64::from(self.image_spec.channels)
                    && input.shape[2] == i64::from(self.image_spec.height)
                    && input.shape[3] == i64::from(self.image_spec.width)
            }
        };
        if expected != i64::try_from(input.data.len()).map_err(|_| AppError::InvalidInput)?
            || !shape_ok
            || (!input.validated && !super::output::all_finite(input.data))
        {
            return Err(AppError::InvalidInput);
        }
        let tensor = self.input_tensor(&input).to_device(self.device);
        let output =
            tch::no_grad(|| self.module.forward_ts(&[tensor])).map_err(|_| AppError::Internal)?;
        let shape = output.size();
        let (rows, columns) = self.output_dims(&shape)?;
        let mut data = Vec::<f32>::try_from(
            output
                .to_kind(tch::Kind::Float)
                .to_device(tch::Device::Cpu)
                .reshape([-1]),
        )
        .map_err(|_| AppError::Internal)?;
        if data.len() != rows.checked_mul(columns).ok_or(AppError::Internal)?
            || !super::output::all_finite(&data)
        {
            return Err(AppError::Internal);
        }
        if matches!(self.head, Head::Classifier) {
            super::output::softmax_rows_in_place(&mut data, columns);
        }
        Ok(TensorOutput { data, shape })
    }
}

impl TorchScriptModel {
    /// The input as a tensor of logical shape `input.shape`. In channels-last
    /// layout the data is `[n, h, w, c]` in memory: view it that way, then
    /// permute (a view, no copy) to the logical `[n, c, h, w]`.
    fn input_tensor(&self, input: &TensorInput<'_>) -> tch::Tensor {
        let flat = tch::Tensor::from_slice(input.data);
        match (self.layout, input.shape) {
            (InputLayout::ChannelsLast, &[n, c, h, w]) => {
                flat.reshape([n, h, w, c]).permute([0, 3, 1, 2])
            }
            _ => flat.reshape(input.shape),
        }
    }

    /// Validate the traced output shape against the head and return
    /// (rows, columns) of the flattened data.
    fn output_dims(&self, shape: &[i64]) -> AppResult<(usize, usize)> {
        let dims = shape
            .iter()
            .map(|dim| usize::try_from(*dim).map_err(|_| AppError::Internal))
            .collect::<AppResult<Vec<usize>>>()?;
        match (&self.head, dims.as_slice()) {
            (Head::Tensor, dims) if (1..=8).contains(&dims.len()) => {
                Ok((dims.iter().product::<usize>(), 1))
            }
            (Head::Classifier, [rows, columns]) if *columns == self.labels.len() => {
                Ok((*rows, *columns))
            }
            (Head::Synthesis { .. }, [1, samples]) => Ok((1, *samples)),
            (Head::Speech { .. }, [1, frames, vocab]) if *vocab == self.labels.len() => {
                Ok((*frames, *vocab))
            }
            (Head::Detector, [batch, boxes, width]) if *width == 5 + self.labels.len() => {
                Ok((batch.checked_mul(*boxes).ok_or(AppError::Internal)?, *width))
            }
            _ => Err(AppError::Internal),
        }
    }
}

#[cfg(test)]
#[path = "torchscript_tests.rs"]
mod tests;
