// Copyright (c) 2026 Torviello.
//! A named overlap threshold for a `detr` model, on the WebSocket compute path.
use std::io::Cursor;

use super::{Kind, Options, compute};
use crate::runtime::test_support::{manager, record};
use crate::runtime::{DetectorOutput, ONNX_FORMAT};

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_that_names_an_overlap_threshold_gets_a_warning() {
    let mut model = record("tiny-detr", ONNX_FORMAT, "detection", &["cat", "dog"]);
    (model.input_height, model.input_width) = (32, 32);
    model.detector_output = Some(DetectorOutput::Detr);
    let bytes = include_bytes!("../../../tests/fixtures/tiny-detr.onnx").to_vec();
    let (models, _store) = manager(vec![(model, bytes)], |_| {});
    models.load("tiny-detr").await.expect("load");
    let guard = models.acquire("tiny-detr").expect("guard");
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::new(32, 32))
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("png");
    let answer = |iou| {
        let options = Options {
            iou,
            ..Options::default()
        };
        compute(Kind::Detect, &guard, png.get_ref().clone(), &options).expect("answer")
    };
    let (kind, plain) = answer(None);
    assert_eq!((kind, &plain["detection_count"]), ("detections", &2.into()));
    assert!(plain.get("warnings").is_none());
    let (_, named) = answer(Some(0.1));
    assert_eq!(named["detection_count"], 2);
    assert_eq!(
        named["warnings"],
        serde_json::json!([
            "iou_threshold is ignored: this model's boxes are not filtered for overlap"
        ])
    );
}
