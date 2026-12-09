// Copyright (c) 2026 Torviello.
//! Text to speech over the `Runtime` port (ENG-009).
//!
//! Adapter contract: the traced module takes `[1, tokens]` float token ids
//! (the voice is part of the asset) and returns `[1, samples]` waveform floats
//! in `[-1, 1]` at the model's sample rate. The engine tokenizes with the
//! model's own vocabulary, resamples to the contract's 24 kHz, and encodes
//! 16-bit PCM or WAV.
use std::convert::Infallible;

use axum::body::{Body, Bytes};
use axum::extract::{Extension, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::api::wire::{self, Wire, pb};
use crate::api::{AppState, RequestContext};
use crate::audio;
use crate::error::{AppError, AppResult};
use crate::runtime::{TASK_SYNTHESIS, TensorInput};

pub mod text;

const OUTPUT_RATE: u32 = 24_000;
const MAX_TEXT_CHARS: usize = 5_000;
const MAX_OUTPUT_SECONDS: usize = 60;
const STREAM_CHUNK_BYTES: usize = 9_600;
const PCM_TYPE: &str = "audio/L16; rate=24000; channels=1";

#[derive(Debug, Deserialize)]
struct TtsRequest {
    text: String,
    model_id: String,
    voice: Option<String>,
    speed: Option<f64>,
    pitch: Option<f64>,
    format: Option<String>,
    sample_rate: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Pcm,
    Wav,
}

/// Decode a JSON or `SynthesizeRequest` body; any other media type is 415.
fn decode(headers: &HeaderMap, body: &Bytes) -> AppResult<(Wire, AppResult<TtsRequest>)> {
    if wire::is_protobuf(headers) {
        let request =
            wire::decode::<pb::SynthesizeRequest>("tts", body.clone()).and_then(|request| {
                Ok(TtsRequest {
                    text: request.text,
                    model_id: wire::required(request.model_id)?,
                    voice: request.voice,
                    speed: request.speed,
                    pitch: request.pitch,
                    format: request.format,
                    sample_rate: request.sample_rate,
                })
            });
        return Ok((Wire::Protobuf, request));
    }
    let is_json = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    if !is_json {
        return Err(AppError::UnsupportedMediaType);
    }
    let request = serde_json::from_slice(body).map_err(|_| AppError::InvalidInput);
    Ok((Wire::Json, request))
}

fn parse(headers: &HeaderMap, body: &Bytes) -> AppResult<(TtsRequest, Format)> {
    let (encoding, request) = decode(headers, body)?;
    let checked = request.and_then(check);
    wire::record("tts", encoding, &checked);
    checked
}

/// The one validation both wires share.
fn check(request: TtsRequest) -> AppResult<(TtsRequest, Format)> {
    crate::model::validate_model_id(&request.model_id)?;
    let chars = request.text.chars().count();
    if request.text.trim().is_empty() {
        return Err(AppError::InvalidInput);
    }
    if chars > MAX_TEXT_CHARS {
        return Err(AppError::PayloadTooLarge);
    }
    // One fixed voice and unmodified speed and pitch: anything else is refused
    // rather than silently ignored.
    let unit = |value: Option<f64>| value.is_none_or(|v| (v - 1.0).abs() < f64::EPSILON);
    if !unit(request.speed)
        || !unit(request.pitch)
        || request
            .voice
            .as_deref()
            .is_some_and(|voice| voice != "default")
        || request.sample_rate.is_some_and(|rate| rate != OUTPUT_RATE)
    {
        return Err(AppError::InvalidInput);
    }
    let format = match request.format.as_deref() {
        None | Some("pcm_s16le") => Format::Pcm,
        Some("wav") => Format::Wav,
        Some(_) => return Err(AppError::InvalidInput),
    };
    Ok((request, format))
}

struct Synthesis {
    pcm: Vec<u8>,
    model_id: String,
}

async fn synthesize(
    state: &AppState,
    context: &RequestContext,
    request: TtsRequest,
) -> AppResult<Synthesis> {
    let guard = state.models.acquire(&request.model_id)?;
    guard.require_task(TASK_SYNTHESIS)?;
    let rate = guard.sample_rate().ok_or(AppError::BackendUnavailable)?;
    let ids = text::tokenize(&request.text, guard.labels())?;
    let admission = state.pool.admit_wait("tts").await?;
    let audit_id = crate::api::begin_audit(state, context, "inference", &request.model_id).await?;
    let result = admission
        .run(move || -> AppResult<Vec<u8>> {
            let length = i64::try_from(ids.len()).map_err(|_| AppError::PayloadTooLarge)?;
            let output = guard.infer(TensorInput {
                data: &ids,
                shape: &[1, length],
            })?;
            if output.data.is_empty() || output.data.len() > MAX_OUTPUT_SECONDS * rate as usize {
                return Err(AppError::Internal);
            }
            Ok(audio::to_pcm16(&audio::resample(
                output.data,
                rate,
                OUTPUT_RATE,
            )))
        })
        .await;
    crate::api::finish_audit(state, audit_id, result.as_ref().err()).await;
    Ok(Synthesis {
        pcm: result?,
        model_id: request.model_id,
    })
}

fn with_headers(mut response: Response, model_id: &str, request_id: &str) -> Response {
    let headers = response.headers_mut();
    for (name, value) in [
        ("x-model-id", model_id),
        ("x-sample-rate", "24000"),
        ("x-request-id", request_id),
    ] {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(HeaderName::from_static(name), value);
        }
    }
    response
}

