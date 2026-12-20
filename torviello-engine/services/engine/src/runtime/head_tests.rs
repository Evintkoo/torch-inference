// Copyright (c) 2026 Torviello.
use super::Head;
use crate::error::AppError;
use crate::runtime::ImageSpec;

const SPEC: ImageSpec = ImageSpec {
    channels: 3,
    height: 4,
    width: 4,
};

fn speech() -> Head {
    Head::for_task("stt", 16_000, Some("en".to_owned())).expect("stt")
}

fn synthesis() -> Head {
    Head::for_task("tts", 24_000, None).expect("tts")
}

#[test]
fn every_task_has_a_head_and_an_unknown_one_has_none() {
    for task in ["classification", "detection", "tensor", "stt", "tts"] {
        assert_eq!(Head::for_task(task, 16_000, None).expect(task).task(), task);
    }
    assert!(Head::for_task("translation", 16_000, None).is_none());
}

#[test]
fn only_a_tensor_model_goes_without_labels_and_only_image_heads_read_an_image() {
    assert!(!Head::Tensor.needs_labels());
    assert!(Head::Classifier.needs_labels() && speech().needs_labels());
    assert!(Head::Classifier.reads_image() && Head::Detector.reads_image());
    assert!(!Head::Tensor.reads_image() && !speech().reads_image() && !synthesis().reads_image());
}

#[test]
fn an_image_head_takes_a_batch_of_the_declared_image_and_nothing_else() {
    assert!(Head::Classifier.accepts(SPEC, &[1, 3, 4, 4]));
    assert!(Head::Detector.accepts(SPEC, &[5, 3, 4, 4]));
    for bad in [
        &[1, 3, 4][..],
        &[0, 3, 4, 4],
        &[1, 1, 4, 4],
        &[1, 3, 5, 4],
        &[1, 3, 4, 5],
    ] {
        assert!(!Head::Classifier.accepts(SPEC, bad), "{bad:?}");
    }
}

#[test]
fn the_other_heads_take_their_own_shapes() {
    assert!(synthesis().accepts(SPEC, &[1, 1]) && synthesis().accepts(SPEC, &[1, 1_000]));
    assert!(!synthesis().accepts(SPEC, &[1, 1_001]) && !synthesis().accepts(SPEC, &[2, 5]));
    assert!(speech().accepts(SPEC, &[1, 16_000]) && !speech().accepts(SPEC, &[1, 0]));
    assert!(!speech().accepts(SPEC, &[2, 16_000]) && !speech().accepts(SPEC, &[16_000]));
    assert!(Head::Tensor.accepts(SPEC, &[2, 3]) && Head::Tensor.accepts(SPEC, &[1; 8]));
    assert!(!Head::Tensor.accepts(SPEC, &[]) && !Head::Tensor.accepts(SPEC, &[1; 9]));
    assert!(!Head::Tensor.accepts(SPEC, &[2, 0]));
}

#[test]
fn an_output_must_match_the_head_and_the_label_count() {
    assert_eq!(Head::Classifier.output_dims(5, &[2, 5]).unwrap(), (2, 5));
    assert_eq!(Head::Detector.output_dims(2, &[1, 4, 7]).unwrap(), (4, 7));
    assert_eq!(synthesis().output_dims(0, &[1, 400]).unwrap(), (1, 400));
    assert_eq!(speech().output_dims(9, &[1, 8, 9]).unwrap(), (8, 9));
    assert_eq!(Head::Tensor.output_dims(0, &[2, 3, 4]).unwrap(), (24, 1));
    for (head, labels, shape) in [
        (Head::Classifier, 5, vec![2, 4]),
        (Head::Classifier, 5, vec![5]),
        (Head::Detector, 2, vec![1, 4, 6]),
        (Head::Detector, 2, vec![1, 4]),
        (synthesis(), 0, vec![2, 400]),
        (speech(), 9, vec![1, 8, 8]),
        (Head::Tensor, 0, vec![]),
        (Head::Classifier, 5, vec![2, -5]),
    ] {
        assert!(
            matches!(head.output_dims(labels, &shape), Err(AppError::Internal)),
            "{head:?} {shape:?}"
        );
    }
}

#[test]
fn a_detector_output_too_large_to_count_is_refused() {
    let huge = i64::MAX;
    assert!(matches!(
        Head::Detector.output_dims(2, &[huge, huge, 7]),
        Err(AppError::Internal)
    ));
}
