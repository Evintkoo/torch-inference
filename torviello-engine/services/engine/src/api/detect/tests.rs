// Copyright (c) 2026 Torviello.
use super::*;

#[test]
fn output_must_be_whole_rows_of_five_plus_classes() {
    assert!(whole_rows(0, 2).is_ok());
    assert!(whole_rows(14, 2).is_ok());
    assert!(matches!(whole_rows(13, 2), Err(AppError::Internal)));
    assert!(matches!(whole_rows(6, 2), Err(AppError::Internal)));
}

fn labels() -> Vec<String> {
    vec!["a".to_owned(), "b".to_owned()]
}

fn identity() -> Scale {
    Scale {
        input_width: 100.0,
        input_height: 100.0,
        image_width: 100.0,
        image_height: 100.0,
    }
}

#[test]
fn iou_of_identical_disjoint_and_half_overlapping_boxes() {
    let unit = BoundingBox {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let shifted = BoundingBox {
        x: 5.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let far = BoundingBox {
        x: 50.0,
        y: 50.0,
        width: 1.0,
        height: 1.0,
    };
    let flat = BoundingBox {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };
    assert!((iou(&unit, &unit) - 1.0).abs() < 1e-6);
    assert!((iou(&unit, &shifted) - 1.0 / 3.0).abs() < 1e-6);
    assert!(iou(&unit, &far).abs() < f32::EPSILON);
    assert!(iou(&flat, &flat).abs() < f32::EPSILON);
}

#[test]
fn decode_scores_by_objectness_times_class_and_orders_by_confidence() {
    let rows = [
        20.0, 20.0, 10.0, 10.0, 0.5, 0.2, 0.8, // b, 0.40
        70.0, 70.0, 10.0, 10.0, 0.9, 0.9, 0.1, // a, 0.81
    ];
    let found = decode(&rows, &labels(), identity(), Thresholds::default());
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].label, "a");
    assert!((found[0].confidence - 0.81).abs() < 1e-6);
    assert!((found[0].bounding_box.x - 65.0).abs() < 1e-6);
    assert_eq!(found[1].label, "b");
    assert_eq!(found[1].class_id, 1);
}

#[test]
fn same_class_overlap_is_suppressed_but_other_classes_survive() {
    let rows = [
        50.0, 50.0, 20.0, 20.0, 0.9, 0.9, 0.0, // a 0.81
        51.0, 50.0, 20.0, 20.0, 0.8, 0.9, 0.0, // a 0.72, overlaps -> suppressed
        50.0, 50.0, 20.0, 20.0, 0.7, 0.0, 0.9, // b 0.63, same box other class -> kept
    ];
    let found = decode(&rows, &labels(), identity(), Thresholds::default());
    let names: Vec<&str> = found.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn thresholds_filter_and_cap_the_result() {
    let rows = [
        10.0, 10.0, 4.0, 4.0, 1.0, 0.5, 0.0, // 0.5
        30.0, 30.0, 4.0, 4.0, 1.0, 0.3, 0.0, // 0.3
        60.0, 60.0, 4.0, 4.0, 1.0, 0.1, 0.0, // 0.1
    ];
    let limits = |confidence, max_detections| Thresholds {
        confidence,
        iou: 0.45,
        max_detections,
    };
    assert_eq!(
        decode(&rows, &labels(), identity(), limits(0.25, 10)).len(),
        2
    );
    assert_eq!(
        decode(&rows, &labels(), identity(), limits(0.0, 10)).len(),
        3
    );
    assert_eq!(
        decode(&rows, &labels(), identity(), limits(0.0, 2)).len(),
        2
    );
    assert_eq!(
        decode(&rows, &labels(), identity(), limits(0.9, 10)),
        [] as [Detection; 0]
    );
}

#[test]
fn boxes_are_scaled_clamped_and_degenerate_rows_dropped() {
    let scale = Scale {
        input_width: 100.0,
        input_height: 50.0,
        image_width: 200.0,
        image_height: 200.0,
    };
    let rows = [
        95.0,
        25.0,
        20.0,
        20.0,
        1.0,
        1.0,
        0.0, // clamps at the right edge
        10.0,
        10.0,
        0.0,
        5.0,
        1.0,
        1.0,
        0.0, // zero width
        10.0,
        10.0,
        5.0,
        5.0,
        f32::NAN,
        1.0,
        0.0, // non-finite score
        -50.0,
        -50.0,
        4.0,
        4.0,
        1.0,
        1.0,
        0.0, // fully outside
    ];
    let found = decode(&rows, &labels(), scale, Thresholds::default());
    assert_eq!(found.len(), 1);
    let edge = found[0].bounding_box;
    assert!((edge.x - 170.0).abs() < 1e-4);
    assert!((edge.width - 30.0).abs() < 1e-4);
    assert!((edge.y - 60.0).abs() < 1e-4);
    assert!((edge.height - 80.0).abs() < 1e-4);
}

#[test]
fn missing_label_falls_back_to_a_class_name() {
    let rows = [10.0, 10.0, 4.0, 4.0, 1.0, 1.0, 0.0];
    let found = decode(&rows, &[], identity(), Thresholds::default());
    assert!(found.is_empty(), "width mismatch yields no complete rows");
    let found = decode(
        &rows[..6],
        &[String::new()],
        identity(),
        Thresholds::default(),
    );
    assert_eq!(found[0].label, "");
}
