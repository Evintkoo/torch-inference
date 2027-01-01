// Copyright (c) 2026 Torviello.
//! Logits and boxes turned into detector rows, on plain numbers and through the
//! real ONNX Runtime.
use std::path::{Path, PathBuf};

use super::{fuse, rows};
use crate::config::OnnxSessions;
use crate::error::{AppError, AppResult};
use crate::model::ModelRecord;
use crate::runtime::onnx::load_on;
use crate::runtime::test_support::{capture, record, scratch};
use crate::runtime::{DetectorOutput, ImageSpec, ONNX_FORMAT, Runtime, TensorInput};

const SPEC: ImageSpec = ImageSpec {
    channels: 3,
    height: 640,
    width: 640,
};

#[test]
fn logits_and_boxes_become_rows() {
    let found = fuse(&[0.0, 2.0], &[0.5, 0.5, 0.2, 0.4], 2, SPEC).expect("fuse");
    assert_eq!(found[..6], [320.0, 320.0, 128.0, 256.0, 1.0, 0.5]);
    assert!((found[6] - 0.880_797).abs() < 1e-6, "{}", found[6]);
    let wide = ImageSpec { width: 100, ..SPEC };
    let two = fuse(&[0.0, 0.0], &[0.5; 8], 1, wide).expect("two queries");
    assert_eq!(two, [[50.0, 320.0, 50.0, 320.0, 1.0, 0.5]; 2].concat());
}

#[test]
fn outputs_that_disagree_or_are_not_finite_are_wrong_output() {
    let boxes = [0.5_f32; 4];
    for (logits, boxes, classes) in [
        (&[0.0_f32; 3][..], &boxes[..], 2),
        (&[0.0; 2], &boxes[..3], 2),
        (&[0.0; 4], &boxes[..], 2),
        (&[0.0; 2], &boxes[..], 0),
        (&[0.0, f32::INFINITY], &boxes[..], 2),
        (&[0.0, 0.0], &[0.5, f32::NAN, 0.5, 0.5], 2),
    ] {
        assert!(matches!(
            fuse(logits, boxes, classes, SPEC),
            Err(AppError::Internal)
        ));
    }
}

#[test]
fn the_two_shapes_must_name_the_same_batch_queries_and_classes() {
    let (logits, boxes) = ([0.0_f32; 4], [0.5_f32; 8]);
    let answer = |logit_shape: &[i64], box_shape: &[i64], classes| {
        rows((logit_shape, &logits), (box_shape, &boxes), classes, SPEC)
    };
    let (data, shape) = answer(&[1, 2, 2], &[1, 2, 4], 2).expect("rows");
    assert_eq!((data.len(), shape), (14, vec![1, 2, 7]));
    for (logit_shape, box_shape, classes) in [
        (&[1_i64, 2, 2][..], &[1_i64, 2, 4][..], 4),
        (&[2, 1, 2], &[1, 2, 4], 2),
        (&[1, 2, 2], &[1, 4, 2], 2),
        (&[1, 1, 4], &[1, 2, 4], 4),
        (&[2, 2], &[1, 2, 4], 2),
        (&[1, 2, 2], &[2, 4], 2),
    ] {
        assert!(
            matches!(
                answer(logit_shape, box_shape, classes),
                Err(AppError::Internal)
            ),
            "{logit_shape:?} {box_shape:?}"
        );
    }
}

#[test]
fn a_box_keeps_its_order_when_no_two_numbers_are_alike() {
    let tall = ImageSpec { width: 100, ..SPEC };
    let found = fuse(&[0.0], &[0.3, 0.7, 0.2, 0.4], 1, tall).expect("fuse");
    for (value, expected) in found.iter().zip([30.0, 448.0, 20.0, 256.0, 1.0, 0.5]) {
        assert!((value - expected).abs() < 1e-4, "{found:?}");
    }
}

