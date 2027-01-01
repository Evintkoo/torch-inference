// Copyright (c) 2026 Torviello.
//! Object detection over the `Runtime` port for ENG-008.
//!
//! The adapter contract: the traced module takes `[1, C, H, W]` floats in
//! `[0, 1]` and returns `[1, N, 5 + K]` rows of `cx, cy, w, h, objectness,
//! class scores` with box values in input-tensor pixels and scores already
//! probabilities. Decoding, thresholds, and non-maximum suppression are pure
//! functions here so they are testable without a model. A `detr` model's boxes
//! are not filtered for overlap; its adapter already answers in the rows above.
use std::time::Instant;

use axum::Json;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Extension, FromRequest, Multipart, Request, State};
use axum::response::{IntoResponse, Response};
use image::GenericImageView;
use serde::Serialize;

use crate::api::classify::{decode_for, normalize_as};
use crate::api::wire::{self, Wire, pb};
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

/// The output must be whole `5 + classes` rows. Today's `TorchScript` runtime
/// already refuses any other shape; this keeps the route safe for every
/// backend behind the `Runtime` port, since `decode` would otherwise drop a
/// trailing partial row without a word.
fn whole_rows(values: usize, classes: usize) -> AppResult<()> {
    if values.is_multiple_of(5 + classes) {
        Ok(())
    } else {
        Err(AppError::Internal)
    }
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
                form.max_detections = Some(detection_cap(value)?);
            }
            _ => {}
        }
    }
    Ok(form)
}

fn read_protobuf(body: axum::body::Bytes) -> AppResult<DetectForm> {
    let request: pb::DetectRequest = wire::decode("detect", body)?;
    Ok(DetectForm {
        image: (!request.image.is_empty()).then_some(request.image),
        model_id: wire::present(&request.model_id),
        confidence: request.confidence_threshold.map(in_unit).transpose()?,
        iou: request.iou_threshold.map(in_unit).transpose()?,
        max_detections: request.max_detections.map(detection_cap).transpose()?,
    })
}

async fn read_input(request: Request) -> (Wire, AppResult<DetectForm>) {
    if wire::is_protobuf(request.headers()) {
        let form = match wire::body(request).await {
            Ok(body) => read_protobuf(body),
            Err(error) => Err(error),
        };
        return (Wire::Protobuf, form);
    }
    let multipart = Multipart::from_request(request, &()).await;
    (Wire::Multipart, read_form(multipart).await)
}

fn detection_cap(value: u32) -> AppResult<u32> {
    if (1..=MAX_DETECTIONS).contains(&value) {
        Ok(value)
    } else {
        Err(AppError::InvalidInput)
    }
}

fn in_unit(value: f32) -> AppResult<f32> {
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(AppError::InvalidInput)
    }
}

fn unit_interval(text: Result<String, axum::extract::multipart::MultipartError>) -> AppResult<f32> {
    in_unit(
        text.map_err(|_| AppError::InvalidInput)?
            .trim()
            .parse()
            .map_err(|_| AppError::InvalidInput)?,
    )
}

/// What to tell a client that named an overlap threshold the model has no use for.
pub(crate) fn overlap_warnings(
    guard: &crate::runtime::ModelGuard,
    named: Option<f32>,
) -> Vec<String> {
    let ignored = "iou_threshold is ignored: this model's boxes are not filtered for overlap";
    named
        .filter(|_| !guard.suppresses_overlaps())
        .map(|_| ignored.to_owned())
        .into_iter()
        .collect()
}

/// The one validation both wires share; `None` fields take their defaults.
fn validate_form(
    form: DetectForm,
) -> AppResult<(String, axum::body::Bytes, Thresholds, Option<f32>)> {
    let model_id = form.model_id.ok_or(AppError::InvalidInput)?;
    crate::model::validate_model_id(&model_id)?;
    let bytes = form.image.ok_or(AppError::InvalidInput)?;
    let limits = Thresholds {
        confidence: form.confidence.unwrap_or(DEFAULT_CONFIDENCE),
        iou: form.iou.unwrap_or(DEFAULT_IOU),
        max_detections: form.max_detections.unwrap_or(DEFAULT_MAX_DETECTIONS) as usize,
    };
    Ok((model_id, bytes, limits, form.iou))
}

pub async fn detect(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    request: Request,
) -> AppResult<Response> {
    let started = Instant::now();
    let protobuf = wire::respond_protobuf(request.headers(), wire::is_protobuf(request.headers()));
    let (encoding, form) = read_input(request).await;
    let input = form.and_then(validate_form);
    wire::record("detect", encoding, &input);
    let (model_id, bytes, limits, named_iou) = input?;

    let guard = state.models.acquire(&model_id)?;
    context.model.set(&model_id);
    guard.require_task(TASK_DETECTION)?;
    let spec = guard.image_spec().ok_or(AppError::BackendUnavailable)?;
    let backend = crate::api::backend_of(&guard);
    let warnings = overlap_warnings(&guard, named_iou);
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
        warnings,
    );
    response.meta.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    response.meta.request_id.clone_from(&context.request_id);
    if !protobuf {
        return Ok(Json(response).into_response());
    }
    let result = response.data;
    Ok(wire::protobuf(&pb::DetectResponse {
        data: Some(pb::DetectionResult {
            detection_count: wire::count(result.detection_count),
            detections: result
                .detections
                .into_iter()
                .map(|detection| pb::Detection {
                    class_id: wire::count(detection.class_id),
                    label: detection.label,
                    confidence: detection.confidence,
                    r#box: Some(pb::BoundingBox {
                        x: detection.bounding_box.x,
                        y: detection.bounding_box.y,
                        width: detection.bounding_box.width,
                        height: detection.bounding_box.height,
                    }),
                })
                .collect(),
        }),
        meta: Some(wire::meta(response.meta)),
    }))
}

#[allow(clippy::cast_precision_loss)]
pub(crate) fn run(
    guard: &crate::runtime::ModelGuard,
    bytes: &[u8],
    spec: crate::runtime::ImageSpec,
    limits: Thresholds,
) -> AppResult<Vec<Detection>> {
    let image = decode_for(guard.image_prep(), bytes)?;
    let (image_width, image_height) = image.dimensions();
    let input = normalize_as(&image, spec, guard.image_prep())?;
    let shape = [
        1,
        i64::from(spec.channels),
        i64::from(spec.height),
        i64::from(spec.width),
    ];
    let output = guard.infer(TensorInput::new(&input, &shape))?;
    let labels = guard.labels();
    whole_rows(output.data.len(), labels.len())?;
    let scale = Scale {
        input_width: spec.width as f32,
        input_height: spec.height as f32,
        image_width: image_width as f32,
        image_height: image_height as f32,
    };
    let mut limits = limits;
    if !guard.suppresses_overlaps() {
        // No two boxes overlap by more than this.
        limits.iou = f32::INFINITY;
    }
    Ok(decode(&output.data, labels, scale, limits))
}

#[cfg(all(test, feature = "onnx"))]
mod detr_tests;
#[cfg(test)]
mod tests;
