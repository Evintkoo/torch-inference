// Copyright (c) 2026 Torviello.
//! The `TorchScript` adapter against real traced modules saved to disk and run by libtorch.
use std::path::PathBuf;

use tch::{CModule, Device, Kind, Tensor};

use super::{Head, TorchScriptModel, load};
use crate::config::Accelerators;
use crate::error::AppError;
use crate::runtime::device::{DeviceDecision, DeviceSupport, FallbackPolicy, decide};
use crate::runtime::layout::InputLayout;
use crate::runtime::test_support::{record, scratch};
use crate::runtime::{
    ImageSpec, Runtime, TASK_CLASSIFICATION, TASK_TENSOR, TORCHSCRIPT_FORMAT, TensorInput,
};

const SPEC: ImageSpec = ImageSpec {
    channels: 3,
    height: 4,
    width: 4,
};

fn cpu() -> DeviceDecision {
    decide(
        &Accelerators::default(),
        DeviceSupport::default(),
        FallbackPolicy::Cpu,
    )
    .expect("cpu decision")
}

/// Trace `body` over a `[1, 3, 4, 4]` example and save it as a `TorchScript` archive.
fn module(name: &str, body: impl Fn(&Tensor) -> Tensor) -> PathBuf {
    let example = Tensor::ones([1, 3, 4, 4], (Kind::Float, Device::Cpu));
    let traced = CModule::create_by_tracing("m", "forward", &[example], &mut |inputs| {
        vec![body(&inputs[0])]
    })
    .expect("trace");
    let path = scratch(name).join("asset.bin");
    traced.save(&path).expect("save");
    path
}

/// `[1, 3]` channel means: a classifier over three labels.
fn channel_means(x: &Tensor) -> Tensor {
    x.mean_dim(&[2_i64, 3][..], false, Kind::Float)
}

fn labels(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn load_head(
    path: &std::path::Path,
    labels: Vec<String>,
    head: Head,
) -> Result<TorchScriptModel, AppError> {
    TorchScriptModel::load(path, labels, SPEC, head, 1 << 30, &cpu())
}

fn input(data: &[f32], shape: &[i64]) -> TensorInput<'static> {
    TensorInput::new(
        Box::leak(data.to_vec().into_boxed_slice()),
        Box::leak(shape.to_vec().into_boxed_slice()),
    )
}

#[test]
fn a_task_no_head_serves_is_refused_at_load() {
    let path = module("task", channel_means);
    let odd = record("m", TORCHSCRIPT_FORMAT, "translation", &["a", "b", "c"]);
    assert!(matches!(
        load(&odd, &path, 1 << 30, &cpu(), InputLayout::Nchw),
        Err(AppError::BackendUnavailable)
    ));
}

#[test]
fn a_loaded_model_carries_its_image_preparation() {
    let path = module("prep", channel_means);
    let mut model = record(
        "m",
        TORCHSCRIPT_FORMAT,
        TASK_CLASSIFICATION,
        &["a", "b", "c"],
    );
    model.image_mean = vec![0.1, 0.2, 0.3];
    model.image_std = vec![0.4, 0.5, 0.6];
    let runtime = load(&model, &path, 1 << 30, &cpu(), InputLayout::Nchw).expect("load");
    assert_eq!(runtime.image_prep().mean, [0.1, 0.2, 0.3]);
    assert_eq!(runtime.image_prep().std, [0.4, 0.5, 0.6]);
}

#[test]
fn an_asset_over_the_size_cap_or_a_bad_label_set_is_refused() {
    let path = module("caps", channel_means);
    let size = std::fs::metadata(&path).expect("meta").len();
    assert!(matches!(
        TorchScriptModel::load(
            &path,
            labels(&["a", "b", "c"]),
            SPEC,
            Head::Classifier,
            size - 1,
            &cpu()
        ),
        Err(AppError::ModelTooLarge)
    ));
    for bad in [labels(&[]), labels(&["a", ""])] {
        assert!(matches!(
            load_head(&path, bad, Head::Classifier),
            Err(AppError::BackendUnavailable)
        ));
    }
    assert!(
        load_head(&path, labels(&[]), Head::Tensor).is_ok(),
        "a tensor model needs no labels"
    );
}

#[test]
fn a_classifier_reports_its_adapter_identity_and_softmaxes_its_logits() {
    let path = module("classifier", channel_means);
    let model = load_head(&path, labels(&["a", "b", "c"]), Head::Classifier).expect("load");
    assert_eq!(model.format(), TORCHSCRIPT_FORMAT);
    assert_eq!((model.backend(), model.device()), ("cpu", "cpu"));
    assert_eq!(model.task(), TASK_CLASSIFICATION);
    assert_eq!(model.image_spec(), Some(SPEC));
    assert_eq!(model.sample_rate(), None);
    assert_eq!(model.language(), None);
    let ones = [1.0_f32; 48];
    let output = model.infer(input(&ones, &[1, 3, 4, 4])).expect("infer");
    assert_eq!(output.shape, [1, 3]);
    assert!(output.data.iter().all(|p| (p - 1.0 / 3.0).abs() < 1e-6));
}

