// Copyright (c) 2026 Torviello.
//! Speech transcription over the `Runtime` port for ENG-009.
//!
//! Adapter contract: the traced module takes `[1, samples]` floats in
//! `[-1, 1]` at the model's sample rate (any model-specific normalization is
//! inside the module) and returns `[1, frames, vocab]` CTC logits. Decoding
//! is greedy and lives in `crate::audio`.
use std::time::Instant;

use axum::Json;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Extension, FromRequest, Multipart, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::api::schemas::Envelope;
use crate::api::wire::{self, Wire, pb};
use crate::api::{AppState, RequestContext};
use crate::audio::{self, Pcm};
use crate::error::{AppError, AppResult};
use crate::runtime::{TASK_TRANSCRIPTION, TensorInput};

const UNDETERMINED: &str = "und";

#[derive(Debug, Serialize)]
pub struct Transcript {
    pub text: String,
    pub language: String,
    pub duration_ms: u64,
}

#[derive(Default)]
struct SttForm {
    file: Option<axum::body::Bytes>,
    model_id: Option<String>,
    text_format: bool,
}

async fn read_form(multipart: Result<Multipart, MultipartRejection>) -> AppResult<SttForm> {
    let mut multipart = multipart.map_err(|_| AppError::UnsupportedMediaType)?;
    let mut form = SttForm::default();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::InvalidInput)?
    {
        match field.name().unwrap_or_default() {
            "file" => {
                if form.file.is_some() {
                    return Err(AppError::InvalidInput);
                }
                let bytes = crate::api::upload::read_part(field).await?;
                if bytes.is_empty() {
                    return Err(AppError::InvalidInput);
                }
                form.file = Some(bytes);
            }
            "model_id" => {
                let text = field.text().await.map_err(|_| AppError::InvalidInput)?;
                form.model_id = Some(text.trim().to_owned());
            }
            "response_format" => {
                let text = field.text().await.map_err(|_| AppError::InvalidInput)?;
                form.text_format = text_format(text.trim())?;
            }
            // `language` is a hint; the model's own language is reported.
            _ => {}
        }
    }
    Ok(form)
}

/// `response_format`: "json" answers the envelope, "text" plain text.
fn text_format(value: &str) -> AppResult<bool> {
    match value {
        "json" => Ok(false),
        "text" => Ok(true),
        _ => Err(AppError::InvalidInput),
    }
}

fn read_protobuf(body: axum::body::Bytes) -> AppResult<SttForm> {
    let request: pb::TranscribeRequest = wire::decode("stt", body)?;
    Ok(SttForm {
        file: (!request.file.is_empty()).then_some(request.file),
        model_id: wire::present(&request.model_id),
        text_format: request
            .response_format
            .as_deref()
            .map_or(Ok(false), |value| text_format(value.trim()))?,
    })
}

async fn read_input(request: Request) -> (Wire, AppResult<SttForm>) {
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

/// The one validation both wires share.
fn validate_form(form: SttForm) -> AppResult<(String, axum::body::Bytes, bool)> {
    let model_id = form.model_id.ok_or(AppError::InvalidInput)?;
    crate::model::validate_model_id(&model_id)?;
    let bytes = form.file.ok_or(AppError::InvalidInput)?;
    Ok((model_id, bytes, form.text_format))
}

pub async fn transcribe(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    request: Request,
) -> AppResult<Response> {
    let started = Instant::now();
    let protobuf = wire::respond_protobuf(request.headers(), wire::is_protobuf(request.headers()));
    let (encoding, form) = read_input(request).await;
    let input = form.and_then(validate_form);
    wire::record("stt", encoding, &input);
    let (model_id, bytes, text_format) = input?;
    let guard = state.models.acquire(&model_id)?;
    context.model.set(&model_id);
    guard.require_task(TASK_TRANSCRIPTION)?;
    let rate = guard.sample_rate().ok_or(AppError::BackendUnavailable)?;
    let language = guard.language().unwrap_or(UNDETERMINED).to_owned();
    let backend = crate::api::backend_of(&guard);
    let admission = state.pool.admit_wait("stt").await?;
    let audit_id = crate::api::begin_audit(&state, &context, "inference", &model_id).await?;
    let result = admission.run(move || run(&guard, &bytes, rate)).await;
    crate::api::finish_audit(&state, audit_id, result.as_ref().err()).await;
    let (text, duration_ms) = result?;
    if text_format {
        return Ok(([(CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response());
    }
    let mut response: Envelope<Transcript> = crate::api::schemas::envelope(
        Transcript {
            text,
            language,
            duration_ms,
        },
        &model_id,
        &backend,
        Vec::new(),
    );
    response.meta.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    response.meta.request_id.clone_from(&context.request_id);
    if !protobuf {
        return Ok(Json(response).into_response());
    }
    let Envelope { data, meta } = response;
    Ok(wire::protobuf(&pb::TranscribeResponse {
        data: Some(pb::Transcript {
            text: data.text,
            language: data.language,
            duration_ms: data.duration_ms,
        }),
        meta: Some(wire::meta(meta)),
    }))
}

pub(crate) fn run(
    guard: &crate::runtime::ModelGuard,
    bytes: &[u8],
    rate: u32,
) -> AppResult<(String, u64)> {
    let source: Pcm = audio::parse_wav(bytes)?;
    let duration_ms = source.duration_ms();
    let samples = audio::resample(source.samples, source.sample_rate, rate);
    let length = i64::try_from(samples.len()).map_err(|_| AppError::PayloadTooLarge)?;
    let output = guard.infer(TensorInput::new(&samples, &[1, length]))?;
    let labels = guard.labels();
    Ok((
        audio::ctc_greedy(&output.data, labels.len(), labels),
        duration_ms,
    ))
}
