// Copyright (c) 2026 Torviello.
//! Generic float tensor inference over the `Runtime` port (ENG-011).
//!
//! The request and response carry an explicit `{dtype, shape, data}` envelope
//! so the contract is self-describing. Only `float32` is supported; rank and
//! element counts are bounded before the data reaches the model. The same
//! request and response travel as JSON or as `torviello.v1` protobuf messages.
use std::time::Instant;

use axum::body::Bytes;
use axum::extract::{Extension, State};
use axum::http::HeaderMap;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::api::wire::{self, Wire, pb};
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
    if elements != value.data.len() || !crate::runtime::output::all_finite(&value.data) {
        return Err(AppError::InvalidInput);
    }
    Ok(elements)
}

/// Decode a JSON or protobuf body into the one request shape.
fn decode(body: Bytes, encoding: Wire) -> AppResult<TensorRequest> {
    if encoding == Wire::Protobuf {
        let request: pb::InferRequest = wire::decode("infer", body)?;
        let input = request.input.ok_or(AppError::InvalidInput)?;
        return Ok(TensorRequest {
            model_id: wire::required(request.model_id)?,
            input: TensorValue {
                dtype: input.dtype,
                shape: input.shape,
                data: input.data,
            },
        });
    }
    serde_json::from_slice(&body).map_err(|_| AppError::InvalidInput)
}

/// Parse and validate a request body; CPU-bound, so it runs on the pool.
fn parse(body: Bytes, encoding: Wire) -> AppResult<TensorRequest> {
    let request = decode(body, encoding).and_then(|request| {
        crate::model::validate_model_id(&request.model_id)?;
        validate(&request.input)?;
        Ok(request)
    });
    wire::record("infer", encoding, &request);
    request
}

/// The response body: the envelope as JSON or as an `InferResponse`.
fn encode(
    response: crate::api::schemas::Envelope<TensorValue>,
    protobuf: bool,
) -> AppResult<Vec<u8>> {
    if !protobuf {
        return serde_json::to_vec(&response).map_err(|_| AppError::Internal);
    }
    let crate::api::schemas::Envelope { data, meta } = response;
    Ok(prost::Message::encode_to_vec(&pb::InferResponse {
        data: Some(pb::Tensor {
            dtype: data.dtype,
            shape: data.shape,
            data: data.data,
        }),
        meta: Some(wire::meta(meta)),
    }))
}

fn micros_since(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX)
}

/// Parsing, inference, and serialization are each CPU-bound for large
/// tensors, so all three run on the inference pool under one permit.
pub async fn infer(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Response> {
    let started = Instant::now();
    let request_wire = if wire::is_protobuf(&headers) {
        Wire::Protobuf
    } else if headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"))
    {
        Wire::Json
    } else {
        return Err(AppError::UnsupportedMediaType);
    };
    let protobuf = wire::respond_protobuf(&headers, request_wire == Wire::Protobuf);
    let admission = state.pool.admit_wait("infer").await?;
    let admitted = Instant::now();
    let (admission, (request, parse_us)) = admission
        .step(move || {
            let begun = Instant::now();
            parse(body, request_wire).map(|request| (request, micros_since(begun)))
        })
        .await?;
    let TensorRequest { model_id, input } = request;

    let guard = state.models.acquire(&model_id)?;
    context.model.set(&model_id);
    guard.require_task(TASK_TENSOR)?;
    let backend = crate::api::backend_of(&guard);
    let audit_id = crate::api::begin_audit(&state, &context, "inference", &model_id).await?;
    let result = admission
        .step(move || {
            let begun = Instant::now();
            guard
                .infer(TensorInput::validated(&input.data, &input.shape))
                .map(|output| (output, micros_since(begun)))
        })
        .await;
    crate::api::finish_audit(&state, audit_id, result.as_ref().err()).await;
    let (admission, (output, infer_us)) = result?;
    if output.data.len() > MAX_ELEMENTS || output.shape.len() > MAX_RANK {
        return Err(AppError::Internal);
    }
    let request_id = context.request_id;
    let (encoded, encode_us) = admission
        .run(move || {
            let begun = Instant::now();
            let mut response = crate::api::schemas::envelope(
                TensorValue {
                    dtype: DTYPE.to_owned(),
                    shape: output.shape,
                    data: output.data,
                },
                &model_id,
                &backend,
                Vec::new(),
            );
            response.meta.latency_ms =
                u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            response.meta.request_id = request_id;
            encode(response, protobuf).map(|encoded| (encoded, micros_since(begun)))
        })
        .await?;
    // Q3: the work inside each blocking step; the rest of `total_us` is the
    // hand-offs between them (and the audit, when persistence is on).
    let total_us = micros_since(admitted);
    tracing::debug!(
        event = "infer_steps",
        parse_us,
        infer_us,
        encode_us,
        total_us
    );
    let content_type = if protobuf {
        wire::PROTOBUF
    } else {
        "application/json"
    };
    Ok(([(CONTENT_TYPE, content_type)], encoded).into_response())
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
