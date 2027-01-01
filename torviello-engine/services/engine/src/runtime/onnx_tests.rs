// Copyright (c) 2026 Torviello.
//! The ONNX adapter on the bundled 3x32x32 five-class demo model, run by the real ONNX Runtime.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Head, OnnxModel, Pool, cpu_session, environment, load, load_on};
use crate::api::classify::prep::{ImagePrep, ResizeFilter};
use crate::config::OnnxSessions;
use crate::error::AppError;
use crate::runtime::test_support::record;
use crate::runtime::{ImageSpec, ModelRecord, ONNX_FORMAT, Runtime, TensorInput};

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
    other_task.task = "translation".to_owned();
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
        .infer(TensorInput::new(&data, &[1, 3, 32, 32]))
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
            runtime.infer(TensorInput::new(&data, &shape)),
            Err(AppError::InvalidInput)
        ));
    }
    let mut nan = data.clone();
    nan[7] = f32::NAN;
    assert!(matches!(
        runtime.infer(TensorInput::new(&nan, &[1, 3, 32, 32])),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_model_whose_output_width_differs_from_the_label_count_answers_internal() {
    let runtime = load(&spec(&["red", "green", "blue"]), &demo(), size(), 0).expect("load");
    let data = vec![0.5_f32; 3 * 32 * 32];
    assert!(matches!(
        runtime.infer(TensorInput::new(&data, &[1, 3, 32, 32])),
        Err(AppError::Internal)
    ));
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../torviello-bench/benchmarks/fixtures/models")
        .join(format!("{name}.onnx"))
}

fn load_demo(name: &str, task: &str, labels: &[&str], dims: (u32, u32, u32)) -> Arc<dyn Runtime> {
    let mut model = record(name, ONNX_FORMAT, task, labels);
    (model.input_channels, model.input_height, model.input_width) = dims;
    model.sample_rate = 16_000;
    model.language = Some("en".to_owned());
    load(&model, &fixture(name), 1 << 20, 0).expect("load")
}

#[test]
fn a_loaded_model_carries_its_image_preparation() {
    let plain = load(&spec(&LABELS), &demo(), size(), 1).expect("load");
    assert_eq!(*plain.image_prep(), ImagePrep::default());
    let mut model = spec(&LABELS);
    model.resize_shorter = 36;
    model.resize_filter = ResizeFilter::Bicubic;
    model.image_mean = vec![0.1, 0.2, 0.3];
    model.image_std = vec![0.4, 0.5, 0.6];
    let runtime = load(&model, &demo(), size(), 1).expect("load");
    assert_eq!(
        *runtime.image_prep(),
        ImagePrep {
            resize_shorter: 36,
            filter: ResizeFilter::Bicubic,
            resample: None,
            mean: vec![0.1, 0.2, 0.3],
            std: vec![0.4, 0.5, 0.6],
        }
    );
}

#[test]
fn a_tensor_model_applies_its_graph_to_any_shape() {
    let runtime = load_demo("engine-demo-affine", "tensor", &[], (3, 1, 1));
    assert_eq!(runtime.task(), "tensor");
    assert_eq!(runtime.image_spec(), None);
    assert_eq!((runtime.sample_rate(), runtime.language()), (None, None));
    let output = runtime
        .infer(TensorInput::new(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], &[2, 3]))
        .expect("infer");
    assert_eq!(output.shape, [2, 3]);
    assert_eq!(output.data, [1.0, 3.0, 5.0, 7.0, 9.0, 11.0]);
    assert!(matches!(
        runtime.infer(TensorInput::new(&[1.0], &[])),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_detector_returns_its_raw_rows_and_reports_its_image() {
    let runtime = load_demo(
        "engine-demo-detector",
        "detection",
        &["square", "marker"],
        (3, 64, 64),
    );
    assert_eq!(runtime.task(), "detection");
    assert_eq!(
        runtime.image_spec(),
        Some(ImageSpec {
            channels: 3,
            height: 64,
            width: 64
        })
    );
    let image = vec![0.0_f32; 3 * 64 * 64];
    let output = runtime
        .infer(TensorInput::validated(&image, &[1, 3, 64, 64]))
        .expect("infer");
    assert_eq!(output.shape, [1, 4, 7]);
    assert_eq!(output.data.len(), 28);
}

#[test]
fn a_speech_model_reports_its_rate_and_language_and_returns_ctc_logits() {
    let labels = ["<pad>", "<s>", "</s>", "<unk>", "|", "h", "i", "y", "o"];
    let runtime = load_demo("engine-demo-stt", "stt", &labels, (1, 1, 1));
    assert_eq!(runtime.task(), "stt");
    assert_eq!(
        (runtime.sample_rate(), runtime.language()),
        (Some(16_000), Some("en"))
    );
    assert_eq!(runtime.image_spec(), None);
    let wave = vec![0.1_f32; 1_600];
    let output = runtime
        .infer(TensorInput::new(&wave, &[1, 1_600]))
        .expect("infer");
    assert_eq!(output.shape.len(), 3);
    assert_eq!((output.shape[0], output.shape[2]), (1, 9));
    assert!(matches!(
        runtime.infer(TensorInput::new(&wave, &[2, 800])),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_synthesis_model_turns_token_ids_into_a_waveform() {
    let labels = [
        "<pad>", "<s>", "</s>", "<unk>", "_", "h", "e", "l", "o", "w", "r", "d",
    ];
    let runtime = load_demo("engine-demo-tts", "tts", &labels, (1, 1, 1));
    assert_eq!(runtime.task(), "tts");
    assert_eq!(runtime.sample_rate(), Some(16_000));
    let output = runtime
        .infer(TensorInput::new(&[5.0, 6.0, 7.0], &[1, 3]))
        .expect("infer");
    assert_eq!(output.shape, [1, 1_200]);
    assert!(output.data.iter().any(|sample| sample.abs() > 0.0));
    assert!(matches!(
        runtime.infer(TensorInput::new(&[1.0, 2.0], &[2, 1])),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn a_head_that_needs_labels_is_refused_without_them_but_a_tensor_model_is_not() {
    let mut detector = record("d", ONNX_FORMAT, "detection", &[]);
    (
        detector.input_channels,
        detector.input_height,
        detector.input_width,
    ) = (3, 64, 64);
    assert!(matches!(
        load(&detector, &fixture("engine-demo-detector"), 1 << 20, 0),
        Err(AppError::BackendUnavailable)
    ));
    let runtime = load_demo("engine-demo-affine", "tensor", &[], (3, 1, 1));
    assert_eq!(runtime.labels(), Vec::<String>::new());
}

/// The one-image-per-run path `CoreML` needs, on a CPU session so every target checks it.
#[test]
fn running_images_one_at_a_time_gives_the_rows_of_a_batch() {
    let session = cpu_session(&environment().expect("environment"), &demo(), 1).expect("session");
    let one_by_one = OnnxModel {
        sessions: Pool::new(vec![session]),
        input_name: "input".to_owned(),
        head: Head::Classifier,
        labels: LABELS.map(str::to_owned).to_vec(),
        image_spec: ImageSpec {
            channels: 3,
            height: 32,
            width: 32,
        },
        coreml: true,
        prep: ImagePrep::default(),
        detr: false,
    };
    assert_eq!(
        (one_by_one.backend(), one_by_one.device()),
        ("coreml", "coreml")
    );
    let batch = load(&spec(&LABELS), &demo(), size(), 1).expect("load");
    let data: Vec<f32> = [0.1_f32, 0.5, 0.9]
        .iter()
        .flat_map(|value| std::iter::repeat_n(*value, 3 * 32 * 32))
        .collect();
    let input = TensorInput::new(&data, &[3, 3, 32, 32]);
    let (separate, together) = (
        one_by_one.infer(input).expect("one by one"),
        batch.infer(input).expect("batch"),
    );
    assert_eq!(separate.shape, [3, 5]);
    assert_eq!(separate.shape, together.shape);
    for (a, b) in separate.data.iter().zip(&together.data) {
        assert!((a - b).abs() < 1e-6, "{a} {b}");
    }
}

/// T-SES-4: clients that share two sessions get the bits one session gives.
#[test]
fn every_session_gives_the_same_answer() {
    let sessions = OnnxSessions { cpu: 2, coreml: 1 };
    let (loaded, events) = crate::runtime::test_support::capture(|| {
        load_on(&spec(&LABELS), &demo(), size(), (1, sessions), None)
    });
    let ready = events
        .iter()
        .find(|event| event["fields"]["event"] == "onnx_sessions_ready")
        .expect("ready event");
    assert_eq!(ready["fields"]["sessions"], 2);
    assert_eq!(ready["fields"]["backend"], "cpu");
    let two = loaded.expect("two sessions");
    let one = load(&spec(&LABELS), &demo(), size(), 1).expect("one session");
    let image = |seed: u8| vec![f32::from(seed) / 16.0; 3 * 32 * 32];
    std::thread::scope(|scope| {
        for client in 0..4_u8 {
            let (two, one) = (&two, &one);
            scope.spawn(move || {
                for step in 0..4 {
                    let data = image(client * 4 + step);
                    let input = TensorInput::new(&data, &[1, 3, 32, 32]);
                    let (a, b) = (
                        two.infer(input).expect("two"),
                        one.infer(input).expect("one"),
                    );
                    let bits =
                        |values: &[f32]| values.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
                    assert_eq!(bits(&a.data), bits(&b.data));
                }
            });
        }
    });
}

/// ONNX Runtime's message can hold a path, so only its code is kept.
#[test]
fn a_session_that_cannot_be_built_is_logged_with_the_runtimes_code() {
    let folder = crate::runtime::test_support::scratch("onnx-broken");
    let path = folder.join("broken.onnx");
    std::fs::write(&path, b"not a model").expect("file");
    let (loaded, events) =
        crate::runtime::test_support::capture(|| load(&spec(&LABELS), &path, 1 << 20, 0));
    assert!(matches!(
        loaded.map(|_| ()),
        Err(AppError::BackendUnavailable)
    ));
    let failed = events
        .iter()
        .find(|line| line["fields"]["event"] == "onnx_session_failed")
        .unwrap_or_else(|| panic!("{events:?}"));
    assert_eq!(failed["fields"]["stage"], "commit");
    assert_eq!(failed["fields"]["ort_code"], "InvalidProtobuf");
    assert!(!failed.to_string().contains("broken.onnx"), "{failed}");
    let _ = std::fs::remove_dir_all(folder);
}
