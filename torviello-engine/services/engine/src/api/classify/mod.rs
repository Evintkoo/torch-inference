// Copyright (c) 2026 Torviello.
//! Image classification over the `Runtime` port for ENG-007 and ENG-010.
use std::io::Cursor;
use std::time::Instant;

#[cfg(all(test, feature = "turbojpeg"))]
mod full_jpeg_tests;
mod pillow;
pub mod prep;
pub mod prepared;
pub mod preprocess;
#[cfg(feature = "turbojpeg")]
mod scaled_jpeg;

use prepared::run_inference;
pub use prepared::{Prepared, infer_prepared, prepare_images, rank_rows};
pub use preprocess::{normalize, normalize_as};

use axum::Json;
use axum::body::Bytes;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Extension, FromRequest, Multipart, Request, State};
use axum::response::{IntoResponse, Response};
use image::{ImageDecoder, ImageReader, Limits};
use serde::Serialize;

use crate::api::wire::{self, Wire, pb};
use crate::api::{AppState, RequestContext};
use crate::error::{AppError, AppResult};

const MAX_CLASSIFY_IMAGES: usize = 128;
const MAX_TOP_K: u32 = 1_000;
const MAX_DECODE_DIMENSION: u32 = 8_192;
const MAX_DECODE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Classification {
    pub index: usize,
    pub predictions: Vec<Prediction>,
}

#[derive(Debug, Serialize)]
pub struct Prediction {
    pub label: String,
    pub score: f32,
}

/// The request as either wire delivers it, before validation.
#[derive(Default)]
struct ClassifyForm {
    images: Vec<Bytes>,
    model_id: Option<String>,
    top_k: Option<u32>,
}

/// A validated request: a well-formed model ID, 1..=`limit` non-empty
/// images, and `top_k` in 1..=`MAX_TOP_K`.
struct ClassifyInput {
    model_id: String,
    images: Vec<Bytes>,
    top_k: u32,
}

async fn read_multipart(
    multipart: Result<Multipart, MultipartRejection>,
    limit: usize,
) -> AppResult<ClassifyForm> {
    let mut multipart = multipart.map_err(|_| AppError::UnsupportedMediaType)?;
    let mut form = ClassifyForm::default();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::InvalidInput)?
    {
        match field.name().unwrap_or_default() {
            "images" => {
                if form.images.len() >= limit {
                    return Err(AppError::PayloadTooLarge);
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
                form.images.push(bytes);
            }
            "model_id" => {
                let value = field.text().await.map_err(|_| AppError::InvalidInput)?;
                form.model_id = Some(value.trim().to_owned());
            }
            "top_k" => {
                let value = field.text().await.map_err(|_| AppError::InvalidInput)?;
                form.top_k = Some(value.trim().parse().map_err(|_| AppError::InvalidInput)?);
            }
            _ => {}
        }
    }
    Ok(form)
}

fn read_protobuf(body: Bytes, limit: usize) -> AppResult<ClassifyForm> {
    let request: pb::ClassifyRequest = wire::decode("classify", body)?;
    if request.images.len() > limit {
        return Err(AppError::PayloadTooLarge);
    }
    Ok(ClassifyForm {
        images: request.images,
        model_id: wire::present(&request.model_id),
        top_k: request.top_k,
    })
}

/// The one validation both wires share.
fn validate_form(form: ClassifyForm) -> AppResult<ClassifyInput> {
    let model_id = form.model_id.ok_or(AppError::InvalidInput)?;
    crate::model::validate_model_id(&model_id)?;
    if form.images.is_empty() || form.images.iter().any(Bytes::is_empty) {
        return Err(AppError::InvalidInput);
    }
    let top_k = form.top_k.unwrap_or(5);
    if !(1..=MAX_TOP_K).contains(&top_k) {
        return Err(AppError::InvalidInput);
    }
    Ok(ClassifyInput {
        model_id,
        images: form.images,
        top_k,
    })
}

async fn read_input(request: Request, limit: usize) -> (Wire, AppResult<ClassifyInput>) {
    if wire::is_protobuf(request.headers()) {
        let form = match wire::body(request).await {
            Ok(body) => read_protobuf(body, limit),
            Err(error) => Err(error),
        };
        return (Wire::Protobuf, form.and_then(validate_form));
    }
    let multipart = Multipart::from_request(request, &()).await;
    let form = read_multipart(multipart, limit).await;
    (Wire::Multipart, form.and_then(validate_form))
}

