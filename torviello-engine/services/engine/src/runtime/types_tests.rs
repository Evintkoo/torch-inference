// Copyright (c) 2026 Torviello.
//! The runtime types keep their `crate::runtime` paths and constant values.
use crate::runtime::layout::InputLayout;
use crate::runtime::{
    ImageSpec, ModelSlot, ONNX_FORMAT, REFERENCE_FORMAT, Runtime, TASK_CLASSIFICATION,
    TASK_DETECTION, TASK_SYNTHESIS, TASK_TENSOR, TASK_TRANSCRIPTION, TORCHSCRIPT_FORMAT,
    TensorInput, TensorOutput,
};

struct Bare;

impl Runtime for Bare {
    fn format(&self) -> &'static str {
        REFERENCE_FORMAT
    }
    fn labels(&self) -> &[String] {
        &[]
    }
    fn infer(&self, input: TensorInput<'_>) -> crate::error::AppResult<TensorOutput> {
        Ok(TensorOutput {
            data: input.data.to_vec(),
            shape: input.shape.to_vec(),
        })
    }
}

#[test]
fn moved_runtime_types_keep_their_public_paths() {
    assert_eq!(REFERENCE_FORMAT, "torviello-tensor-v1");
    assert_eq!(TORCHSCRIPT_FORMAT, "torchscript");
    assert_eq!(ONNX_FORMAT, "onnx");
    assert_eq!(TASK_CLASSIFICATION, "classification");
    assert_eq!(TASK_DETECTION, "detection");
    assert_eq!(TASK_TRANSCRIPTION, "stt");
    assert_eq!(TASK_TENSOR, "tensor");
    assert_eq!(TASK_SYNTHESIS, "tts");

    let spec = ImageSpec {
        channels: 3,
        height: 4,
        width: 5,
    };
    assert_eq!(spec, spec);
    let out = Bare
        .infer(TensorInput::new(&[1.0, 2.0], &[2]))
        .expect("echo");
    assert_eq!((out.data, out.shape), (vec![1.0, 2.0], vec![2]));
    assert_eq!(Bare.backend(), "cpu");
    assert_eq!(Bare.device(), "cpu");
    assert_eq!(Bare.task(), "classification");
    assert_eq!(Bare.image_prep(), &crate::api::classify::prep::AS_TODAY);
    assert_eq!(Bare.input_layout(), InputLayout::Nchw);
    assert!(Bare.suppresses_overlaps());
    assert!(Bare.image_spec().is_none() && Bare.sample_rate().is_none());
    assert!(Bare.language().is_none());
    let _: Option<ModelSlot> = None;
}
