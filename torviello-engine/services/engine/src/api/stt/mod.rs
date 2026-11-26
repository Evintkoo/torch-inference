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
use axum::extract::{Extension, Multipart, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::api::schemas::Envelope;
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
    file: Option<Vec<u8>>,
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
                let bytes = field.bytes().await.map_err(|_| AppError::InvalidInput)?;
                if bytes.is_empty() {
                    return Err(AppError::InvalidInput);
                }
                form.file = Some(bytes.to_vec());
            }
            "model_id" => {
                let text = field.text().await.map_err(|_| AppError::InvalidInput)?;
                form.model_id = Some(text.trim().to_owned());
            }
            "response_format" => {
                let text = field.text().await.map_err(|_| AppError::InvalidInput)?;
                form.text_format = match text.trim() {
                    "json" => false,
                    "text" => true,
                    _ => return Err(AppError::InvalidInput),
                };
            }
            // `language` is a hint; the model's own language is reported.
            _ => {}
        }
    }
    Ok(form)
}

pub async fn transcribe(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    multipart: Result<Multipart, MultipartRejection>,
) -> AppResult<Response> {
    let started = Instant::now();
    let form = read_form(multipart).await?;
    let model_id = form.model_id.ok_or(AppError::InvalidInput)?;
    crate::model::validate_model_id(&model_id)?;
    let bytes = form.file.ok_or(AppError::InvalidInput)?;
    let guard = state.models.acquire(&model_id)?;
    guard.require_task(TASK_TRANSCRIPTION)?;
    let rate = guard.sample_rate().ok_or(AppError::BackendUnavailable)?;
    let language = guard.language().unwrap_or(UNDETERMINED).to_owned();
    let backend = crate::api::backend_of(&guard);
    let admission = state.pool.admit("stt")?;
    let audit_id = crate::api::begin_audit(&state, &context, "inference", &model_id).await?;
    let result = admission.run(move || run(&guard, &bytes, rate)).await;
    crate::api::finish_audit(&state, audit_id, result.as_ref().err()).await;
    let (text, duration_ms) = result?;
    if form.text_format {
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
    Ok(Json(response).into_response())
}

pub(crate) fn run(
    guard: &crate::runtime::ModelGuard,
    bytes: &[u8],
    rate: u32,
) -> AppResult<(String, u64)> {
    let source: Pcm = audio::parse_wav(bytes)?;
    let duration_ms = source.duration_ms();
    let samples = audio::resample(&source.samples, source.sample_rate, rate);
    let length = i64::try_from(samples.len()).map_err(|_| AppError::PayloadTooLarge)?;
    let output = guard.infer(TensorInput {
        data: &samples,
        shape: &[1, length],
    })?;
    let labels = guard.labels();
    Ok((
        audio::ctc_greedy(&output.data, labels.len(), labels),
        duration_ms,
    ))
}
