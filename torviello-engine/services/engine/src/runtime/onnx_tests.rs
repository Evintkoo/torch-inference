// Copyright (c) 2026 Torviello.
//! The ONNX adapter on the bundled 3x32x32 five-class demo model, run by the real ONNX Runtime.
use std::path::{Path, PathBuf};

use super::load;
use crate::error::AppError;
use crate::runtime::test_support::record;
use crate::runtime::{ImageSpec, ModelRecord, ONNX_FORMAT, TensorInput};

const LABELS: [&str; 5] = ["red", "green", "blue", "bright", "dark"];

fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../torviello-bench/benchmarks/fixtures/models/engine-demo-torchscript.onnx")
}

fn spec(labels: &[&str]) -> ModelRecord {
    let mut model = record("demo", ONNX_FORMAT, "classification", labels);
    model.input_height = 32;
    model.input_width = 32;
    model
}

fn size() -> u64 {
    std::fs::metadata(demo()).expect("fixture").len()
}

#[test]
fn a_model_over_the_size_cap_is_refused_and_one_at_the_cap_loads() {
    let model = spec(&LABELS);
    assert!(matches!(
        load(&model, &demo(), size() - 1, 0),
        Err(AppError::ModelTooLarge)
    ));
    assert!(load(&model, &demo(), size(), 0).is_ok());
    assert!(matches!(
        load(&model, &demo().with_extension("missing"), size(), 0),
        Err(AppError::ModelNotReady)
    ));
}

#[test]
fn a_record_the_adapter_cannot_serve_is_refused_before_a_session_is_built() {
    let mut other_task = spec(&LABELS);
    other_task.task = "detection".to_owned();
    let mut no_labels = spec(&[]);
    no_labels.input_channels = 3;
    let mut empty_label = spec(&LABELS);
    empty_label.labels[1].clear();
    let mut zero_height = spec(&LABELS);
    zero_height.input_height = 0;
    let mut huge_width = spec(&LABELS);
    huge_width.input_width = 4_097;
    for (name, model) in [
        ("task", other_task),
        ("labels", no_labels),
        ("empty label", empty_label),
        ("height", zero_height),
        ("width", huge_width),
    ] {
        assert!(
            matches!(
                load(&model, &demo(), size(), 0),
                Err(AppError::BackendUnavailable)
            ),
            "{name}"
        );
    }
}

#[test]
fn a_loaded_model_reports_itself_and_answers_a_softmax_with_a_thread_cap_applied() {
    let runtime = load(&spec(&LABELS), &demo(), size(), 2).expect("load");
    assert_eq!(runtime.format(), ONNX_FORMAT);
    assert_eq!(runtime.labels(), LABELS);
    assert_eq!(
        runtime.image_spec(),
        Some(ImageSpec {
            channels: 3,
            height: 32,
            width: 32
        })
    );
    let data = vec![0.25_f32; 3 * 32 * 32];
    let output = runtime
        .infer(TensorInput {
            data: &data,
            shape: &[1, 3, 32, 32],
        })
        .expect("infer");
    assert_eq!(output.shape, [1, 5]);
    assert!((output.data.iter().sum::<f32>() - 1.0).abs() < 1e-5);
}

#[test]
fn an_input_that_does_not_fit_the_model_is_invalid() {
    let runtime = load(&spec(&LABELS), &demo(), size(), 0).expect("load");
    let data = vec![0.0_f32; 3 * 32 * 32];
    for shape in [[1_i64, 3, 32, 31], [0, 3, 32, 32], [1, 1, 32, 32]] {
        assert!(matches!(
            runtime.infer(TensorInput {
                data: &data,
                shape: &shape
            }),
            Err(AppError::InvalidInput)
        ));
    }
    let mut nan = data.clone();
    nan[7] = f32::NAN;
    assert!(matches!(
        runtime.infer(TensorInput {
            data: &nan,
            shape: &[1, 3, 32, 32]
        }),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_model_whose_output_width_differs_from_the_label_count_answers_internal() {
    let runtime = load(&spec(&["red", "green", "blue"]), &demo(), size(), 0).expect("load");
    let data = vec![0.5_f32; 3 * 32 * 32];
    assert!(matches!(
        runtime.infer(TensorInput {
            data: &data,
            shape: &[1, 3, 32, 32]
        }),
        Err(AppError::Internal)
    ));
}