#[test]
fn the_device_name_follows_the_device_the_model_was_placed_on() {
    let path = module("device", channel_means);
    let mut model = load_head(&path, labels(&["a", "b", "c"]), Head::Classifier).expect("load");
    for (device, name) in [
        (Device::Vulkan, "vulkan"),
        (Device::Mps, "metal"),
        (Device::Cpu, "cpu"),
    ] {
        model.device = device;
        assert_eq!(model.device(), name);
        assert_eq!(model.backend(), name);
    }
}

#[test]
fn heads_without_an_image_input_report_none_and_audio_heads_report_their_rate() {
    let path = module("heads", channel_means);
    let tensor = load_head(&path, labels(&[]), Head::Tensor).expect("tensor");
    assert_eq!(tensor.task(), TASK_TENSOR);
    assert_eq!(
        (tensor.image_spec(), tensor.sample_rate(), tensor.language()),
        (None, None, None)
    );
    let speech = Head::Speech {
        sample_rate: 16_000,
        language: Some("id".to_owned()),
    };
    let speech = load_head(&path, labels(&["a"]), speech).expect("speech");
    assert_eq!(
        (speech.image_spec(), speech.sample_rate(), speech.language()),
        (None, Some(16_000), Some("id"))
    );
    let synthesis = Head::Synthesis {
        sample_rate: 22_050,
        language: None,
    };
    let synthesis = load_head(&path, labels(&["a"]), synthesis).expect("synthesis");
    assert_eq!(
        (
            synthesis.image_spec(),
            synthesis.sample_rate(),
            synthesis.language()
        ),
        (None, Some(22_050), None)
    );
}

#[test]
fn an_input_whose_shape_or_values_the_head_refuses_never_reaches_the_module() {
    let path = module("refuse", channel_means);
    let classifier = load_head(&path, labels(&["a", "b", "c"]), Head::Classifier).expect("load");
    let ones = [1.0_f32; 48];
    assert!(matches!(
        classifier.infer(input(&ones, &[1, 3, 4, 3])),
        Err(AppError::InvalidInput)
    ));
    assert!(matches!(
        classifier.infer(input(&ones[..47], &[1, 3, 4, 4])),
        Err(AppError::InvalidInput)
    ));
    let mut nan = ones;
    nan[0] = f32::NAN;
    assert!(matches!(
        classifier.infer(input(&nan, &[1, 3, 4, 4])),
        Err(AppError::InvalidInput)
    ));
    let tensor = load_head(&path, labels(&[]), Head::Tensor).expect("tensor");
    assert!(matches!(
        tensor.infer(input(&[1.0; 9], &[1; 9])),
        Err(AppError::InvalidInput)
    ));
    assert!(matches!(
        tensor.infer(input(&[], &[0, 3, 4, 4])),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_module_that_returns_non_finite_values_is_an_internal_error() {
    let path = module("nan", |x| channel_means(x) * f64::NAN);
    let model = load_head(&path, labels(&["a", "b", "c"]), Head::Classifier).expect("load");
    let ones = [1.0_f32; 48];
    assert!(matches!(
        model.infer(input(&ones, &[1, 3, 4, 4])),
        Err(AppError::Internal)
    ));
}

#[test]
fn an_output_that_does_not_match_the_label_count_is_an_internal_error() {
    let path = module("columns", |x| channel_means(x).narrow(1, 0, 2));
    let model = load_head(&path, labels(&["a", "b", "c"]), Head::Classifier).expect("load");
    let ones = [1.0_f32; 48];
    assert!(matches!(
        model.infer(input(&ones, &[1, 3, 4, 4])),
        Err(AppError::Internal)
    ));
    let detector = load_head(&path, labels(&["a"]), Head::Detector).expect("detector");
    assert!(matches!(
        detector.infer(input(&ones, &[1, 3, 4, 4])),
        Err(AppError::Internal)
    ));
}

#[test]
fn audio_tasks_load_with_the_rate_and_language_of_their_record() {
    let path = module("audio", channel_means);
    for (task, expected) in [("tts", "tts"), ("stt", "stt")] {
        let mut audio = record("m", TORCHSCRIPT_FORMAT, task, &["a"]);
        audio.sample_rate = 22_050;
        audio.language = Some("id".to_owned());
        let model = load(&audio, &path, 1 << 30, &cpu(), InputLayout::Nchw).expect("load");
        assert_eq!(model.task(), expected);
        assert_eq!(model.sample_rate(), Some(22_050));
        assert_eq!(model.language(), Some("id"));
        assert_eq!(model.image_spec(), None);
    }
}