pub async fn classify(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    request: Request,
) -> AppResult<Response> {
    let started = Instant::now();
    let limit = state.config.max_batch_size.clamp(1, MAX_CLASSIFY_IMAGES);
    let protobuf = wire::respond_protobuf(request.headers(), wire::is_protobuf(request.headers()));
    let (encoding, input) = read_input(request, limit).await;
    wire::record("classify", encoding, &input);
    let ClassifyInput {
        model_id,
        images,
        top_k,
    } = input?;

    let guard = state.models.acquire(&model_id)?;
    context.model.set(&model_id);
    guard.require_task(crate::runtime::TASK_CLASSIFICATION)?;
    let backend = crate::api::backend_of(&guard);
    let (audit_id, result) =
        run_inference(&state, &context, &model_id, guard, images, top_k).await?;
    crate::api::finish_audit(&state, audit_id, result.as_ref().err()).await;
    let classifications = result?;

    let mut response =
        crate::api::schemas::envelope(classifications, &model_id, &backend, Vec::new());
    response.meta.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    response.meta.request_id.clone_from(&context.request_id);
    if !protobuf {
        return Ok(Json(response).into_response());
    }
    Ok(wire::protobuf(&pb::ClassifyResponse {
        data: response
            .data
            .into_iter()
            .map(|classification| pb::Classification {
                index: wire::count(classification.index),
                predictions: classification
                    .predictions
                    .into_iter()
                    .map(|prediction| pb::Prediction {
                        label: prediction.label,
                        score: prediction.score,
                    })
                    .collect(),
            })
            .collect(),
        meta: Some(wire::meta(response.meta)),
    }))
}

/// Decode, run, and rank a batch of images; shared by HTTP and WebSocket.
pub(crate) fn classify_images(
    guard: &crate::runtime::ModelGuard,
    images: &[Bytes],
    top_k: u32,
) -> AppResult<Vec<Classification>> {
    infer_prepared(guard, &prepare_images(guard, images)?, top_k)
}

/// Rank every `columns`-wide row of `data`: the `top_k` scores, highest first,
/// ties by class index. One scratch buffer serves every row, and only the top
/// `top_k` entries are sorted. The order is total (scores by `total_cmp`, then
/// a unique index), so the result is identical to a full sort and truncate.
#[must_use]
pub fn rank(data: &[f32], columns: usize, labels: &[String], top_k: usize) -> Vec<Classification> {
    if columns == 0 {
        return Vec::new();
    }
    let mut scored: Vec<(usize, f32)> = Vec::with_capacity(columns);
    data.chunks(columns)
        .enumerate()
        .map(|(index, row)| Classification {
            index,
            predictions: top_predictions(row, labels, top_k, &mut scored),
        })
        .collect()
}

fn by_score_then_index(left: &(usize, f32), right: &(usize, f32)) -> std::cmp::Ordering {
    right
        .1
        .total_cmp(&left.1)
        .then_with(|| left.0.cmp(&right.0))
}

fn top_predictions(
    row: &[f32],
    labels: &[String],
    top_k: usize,
    scored: &mut Vec<(usize, f32)>,
) -> Vec<Prediction> {
    scored.clear();
    scored.extend(row.iter().copied().enumerate());
    let keep = top_k.min(scored.len());
    if keep == 0 {
        return Vec::new();
    }
    if keep < scored.len() {
        scored.select_nth_unstable_by(keep - 1, by_score_then_index);
        scored.truncate(keep);
    }
    scored.sort_unstable_by(by_score_then_index);
    scored
        .iter()
        .map(|&(index, score)| Prediction {
            label: labels
                .get(index)
                .cloned()
                .unwrap_or_else(|| format!("class_{index}")),
            score,
        })
        .collect()
}

/// The pixels of `bytes` as `prep` asks: with `resample = "pillow"` a JPEG is read
/// by libjpeg-turbo at full size, everything else by [`decode_image`].
pub(crate) fn decode_for(prep: &prep::ImagePrep, bytes: &[u8]) -> AppResult<image::DynamicImage> {
    match prep.resample {
        Some(prep::Resample::Pillow) => decode_as_pillow(bytes),
        None => decode_image(bytes),
    }
}

#[cfg(feature = "turbojpeg")]
fn decode_as_pillow(bytes: &[u8]) -> AppResult<image::DynamicImage> {
    scaled_jpeg::decode_full(bytes).unwrap_or_else(|| decode_image(bytes))
}

/// Such a model does not load in this build, so this is never reached by a request.
#[cfg(not(feature = "turbojpeg"))]
fn decode_as_pillow(_bytes: &[u8]) -> AppResult<image::DynamicImage> {
    Err(AppError::BackendUnavailable)
}