#[test]
fn each_image_of_a_batch_keeps_its_own_rows() {
    let spec = ImageSpec {
        height: 10,
        width: 10,
        ..SPEC
    };
    let logits = [0.0, 2.0];
    let boxes = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
    let (data, shape) = rows((&[2, 1, 1], &logits), (&[2, 1, 4], &boxes), 1, spec).expect("rows");
    assert_eq!(shape, [2, 1, 6]);
    let expected = [
        1.0, 2.0, 3.0, 4.0, 1.0, 0.5, 5.0, 6.0, 7.0, 8.0, 1.0, 0.880_797,
    ];
    for (value, expected) in data.iter().zip(expected) {
        assert!((value - expected).abs() < 1e-5, "{data:?}");
    }
    assert_eq!(data.len(), expected.len());
}

fn engine_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn detr(labels: &[&str]) -> ModelRecord {
    let mut model = record("tiny-detr", ONNX_FORMAT, "detection", labels);
    (model.input_height, model.input_width) = (32, 32);
    model.detector_output = Some(DetectorOutput::Detr);
    model
}

fn load(model: &ModelRecord, path: &Path) -> AppResult<std::sync::Arc<dyn Runtime>> {
    let sessions = OnnxSessions { cpu: 1, coreml: 1 };
    load_on(model, path, 1 << 20, (1, sessions), None)
}

fn fixture() -> PathBuf {
    engine_dir().join("tests/fixtures/tiny-detr.onnx")
}

#[test]
fn a_model_without_the_named_outputs_is_refused() {
    let one_output = engine_dir()
        .join("../../../torviello-bench/benchmarks/fixtures/models/engine-demo-detector.onnx");
    let mut model = detr(&["square", "marker"]);
    (model.input_height, model.input_width) = (64, 64);
    assert!(matches!(
        load(&model, &one_output),
        Err(AppError::BackendUnavailable)
    ));
    model.detector_output = None;
    assert!(load(&model, &one_output).is_ok(), "the same file as rows");
}

#[test]
fn a_missing_output_is_named_once_at_load() {
    // The fixture with one output renamed: same length, so the file stays valid.
    let mut bytes = std::fs::read(fixture()).expect("fixture");
    let found: Vec<usize> = (0..bytes.len() - 10)
        .filter(|&at| &bytes[at..at + 10] == b"pred_boxes")
        .collect();
    assert_ne!(found.len(), 0);
    for at in found {
        bytes[at + 9] = b'z';
    }
    let dir = scratch("detr-missing");
    let renamed = dir.join("renamed.onnx");
    std::fs::write(&renamed, bytes).expect("model");
    let (answer, events) = capture(|| load(&detr(&["cat", "dog"]), &renamed));
    assert!(matches!(answer, Err(AppError::BackendUnavailable)));
    let errors: Vec<_> = events
        .iter()
        .filter(|line| line["level"] == "ERROR")
        .collect();
    assert_eq!(errors.len(), 1, "{events:?}");
    let fields = &errors[0]["fields"];
    assert_eq!(fields["event"], "detector_output_missing");
    assert_eq!(fields["model_id"], "tiny-detr");
    assert_eq!(fields["output"], "pred_boxes");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_detr_model_answers_rows_by_output_name_and_keeps_its_overlaps() {
    let runtime = load(&detr(&["cat", "dog"]), &fixture()).expect("load");
    assert!(!runtime.suppresses_overlaps());
    let image = vec![0.5_f32; 3 * 32 * 32];
    let input = TensorInput::new(&image, &[1, 3, 32, 32]);
    let output = runtime.infer(input).expect("infer");
    assert_eq!(output.shape, [1, 3, 7]);
    assert_eq!(output.data[..5], [16.0, 16.0, 6.4, 12.8, 1.0]);
    assert!((output.data[5] - 0.880_797).abs() < 1e-6);
    let narrow = load(&detr(&["cat", "dog", "fox"]), &fixture()).expect("load");
    assert!(matches!(narrow.infer(input), Err(AppError::Internal)));
}
