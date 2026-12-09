// Copyright (c) 2026 Torviello.
//! Object detection over the `Runtime` port for ENG-008.
//!
//! The adapter contract: the traced module takes `[1, C, H, W]` floats in
//! `[0, 1]` and returns `[1, N, 5 + K]` rows of `cx, cy, w, h, objectness,
//! class scores` with box values in input-tensor pixels and scores already
//! probabilities. Decoding, thresholds, and non-maximum suppression are pure
//! functions here so they are testable without a model.
use std::time::Instant;

use axum::Json;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Extension, Multipart, State};
use image::GenericImageView;
use serde::Serialize;

use crate::api::classify::{decode_image, normalize};
use crate::api::schemas::Envelope;
use crate::api::{AppState, RequestContext};
use crate::error::{AppError, AppResult};
use crate::runtime::{TASK_DETECTION, TensorInput};

const DEFAULT_CONFIDENCE: f32 = 0.25;
const DEFAULT_IOU: f32 = 0.45;
const DEFAULT_MAX_DETECTIONS: u32 = 300;
const MAX_DETECTIONS: u32 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub confidence: f32,
    pub iou: f32,
    pub max_detections: usize,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            confidence: DEFAULT_CONFIDENCE,
            iou: DEFAULT_IOU,
            max_detections: DEFAULT_MAX_DETECTIONS as usize,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BoundingBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Detection {
    pub class_id: usize,
    pub label: String,
    pub confidence: f32,
    #[serde(rename = "box")]
    pub bounding_box: BoundingBox,
}

#[derive(Debug, Serialize)]
pub struct DetectionResult {
    pub detection_count: usize,
    pub detections: Vec<Detection>,
}

/// Pixel sizes used to map model-input coordinates back onto the source image.
#[derive(Debug, Clone, Copy)]
pub struct Scale {
    pub input_width: f32,
    pub input_height: f32,
    pub image_width: f32,
    pub image_height: f32,
}

/// Decode raw rows into detections: score, threshold, rescale, suppress, cap.
///
/// `rows` is the flattened `[N, 5 + labels.len()]` model output. Detections are
/// ordered by confidence (ties by row index) and boxes are clamped to the image.
///
/// Candidates stay plain `Copy` values through the sort and suppression; a
/// label `String` is built only for the detections that are kept.
#[must_use]
pub fn decode(rows: &[f32], labels: &[String], scale: Scale, limits: Thresholds) -> Vec<Detection> {
    let width = 5 + labels.len();
    let mut candidates: Vec<Candidate> = rows
        .chunks_exact(width)
        .enumerate()
        .filter_map(|(index, row)| candidate(index, row, scale, limits.confidence))
        .collect();
    // The index is unique, so this order is total and an unstable sort gives
    // the same result as a stable one.
    candidates.sort_unstable_by(|left, right| {
        right
            .confidence
            .total_cmp(&left.confidence)
            .then_with(|| left.index.cmp(&right.index))
    });
    let mut kept: Vec<Candidate> = Vec::with_capacity(limits.max_detections.min(candidates.len()));
    for detection in candidates {
        if kept.len() >= limits.max_detections {
            break;
        }
        let suppressed = kept.iter().any(|other| {
            other.class_id == detection.class_id
                && iou(&other.bounding_box, &detection.bounding_box) > limits.iou
        });
        if !suppressed {
            kept.push(detection);
        }
    }
    kept.into_iter()
        .map(|kept| Detection {
            class_id: kept.class_id,
            label: labels
                .get(kept.class_id)
                .cloned()
                .unwrap_or_else(|| format!("class_{}", kept.class_id)),
            confidence: kept.confidence,
            bounding_box: kept.bounding_box,
        })
        .collect()
}

/// A row that passed the thresholds, before suppression.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    index: usize,
    class_id: usize,
    confidence: f32,
    bounding_box: BoundingBox,
}

fn candidate(index: usize, row: &[f32], scale: Scale, threshold: f32) -> Option<Candidate> {
    let (class_id, class_score) = row[5..].iter().copied().enumerate().fold(
        (0, f32::NEG_INFINITY),
        |best, (index, score)| {
            if score > best.1 { (index, score) } else { best }
        },
    );
    let confidence = (row[4] * class_score).clamp(0.0, 1.0);
    if !confidence.is_finite() || confidence < threshold {
        return None;
    }
    let (cx, cy, w, h) = (row[0], row[1], row[2], row[3]);
    if ![cx, cy, w, h].iter().all(|value| value.is_finite()) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let sx = scale.image_width / scale.input_width;
    let sy = scale.image_height / scale.input_height;
    let x1 = ((cx - w / 2.0) * sx).clamp(0.0, scale.image_width);
    let y1 = ((cy - h / 2.0) * sy).clamp(0.0, scale.image_height);
    let x2 = ((cx + w / 2.0) * sx).clamp(0.0, scale.image_width);
    let y2 = ((cy + h / 2.0) * sy).clamp(0.0, scale.image_height);
    if x2 <= x1 || y2 <= y1 {
        return None;
    }
    Some(Candidate {
        index,
        class_id,
        confidence,
        bounding_box: BoundingBox {
            x: x1,
            y: y1,
            width: x2 - x1,
            height: y2 - y1,
        },
    })
}