pub async fn speak(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Response> {
    let (request, format) = parse(&headers, &body)?;
    let Synthesis { pcm, model_id } = synthesize(&state, &context, request).await?;
    let (content_type, payload) = match format {
        Format::Pcm => (PCM_TYPE, pcm),
        Format::Wav => ("audio/wav", audio::wav_from_pcm16(&pcm, OUTPUT_RATE)),
    };
    let response = ([(CONTENT_TYPE, content_type)], payload).into_response();
    Ok(with_headers(response, &model_id, &context.request_id))
}

/// Ordered 16-bit PCM chunks. Synthesis completes before the first chunk is
/// sent because the model is not incremental; chunking bounds each write and
/// lets a disconnected client stop the transfer.
pub async fn stream(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Response> {
    let (request, _) = parse(&headers, &body)?;
    let Synthesis { pcm, model_id } = synthesize(&state, &context, request).await?;
    let response = (
        [(CONTENT_TYPE, PCM_TYPE)],
        Body::from_stream(tokio_stream::iter(stream_chunks(pcm))),
    )
        .into_response();
    Ok(with_headers(response, &model_id, &context.request_id))
}

/// Split PCM into ordered chunks of at most `STREAM_CHUNK_BYTES` that all share
/// the one synthesized buffer (`Bytes::slice`), so nothing is copied.
fn stream_chunks(pcm: Vec<u8>) -> Vec<Result<Bytes, Infallible>> {
    let pcm = Bytes::from(pcm);
    (0..pcm.len())
        .step_by(STREAM_CHUNK_BYTES)
        .map(|start| Ok(pcm.slice(start..(start + STREAM_CHUNK_BYTES).min(pcm.len()))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json_headers() -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers
    }

    fn check(body: &str) -> AppResult<Format> {
        parse(&json_headers(), &Bytes::copy_from_slice(body.as_bytes())).map(|(_, format)| format)
    }

    #[test]
    fn stream_chunks_are_ordered_bounded_and_share_one_buffer() {
        let pcm: Vec<u8> = (0..(STREAM_CHUNK_BYTES * 2 + 7))
            .map(|index| u8::try_from(index % 253).expect("below 253"))
            .collect();
        let expected = pcm.clone();
        let base = pcm.as_ptr() as usize;
        let chunks: Vec<Bytes> = stream_chunks(pcm)
            .into_iter()
            .map(|chunk| chunk.expect("chunk"))
            .collect();
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|chunk| chunk.len() <= STREAM_CHUNK_BYTES));
        assert_eq!(chunks.concat(), expected);
        for chunk in &chunks {
            let at = chunk.as_ptr() as usize;
            assert!(
                (base..base + expected.len()).contains(&at),
                "every chunk points into the synthesized buffer (no copy)"
            );
        }
        assert_eq!(
            stream_chunks(Vec::new()),
            [] as [Result<Bytes, Infallible>; 0]
        );
    }

    #[test]
    fn valid_requests_select_the_format() {
        assert!(matches!(
            check(r#"{"text":"hi","model_id":"m"}"#),
            Ok(Format::Pcm)
        ));
        assert!(matches!(
            check(
                r#"{"text":"hi","model_id":"m","format":"wav","speed":1.0,"pitch":1,"sample_rate":24000,"voice":"default","language":"en"}"#
            ),
            Ok(Format::Wav)
        ));
    }

    #[test]
    fn unsupported_options_are_refused_not_ignored() {
        for bad in [
            r#"{"text":"hi","model_id":"m","speed":1.5}"#,
            r#"{"text":"hi","model_id":"m","pitch":0.5}"#,
            r#"{"text":"hi","model_id":"m","voice":"alto"}"#,
            r#"{"text":"hi","model_id":"m","sample_rate":16000}"#,
            r#"{"text":"hi","model_id":"m","format":"mp3"}"#,
            r#"{"text":"   ","model_id":"m"}"#,
            r#"{"text":"hi"}"#,
            r#"{"text":"hi","model_id":"../x"}"#,
            "{broken",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
        let long = format!(r#"{{"text":"{}","model_id":"m"}}"#, "a".repeat(5_001));
        assert!(matches!(check(&long), Err(AppError::PayloadTooLarge)));
        assert!(matches!(
            parse(&HeaderMap::new(), &Bytes::from_static(b"{}")),
            Err(AppError::UnsupportedMediaType)
        ));
    }
}