fn past_the_side_limit() -> AppError {
    AppError::Refused(format!(
        "the picture is larger than {MAX_DECODE_DIMENSION} pixels on one side"
    ))
}

fn decode_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    limits
}

/// The one decoder of a picture: its size is judged and its pixels are read
/// through it. What its header may inflate (a colour profile) is under the same
/// limit as the pixels. No side limit here, so that a picture past it can be told.
fn opened(bytes: &[u8]) -> AppResult<impl ImageDecoder + '_> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| AppError::InvalidInput)?;
    reader.limits(decode_limits());
    reader.into_decoder().map_err(|_| AppError::InvalidInput)
}

/// Decode an image under the shared dimension and allocation limits.
pub fn decode_image(bytes: &[u8]) -> AppResult<image::DynamicImage> {
    let mut decoder = opened(bytes)?;
    let (width, height) = decoder.dimensions();
    if width.max(height) > MAX_DECODE_DIMENSION {
        return Err(past_the_side_limit());
    }
    let mut limits = decode_limits();
    limits
        .reserve(decoder.total_bytes())
        .and_then(|()| decoder.set_limits(limits))
        .and_then(|()| image::DynamicImage::from_decoder(decoder))
        .map_err(|_| AppError::InvalidInput)
}

#[cfg(test)]
mod limits_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::ImageSpec;

    fn decode_and_normalize(bytes: &[u8], spec: ImageSpec) -> AppResult<Vec<f32>> {
        normalize(&decode_image(bytes)?, spec)
    }

    fn png(pixel: [u8; 3]) -> Vec<u8> {
        use image::{ImageFormat, RgbImage};
        let image = RgbImage::from_pixel(2, 2, image::Rgb(pixel));
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut bytes, ImageFormat::Png)
            .expect("png");
        bytes.into_inner()
    }

    /// The one who sent the picture can act on the limit, not on "invalid".
    #[test]
    fn a_picture_past_the_side_limit_is_refused_with_the_limit() {
        use image::{ImageFormat, RgbImage};
        let wide = image::DynamicImage::ImageRgb8(RgbImage::new(MAX_DECODE_DIMENSION + 1, 1));
        for format in [ImageFormat::Png, ImageFormat::Jpeg] {
            let mut bytes = Cursor::new(Vec::new());
            wide.write_to(&mut bytes, format).expect("picture");
            let mut ways = vec![decode_image(bytes.get_ref())];
            if cfg!(feature = "turbojpeg") {
                let prep = prep::ImagePrep {
                    resample: Some(prep::Resample::Pillow),
                    ..prep::ImagePrep::default()
                };
                ways.push(decode_for(&prep, bytes.get_ref()));
            }
            for answer in ways {
                let Err(AppError::Refused(why)) = answer else {
                    panic!("{format:?}: {:?}", answer.map(|_| ()));
                };
                assert_eq!(why, "the picture is larger than 8192 pixels on one side");
            }
        }
    }

    #[test]
    fn decodes_one_three_and_four_channel_specs() {
        let bytes = png([10, 20, 30]);
        for channels in [1, 3, 4] {
            let output = decode_and_normalize(
                &bytes,
                ImageSpec {
                    channels,
                    height: 2,
                    width: 2,
                },
            )
            .expect("decode");
            assert_eq!(output.len(), channels as usize * 4);
            assert!(output.iter().all(|value| (0.0..=1.0).contains(value)));
        }
    }

    #[test]
    fn rejects_corrupt_images_and_unsupported_channel_counts() {
        assert!(matches!(
            decode_and_normalize(
                b"not an image",
                ImageSpec {
                    channels: 3,
                    height: 1,
                    width: 1,
                },
            ),
            Err(AppError::InvalidInput)
        ));
        assert!(matches!(
            decode_and_normalize(
                &png([0, 0, 0]),
                ImageSpec {
                    channels: 2,
                    height: 1,
                    width: 1,
                },
            ),
            Err(AppError::BackendUnavailable)
        ));
    }

    #[test]
    fn top_predictions_are_ordered_tied_by_index_and_capped() {
        let labels = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let mut scored = Vec::new();
        let predictions = top_predictions(&[0.1, 0.5, 0.5], &labels, 2, &mut scored);
        assert_eq!(predictions.len(), 2);
        assert_eq!(predictions[0].label, "b");
        assert_eq!(predictions[1].label, "c");
        let missing = top_predictions(&[0.9], &[], 1, &mut scored);
        assert_eq!(missing[0].label, "class_0");
        assert!(top_predictions(&[0.1], &labels, 0, &mut scored).is_empty());
        assert!(rank(&[0.1, 0.2], 0, &labels, 1).is_empty());
    }
}