/// Intersection over union of two boxes; zero for disjoint or degenerate boxes.
#[must_use]
pub fn iou(a: &BoundingBox, b: &BoundingBox) -> f32 {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    let intersection = (right - left).max(0.0) * (bottom - top).max(0.0);
    let union = a.width * a.height + b.width * b.height - intersection;
    if union <= 0.0 {
        0.0
    } else {
        intersection / union
    }
}

#[derive(Default)]
struct DetectForm {
    image: Option<axum::body::Bytes>,
    model_id: Option<String>,
    confidence: Option<f32>,
    iou: Option<f32>,
    max_detections: Option<u32>,
}

async fn read_form(multipart: Result<Multipart, MultipartRejection>) -> AppResult<DetectForm> {
    let mut multipart = multipart.map_err(|_| AppError::UnsupportedMediaType)?;
    let mut form = DetectForm::default();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::InvalidInput)?
    {
        match field.name().unwrap_or_default() {
            "image" => {
                if form.image.is_some() {
                    return Err(AppError::InvalidInput);
                }
                if let Some(content_type) = field.content_type()
                    && !content_type.starts_with("image/")
                {
                    return Err(AppError::UnsupportedMediaType);
                }
                let bytes = crate::api::upload::read_part(field).await?;
                if bytes.is_empty() {
                    return Err(AppError::InvalidInput);
                }
                form.image = Some(bytes);
            }
            "model_id" => {
                let text = field.text().await.map_err(|_| AppError::InvalidInput)?;
                form.model_id = Some(text.trim().to_owned());
            }
            "confidence_threshold" => form.confidence = Some(unit_interval(field.text().await)?),
            "iou_threshold" => form.iou = Some(unit_interval(field.text().await)?),
            "max_detections" => {
                let text = field.text().await.map_err(|_| AppError::InvalidInput)?;
                let value: u32 = text.trim().parse().map_err(|_| AppError::InvalidInput)?;
                if !(1..=MAX_DETECTIONS).contains(&value) {
                    return Err(AppError::InvalidInput);
                }
                form.max_detections = Some(value);
            }
            _ => {}
        }
    }
    Ok(form)
}

fn unit_interval(text: Result<String, axum::extract::multipart::MultipartError>) -> AppResult<f32> {
    let value: f32 = text
        .map_err(|_| AppError::InvalidInput)?
        .trim()
        .parse()
        .map_err(|_| AppError::InvalidInput)?;
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(AppError::InvalidInput)
    }
}

pub async fn detect(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    multipart: Result<Multipart, MultipartRejection>,
) -> AppResult<Json<Envelope<DetectionResult>>> {
    let started = Instant::now();
    let form = read_form(multipart).await?;
    let model_id = form.model_id.ok_or(AppError::InvalidInput)?;
    crate::model::validate_model_id(&model_id)?;
    let bytes = form.image.ok_or(AppError::InvalidInput)?;
    let limits = Thresholds {
        confidence: form.confidence.unwrap_or(DEFAULT_CONFIDENCE),
        iou: form.iou.unwrap_or(DEFAULT_IOU),
        max_detections: form.max_detections.unwrap_or(DEFAULT_MAX_DETECTIONS) as usize,
    };

    let guard = state.models.acquire(&model_id)?;
    guard.require_task(TASK_DETECTION)?;
    let spec = guard.image_spec().ok_or(AppError::BackendUnavailable)?;
    let backend = crate::api::backend_of(&guard);
    let admission = state.pool.admit_wait("detect").await?;
    let audit_id = crate::api::begin_audit(&state, &context, "inference", &model_id).await?;
    let result = admission
        .run(move || run(&guard, &bytes, spec, limits))
        .await;
    crate::api::finish_audit(&state, audit_id, result.as_ref().err()).await;
    let detections = result?;

    let mut response = crate::api::schemas::envelope(
        DetectionResult {
            detection_count: detections.len(),
            detections,
        },
        &model_id,
        &backend,
        Vec::new(),
    );
    response.meta.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    response.meta.request_id.clone_from(&context.request_id);
    Ok(Json(response))
}

#[allow(clippy::cast_precision_loss)]
pub(crate) fn run(
    guard: &crate::runtime::ModelGuard,
    bytes: &[u8],
    spec: crate::runtime::ImageSpec,
    limits: Thresholds,
) -> AppResult<Vec<Detection>> {
    let image = decode_image(bytes)?;
    let (image_width, image_height) = image.dimensions();
    let input = normalize(&image, spec)?;
    let shape = [
        1,
        i64::from(spec.channels),
        i64::from(spec.height),
        i64::from(spec.width),
    ];
    let output = guard.infer(TensorInput {
        data: &input,
        shape: &shape,
    })?;
    let labels = guard.labels();
    if output.data.len() % (5 + labels.len()) != 0 {
        return Err(AppError::Internal);
    }
    let scale = Scale {
        input_width: spec.width as f32,
        input_height: spec.height as f32,
        image_width: image_width as f32,
        image_height: image_height as f32,
    };
    Ok(decode(&output.data, labels, scale, limits))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(decode(&rows, &labels(), identity(), limits(0.9, 10)).is_empty());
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
}
