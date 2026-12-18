// Copyright (c) 2026 Torviello.
//! Protocol Buffers wire encoding for the inference routes (ENG-021).
//!
//! The messages are generated at build time from
//! `contracts/proto/torviello/v1/inference.proto`. A request body arrives as
//! JSON, multipart, or protobuf; each handler decodes it into the one form it
//! validates, so the wires cannot diverge. The response is JSON or protobuf by
//! `Accept` negotiation; errors are always `application/problem+json`.
use axum::body::Bytes;
use axum::extract::Request;
use axum::http::HeaderMap;
use axum::http::header::{ACCEPT, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};

use crate::api::schemas::Meta;
use crate::error::{AppError, AppResult};

/// The generated `torviello.v1` messages.
#[allow(clippy::all, clippy::pedantic)]
pub mod pb {
    include!(concat!(env!("OUT_DIR"), "/torviello.v1.rs"));
}

/// The media type of every protobuf response.
pub const PROTOBUF: &str = "application/x-protobuf";
const PROTOBUF_TYPES: [&str; 2] = [PROTOBUF, "application/protobuf"];
const JSON: &str = "application/json";

/// How a request body was encoded, as the `wire` metric label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Json,
    Multipart,
    Protobuf,
}

impl Wire {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Multipart => "multipart",
            Self::Protobuf => "protobuf",
        }
    }
}

/// The media type of a header value, without parameters, lowercased.
fn essence(value: &str) -> String {
    value
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// Whether the request body is a protobuf message.
#[must_use]
pub fn is_protobuf(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| PROTOBUF_TYPES.contains(&essence(value).as_str()))
}

/// The `q` of one `Accept` entry; absent or unparsable means 1.
fn quality<'a>(parameters: impl Iterator<Item = &'a str>) -> f32 {
    parameters
        .filter_map(|parameter| parameter.split_once('='))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("q"))
        .and_then(|(_, value)| value.trim().parse::<f32>().ok())
        .filter(|q| (0.0..=1.0).contains(q))
        .unwrap_or(1.0)
}

/// Whether the response is protobuf. The higher `Accept` quality between
/// protobuf and JSON wins; `*/*` and `application/*` count for both. A tie, or
/// no preference at all, keeps the request's own wire; both refused is JSON.
#[must_use]
pub fn respond_protobuf(headers: &HeaderMap, request_protobuf: bool) -> bool {
    let (mut protobuf, mut json, mut any): (Option<f32>, Option<f32>, Option<f32>) =
        (None, None, None);
    for value in headers.get_all(ACCEPT) {
        let Ok(value) = value.to_str() else {
            continue;
        };
        for entry in value.split(',') {
            let mut parts = entry.split(';');
            let media = essence(parts.next().unwrap_or_default());
            let slot = if PROTOBUF_TYPES.contains(&media.as_str()) {
                &mut protobuf
            } else if media == JSON {
                &mut json
            } else if media == "*/*" || media == "application/*" {
                &mut any
            } else {
                continue;
            };
            let q = quality(parts);
            *slot = Some(slot.map_or(q, |seen| seen.max(q)));
        }
    }
    let (protobuf, json) = (protobuf.or(any), json.or(any));
    if protobuf.is_none() && json.is_none() {
        return request_protobuf;
    }
    let (protobuf, json) = (protobuf.unwrap_or(0.0), json.unwrap_or(0.0));
    match protobuf.total_cmp(&json) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => request_protobuf && protobuf > 0.0,
    }
}

/// The whole request body. `enforce_limits` has already bounded and buffered
/// it, so this neither copies nor applies a second limit.
pub async fn body(request: Request) -> AppResult<Bytes> {
    axum::body::to_bytes(request.into_body(), usize::MAX)
        .await
        .map_err(|_| AppError::InvalidInput)
}

/// Decode one message. `bytes` fields come out as slices of `body` (no copy).
/// An undecodable body is `InvalidInput`; no byte of it is logged.
pub fn decode<M: prost::Message + Default>(route: &'static str, body: Bytes) -> AppResult<M> {
    let length = body.len();
    M::decode(body).map_err(|_| {
        tracing::debug!(
            event = "wire_rejected",
            route,
            wire = "protobuf",
            bytes = length
        );
        AppError::InvalidInput
    })
}

