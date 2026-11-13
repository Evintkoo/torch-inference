// Copyright (c) 2026 Torviello.
//! Generic float tensor inference over the `Runtime` port (ENG-011).
//!
//! The request and response carry an explicit `{dtype, shape, data}` envelope
//! so the contract is self-describing. Only `float32` is supported; rank and
//! element counts are bounded before the data reaches the model.
use std::time::Instant;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Extension, State};
use axum::http::HeaderMap;
use axum::http::header::CONTENT_TYPE;
use serde::{Deserialize, Serialize};

use crate::api::schemas::Envelope;
use crate::api::{AppState, RequestContext};
use crate::error::{AppError, AppResult};
use crate::runtime::{TASK_TENSOR, TensorInput};

pub const MAX_RANK: usize = 8;
pub const MAX_ELEMENTS: usize = 1_048_576;
const DTYPE: &str = "float32";

#[derive(Debug, Deserialize)]
struct TensorRequest {
    model_id: String,
    input: TensorValue,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TensorValue {
    pub dtype: String,
    pub shape: Vec<i64>,
    pub data: Vec<f32>,
}

/// Validate dtype, rank, dimensions, element count, and data length. Returns
/// the element count. Oversize is 413; every other violation is 400.
pub fn validate(value: &TensorValue) -> AppResult<usize> {
    if value.dtype != DTYPE || value.shape.is_empty() || value.shape.len() > MAX_RANK {
        return Err(AppError::InvalidInput);
    }
    let mut elements: usize = 1;
    for dim in &value.shape {
        let dim = usize::try_from(*dim).map_err(|_| AppError::InvalidInput)?;
        if dim == 0 {
            return Err(AppError::InvalidInput);
        }
        elements = elements.checked_mul(dim).ok_or(AppError::PayloadTooLarge)?;
        if elements > MAX_ELEMENTS {
            return Err(AppError::PayloadTooLarge);
        }
    }
    if elements != value.data.len() || value.data.iter().any(|item| !item.is_finite()) {
        return Err(AppError::InvalidInput);
    }
    Ok(elements)
}

pub async fn infer(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Json<Envelope<TensorValue>>> {
    let started = Instant::now();
    let is_json = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    if !is_json {
        return Err(AppError::UnsupportedMediaType);
    }
    let request: TensorRequest =
        serde_json::from_slice(&body).map_err(|_| AppError::InvalidInput)?;
    crate::model::validate_model_id(&request.model_id)?;
    validate(&request.input)?;

    let guard = state.models.acquire(&request.model_id)?;
    guard.require_task(TASK_TENSOR)?;
    let audit_id =
        crate::api::begin_audit(&state, &context, "inference", &request.model_id).await?;
    let result = guard.infer(TensorInput {
        data: &request.input.data,
        shape: &request.input.shape,
    });
    crate::api::finish_audit(&state, audit_id, result.as_ref().err()).await;
    let output = result?;
    if output.data.len() > MAX_ELEMENTS || output.shape.len() > MAX_RANK {
        return Err(AppError::Internal);
    }
    let mut response = crate::api::schemas::envelope(
        TensorValue {
            dtype: DTYPE.to_owned(),
            shape: output.shape,
            data: output.data,
        },
        &request.model_id,
        guard.slot().backend.as_deref().unwrap_or("cpu"),
        Vec::new(),
    );
    response.meta.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    response.meta.request_id.clone_from(&context.request_id);
    Ok(Json(response))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(dtype: &str, shape: &[i64], len: usize) -> TensorValue {
        TensorValue {
            dtype: dtype.to_owned(),
            shape: shape.to_vec(),
            data: vec![0.0; len],
        }
    }

    #[test]
    fn valid_tensors_report_their_element_count() {
        assert_eq!(validate(&value("float32", &[2, 3], 6)).expect("ok"), 6);
        assert_eq!(validate(&value("float32", &[1], 1)).expect("ok"), 1);
    }

    #[test]
    fn violations_map_to_the_documented_errors() {
        for bad in [
            value("float64", &[1], 1),
            value("float32", &[], 0),
            value("float32", &[0], 0),
            value("float32", &[-2], 0),
            value("float32", &[1; 9], 1),
            value("float32", &[2, 2], 3),
        ] {
            assert!(matches!(validate(&bad), Err(AppError::InvalidInput)));
        }
        let mut non_finite = value("float32", &[1], 1);
        non_finite.data[0] = f32::NAN;
        assert!(matches!(validate(&non_finite), Err(AppError::InvalidInput)));
        assert!(matches!(
            validate(&value("float32", &[2_000_000], 0)),
            Err(AppError::PayloadTooLarge)
        ));
        assert!(matches!(
            validate(&value("float32", &[i64::MAX, 2], 0)),
            Err(AppError::PayloadTooLarge)
        ));
    }
}
