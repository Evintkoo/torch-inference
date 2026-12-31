// Copyright (c) 2026 Torviello.
//! `POST` and `DELETE` on `/api/v1/models`: the wire shape, the audit and the events.
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::admin::Parts;
use crate::api::catalog::summary;
use crate::api::classify::prep::ResizeFilter;
use crate::api::schemas::{Envelope, ModelDetail, envelope};
use crate::api::{AppState, RequestContext, begin_audit, finish_audit};
use crate::error::{AppError, AppResult};
use crate::model::{
    ModelRecord, default_input_channels, default_input_height, default_input_width,
    default_sample_rate, sha256_hex,
};

const TASKS: [&str; 6] = [
    "tts",
    "stt",
    "classification",
    "detection",
    "chat",
    "tensor",
];
const FORMATS: [&str; 3] = ["torchscript", "onnx", "torviello-tensor-v1"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelRegistration {
    model_id: String,
    task: String,
    format: String,
    asset_digest: AssetDigest,
    display_name: Option<String>,
    version: Option<String>,
    #[serde(default)]
    backend_requirements: Vec<String>,
    provenance: Option<Provenance>,
    #[serde(default)]
    labels: Vec<String>,
    input_channels: Option<u32>,
    input_height: Option<u32>,
    input_width: Option<u32>,
    #[serde(default)]
    resize_shorter: u32,
    resize_filter: Option<String>,
    resample: Option<String>,
    #[serde(default)]
    image_mean: Vec<f32>,
    #[serde(default)]
    image_std: Vec<f32>,
    detector_output: Option<String>,
    sample_rate: Option<u32>,
    language: Option<String>,
    import_file: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AssetDigest {
    algorithm: String,
    value: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Provenance {
    #[serde(rename = "source_scheme")]
    _source_scheme: Option<String>,
    license: Option<String>,
}

/// A registry key with a fixed set of values, read as the registry file reads it.
fn named<T: DeserializeOwned>(value: String, refusal: &str) -> AppResult<T> {
    serde_json::from_value(serde_json::Value::String(value))
        .map_err(|_| AppError::Refused(refusal.to_owned()))
}

impl ModelRegistration {
    /// The registry entry this asks for, and the file to import.
    fn into_record(self) -> AppResult<(ModelRecord, Option<String>)> {
        let refused = |reason: &str| Err(AppError::Refused(reason.to_owned()));
        if !TASKS.contains(&self.task.as_str()) {
            return refused(
                "task must be one of tts, stt, classification, detection, chat, tensor",
            );
        }
        if !FORMATS.contains(&self.format.as_str()) {
            return refused("format must be one of torchscript, onnx, torviello-tensor-v1");
        }
        if self.asset_digest.algorithm != "sha256" {
            return refused("asset_digest.algorithm must be \"sha256\"");
        }
        let resize_filter = match self.resize_filter {
            Some(value) => named(value, "resize_filter must be \"triangle\" or \"bicubic\"")?,
            None => ResizeFilter::default(),
        };
        let resample = self
            .resample
            .map(|value| named(value, "resample must be \"pillow\""))
            .transpose()?;
        let detector_output = self
            .detector_output
            .map(|value| named(value, "detector_output must be \"rows\" or \"detr\""))
            .transpose()?;
        let record = ModelRecord {
            id: self.model_id,
            version: self.version.unwrap_or_else(|| "1.0.0".to_owned()),
            content_hash: format!("sha256:{}", self.asset_digest.value.to_ascii_lowercase()),
            source_url: String::new(),
            display_name: self.display_name,
            task: self.task,
            format: self.format,
            size_bytes: 0,
            description: None,
            license: self.provenance.and_then(|provenance| provenance.license),
            backend_requirements: self.backend_requirements,
            labels: self.labels,
            input_channels: self.input_channels.unwrap_or_else(default_input_channels),
            input_height: self.input_height.unwrap_or_else(default_input_height),
            input_width: self.input_width.unwrap_or_else(default_input_width),
            resize_shorter: self.resize_shorter,
            resize_filter,
            resample,
            image_mean: self.image_mean,
            image_std: self.image_std,
            detector_output,
            sample_rate: self.sample_rate.unwrap_or_else(default_sample_rate),
            language: self.language,
        };
        Ok((record, self.import_file))
    }
}

fn parts(state: &AppState) -> Parts {
    Parts {
        registry: Arc::clone(&state.registry),
        assets: Arc::clone(&state.assets),
        acquisition: Arc::clone(&state.acquisition),
        models: Arc::clone(&state.models),
    }
}

fn actor(context: &RequestContext) -> &str {
    context
        .principal
        .as_ref()
        .map_or("local", |principal| principal.actor.as_str())
}

/// The event `model.registration_denied` of the contract.
pub(super) fn denied(actor: &str, model_id: Option<&str>, error: &AppError) {
    let error_code = error.code();
    tracing::warn!(
        event = "model.registration_denied",
        actor,
        model_id,
        error_code,
        "model registration denied"
    );
}

pub async fn register_model(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    payload: Result<Json<ModelRegistration>, JsonRejection>,
) -> AppResult<(StatusCode, Json<Envelope<ModelDetail>>)> {
    let request = payload
        .map_err(|rejection| match rejection {
            JsonRejection::MissingJsonContentType(_) => AppError::UnsupportedMediaType,
            JsonRejection::BytesRejection(_) => AppError::PayloadTooLarge,
            other => AppError::Refused(other.body_text()),
        })
        .and_then(|Json(request)| request.into_record())
        .inspect_err(|error| denied(actor(&context), None, error))?;
    // Its own task, so a client that goes away cannot stop it half way.
    tokio::spawn(registration(state, context, request))
        .await
        .map_err(|_| AppError::Internal)?
}

async fn registration(
    state: AppState,
    context: RequestContext,
    (record, import_file): (ModelRecord, Option<String>),
) -> AppResult<(StatusCode, Json<Envelope<ModelDetail>>)> {
    let id = record.id.clone();
    let valid = crate::model::validate_model_id(&id).is_ok();
    // Only a well-formed id reaches the audit trail and the log.
    let logged = valid.then_some(id.as_str());
    let audit_id = begin_audit(&state, &context, "register", logged.unwrap_or("invalid")).await?;
    let result = crate::admin::register(&parts(&state), record, import_file).await;
    finish_audit(&state, audit_id, result.as_ref().err()).await;
    result.inspect_err(|error| denied(actor(&context), logged, error))?;
    let registry = state.registry.snapshot();
    let record = registry.find(&id).ok_or(AppError::ModelNotFound)?;
    let descriptor = serde_json::to_vec(record).map_err(|_| AppError::Internal)?;
    let actor = actor(&context);
    let descriptor_digest = sha256_hex(&descriptor);
    tracing::info!(
        event = "model.registered",
        model_id = %id,
        actor,
        %descriptor_digest,
        "model registered"
    );
    let detail = ModelDetail::from_record(record, summary(&state, record).await);
    Ok((
        StatusCode::CREATED,
        Json(envelope(detail, &id, "none", Vec::new())),
    ))
}

pub async fn delete_model(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    Path(model_id): Path<String>,
) -> AppResult<StatusCode> {
    crate::model::validate_model_id(&model_id)?;
    tokio::spawn(async move {
        let audit_id = begin_audit(&state, &context, "delete", &model_id).await?;
        let result = crate::admin::delete(&parts(&state), &model_id).await;
        finish_audit(&state, audit_id, result.as_ref().err()).await;
        result?;
        let actor = actor(&context);
        tracing::info!(
            event = "model_deleted",
            model_id = %model_id,
            actor,
            "model deleted"
        );
        Ok(StatusCode::NO_CONTENT)
    })
    .await
    .map_err(|_| AppError::Internal)?
}