/// Count a request body as decoded into a valid request or rejected.
pub fn record<T>(route: &'static str, wire: Wire, result: &AppResult<T>) {
    let outcome = if result.is_ok() {
        "decoded"
    } else {
        "rejected"
    };
    crate::observability::wire_request(route, wire.label(), outcome);
}

/// A proto3 string field as a form field: empty means absent, like a
/// multipart field that was never sent. Surrounding space is trimmed, as the
/// multipart forms do.
#[must_use]
pub fn present(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// A required proto3 string field: empty is `InvalidInput`, as a JSON body
/// without the field is.
pub fn required(value: String) -> AppResult<String> {
    if value.is_empty() {
        Err(AppError::InvalidInput)
    } else {
        Ok(value)
    }
}

/// A 200 response carrying one encoded message.
pub fn protobuf<M: prost::Message>(message: &M) -> Response {
    ([(CONTENT_TYPE, PROTOBUF)], message.encode_to_vec()).into_response()
}

/// The envelope metadata as its message.
#[must_use]
pub fn meta(meta: Meta) -> pb::Meta {
    pb::Meta {
        latency_ms: meta.latency_ms,
        model_id: meta.model_id,
        backend: meta.backend,
        postprocessing_applied: meta.postprocessing_applied,
        postprocess_steps: meta.postprocess_steps,
        warnings: meta.warnings,
        version: meta.version,
        request_id: meta.request_id,
    }
}

/// A count or index as a `uint32` field; every one the engine emits is far
/// below `u32::MAX` (at most 128 images, 1000 detections, the label count).
#[must_use]
pub fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(content_type: Option<&str>, accept: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(value) = content_type {
            headers.insert(CONTENT_TYPE, HeaderValue::from_str(value).expect("header"));
        }
        for value in accept {
            headers.append(ACCEPT, HeaderValue::from_str(value).expect("header"));
        }
        headers
    }

    #[test]
    fn protobuf_request_bodies_are_recognized_by_media_type() {
        for value in [
            "application/x-protobuf",
            "application/protobuf",
            "Application/X-Protobuf; messageType=torviello.v1.ClassifyRequest",
        ] {
            assert!(is_protobuf(&headers(Some(value), &[])), "{value}");
        }
        for value in [
            "application/json",
            "multipart/form-data; boundary=x",
            "text/plain",
        ] {
            assert!(!is_protobuf(&headers(Some(value), &[])), "{value}");
        }
        assert!(!is_protobuf(&headers(None, &[])));
        let mut opaque = HeaderMap::new();
        opaque.insert(
            CONTENT_TYPE,
            HeaderValue::from_bytes(b"application/x-protobuf\xff").expect("header"),
        );
        assert!(!is_protobuf(&opaque));
    }

    /// T-WIRE-01: every negotiation rule, one row each.
    #[test]
    fn accept_negotiation_follows_quality_then_the_request_wire() {
        let rows: [(&[&str], bool, bool); 16] = [
            (&[], false, false),
            (&[], true, true),
            (&["application/x-protobuf"], false, true),
            (&["application/protobuf"], false, true),
            (&["application/json"], true, false),
            (&["*/*"], true, true),
            (&["*/*"], false, false),
            (&["application/*"], true, true),
            (&["text/html"], true, true),
            (
                &["application/json;q=0.5, application/x-protobuf"],
                false,
                true,
            ),
            (
                &["application/json, application/x-protobuf;q=0.5"],
                true,
                false,
            ),
            (&["application/json, application/x-protobuf"], true, true),
            (
                &["application/json", "application/x-protobuf; q=0.9"],
                true,
                false,
            ),
            (&["application/x-protobuf;q=0"], true, false),
            (
                &["application/x-protobuf;q=0, application/json;q=0"],
                true,
                false,
            ),
            (
                &["APPLICATION/X-PROTOBUF; Q=bogus, application/json;q=0.2"],
                false,
                true,
            ),
        ];
        for (accept, request_protobuf, expected) in rows {
            assert_eq!(
                respond_protobuf(&headers(None, accept), request_protobuf),
                expected,
                "Accept {accept:?}, protobuf request {request_protobuf}"
            );
        }
        let mut opaque = headers(None, &["application/json"]);
        opaque.append(ACCEPT, HeaderValue::from_bytes(b"\xff").expect("header"));
        assert!(!respond_protobuf(&opaque, true));
    }

    /// The `OpenAPI` document names exactly the generated request and response
    /// messages: none it names is missing from the `.proto`, none is unused.
    #[test]
    fn the_openapi_names_every_route_message_and_only_those() {
        use prost::Name;
        let openapi = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contracts/openapi.yaml"
        ))
        .expect("openapi");
        let named: std::collections::BTreeSet<&str> = openapi
            .lines()
            .filter_map(|line| line.trim().strip_prefix("x-protobuf-message: "))
            .collect();
        let generated = [
            pb::InferRequest::full_name(),
            pb::InferResponse::full_name(),
            pb::ClassifyRequest::full_name(),
            pb::ClassifyResponse::full_name(),
            pb::DetectRequest::full_name(),
            pb::DetectResponse::full_name(),
            pb::TranscribeRequest::full_name(),
            pb::TranscribeResponse::full_name(),
            pb::SynthesizeRequest::full_name(),
        ];
        assert_eq!(
            named,
            generated.iter().map(String::as_str).collect(),
            "x-protobuf-message names"
        );
    }

    /// T-WIRE-08: an undecodable body is invalid input, never a panic.
    #[test]
    fn undecodable_bodies_are_invalid_input() {
        for body in [&b"\xff\xff\xff"[..], b"\x0a\x05ab", b"\x12\x7f"] {
            assert!(matches!(
                decode::<pb::ClassifyRequest>("classify", Bytes::copy_from_slice(body)),
                Err(AppError::InvalidInput)
            ));
        }
        let empty: pb::ClassifyRequest = decode("classify", Bytes::new()).expect("empty");
        assert_eq!(empty, pb::ClassifyRequest::default());
    }

    #[test]
    fn bytes_fields_share_the_request_buffer() {
        use prost::Message;
        let image = vec![7_u8; 4096];
        let encoded = Bytes::from(
            pb::ClassifyRequest {
                model_id: "m".to_owned(),
                images: vec![Bytes::from(image.clone())],
                top_k: None,
            }
            .encode_to_vec(),
        );
        let decoded: pb::ClassifyRequest = decode("classify", encoded.clone()).expect("decode");
        assert_eq!(decoded.images[0], image);
        let range = encoded.as_ptr_range();
        assert!(
            range.contains(&decoded.images[0].as_ptr()),
            "image was copied"
        );
    }

    #[test]
    fn meta_and_counts_convert_field_for_field() {
        let meta = meta(Meta {
            latency_ms: 3,
            model_id: "m".to_owned(),
            backend: "cpu".to_owned(),
            postprocessing_applied: true,
            postprocess_steps: vec!["clamp".to_owned()],
            warnings: vec!["w".to_owned()],
            version: "1".to_owned(),
            request_id: "r".to_owned(),
        });
        assert_eq!(
            (
                meta.latency_ms,
                meta.model_id.as_str(),
                meta.backend.as_str()
            ),
            (3, "m", "cpu")
        );
        assert!(meta.postprocessing_applied);
        assert_eq!(
            (meta.postprocess_steps, meta.warnings),
            (vec!["clamp".to_owned()], vec!["w".to_owned()])
        );
        assert_eq!(
            (meta.version.as_str(), meta.request_id.as_str()),
            ("1", "r")
        );
        assert_eq!((count(7), count(usize::MAX)), (7, u32::MAX));
        assert_eq!(present(" m "), Some("m".to_owned()));
        assert_eq!(present("  "), None);
        assert_eq!(required("m".to_owned()).expect("present"), "m");
        assert!(matches!(
            required(String::new()),
            Err(AppError::InvalidInput)
        ));
        assert_eq!(
            [Wire::Json, Wire::Multipart, Wire::Protobuf].map(Wire::label),
            ["json", "multipart", "protobuf"]
        );
    }
}
