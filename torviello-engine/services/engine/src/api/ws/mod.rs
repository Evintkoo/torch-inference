// Copyright (c) 2026 Torviello.
//! `torviello.v1` WebSocket sessions for realtime transcription,
//! classification, and detection (ENG-012). The wire format lives in
//! `protocol`; this module owns the session loop and the limits.
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{
    CloseFrame, Message, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection,
};
use axum::extract::{Extension, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::sync::OwnedSemaphorePermit;

use crate::api::classify::classify_images;
use crate::api::detect::{self, Thresholds};
use crate::api::{AppState, RequestContext, stt};
use crate::error::{AppError, AppResult};
use crate::runtime::{ModelGuard, TASK_CLASSIFICATION, TASK_DETECTION, TASK_TRANSCRIPTION};

pub mod protocol;

use protocol::{Client, Kind, Options, Rejection, SUBPROTOCOL, close};

const MISSED_PONGS: u32 = 2;
const DEFAULT_TOP_K: u32 = 5;
/// Hard memory bound handed to the websocket layer, as a multiple of the cap
/// so an over-cap frame is answered with close 1009 instead of a dropped socket.
const TRANSPORT_HEADROOM: usize = 4;

pub async fn audio(
    state: State<AppState>,
    context: Extension<RequestContext>,
    headers: HeaderMap,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    serve(Kind::Audio, state, context, &headers, upgrade)
}

pub async fn classify(
    state: State<AppState>,
    context: Extension<RequestContext>,
    headers: HeaderMap,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    serve(Kind::Classify, state, context, &headers, upgrade)
}

pub async fn detect(
    state: State<AppState>,
    context: Extension<RequestContext>,
    headers: HeaderMap,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    serve(Kind::Detect, state, context, &headers, upgrade)
}

fn serve(
    kind: Kind,
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    headers: &HeaderMap,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let Ok(upgrade) = upgrade else {
        return AppError::InvalidInput.into_response();
    };
    let offered = headers
        .get_all("sec-websocket-protocol")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|item| item.trim() == SUBPROTOCOL);
    if !offered {
        return AppError::InvalidInput.into_response();
    }
    let Ok(permit) = state.ws_slots.clone().try_acquire_owned() else {
        return AppError::Unavailable.into_response();
    };
    let cap = state.config.max_frame_bytes;
    upgrade
        .protocols([SUBPROTOCOL])
        .max_message_size(cap.saturating_mul(TRANSPORT_HEADROOM))
        .max_frame_size(cap.saturating_mul(TRANSPORT_HEADROOM))
        .on_upgrade(move |socket| session(socket, state, context, kind, permit))
}

fn task_for(kind: Kind) -> &'static str {
    match kind {
        Kind::Audio => TASK_TRANSCRIPTION,
        Kind::Classify => TASK_CLASSIFICATION,
        Kind::Detect => TASK_DETECTION,
    }
}

async fn send(socket: &mut WebSocket, value: &Value) -> bool {
    socket
        .send(Message::Text(value.to_string().into()))
        .await
        .is_ok()
}

/// How long a close we started waits for the client's Close reply.
const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// Send Close, then finish the closing handshake (RFC 6455 §7.1.1): read
/// until the client's Close, its disconnect, or `CLOSE_GRACE`, and only then
/// drop the connection. Dropping at once makes a client that is still
/// flushing a pong see a broken pipe instead of our Close (ticket 0062).
async fn close_with(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let close = Message::Close(Some(CloseFrame {
        code,
        reason: reason.into(),
    }));
    if socket.send(close).await.is_ok() {
        let _ = tokio::time::timeout(CLOSE_GRACE, async {
            while let Some(Ok(message)) = socket.recv().await {
                if matches!(message, Message::Close(_)) {
                    return;
                }
            }
        })
        .await;
    }
}

async fn session(
    mut socket: WebSocket,
    state: AppState,
    context: RequestContext,
    kind: Kind,
    _permit: OwnedSemaphorePermit,
) {
    let correlation = context.request_id.clone();
    let cap = state.config.max_frame_bytes;
    let mut model_id: Option<String> = None;
    let mut missed: u32 = 0;
    let mut ticker = tokio::time::interval(state.ws_ping_interval);
    ticker.tick().await;
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if missed >= MISSED_PONGS {
                    close_with(&mut socket, close::GOING_AWAY, "no pong").await;
                    return;
                }
                missed += 1;
                // A dead socket ends the session at the next `recv`.
                let _ = socket.send(Message::Ping(Vec::new().into())).await;
            }
            incoming = socket.recv() => {
                let Some(Ok(frame)) = incoming else { return };
                match frame {
                    Message::Pong(_) => missed = 0,
                    Message::Ping(_) => {}
                    Message::Close(_) => return,
                    Message::Binary(_) => {
                        close_with(&mut socket, close::UNSUPPORTED, "text frames only").await;
                        return;
                    }
                    Message::Text(text) => {
                        if text.len() > cap {
                            close_with(&mut socket, close::TOO_BIG, "frame too large").await;
                            return;
                        }
                        let ctx = Ctx { state: &state, context: &context, kind, correlation: &correlation };
                        let outcome = handle(&mut socket, &ctx, &mut model_id, text.as_str()).await;
                        if outcome == Flow::End {
                            return;
                        }
                    }
                }
            }
        }
    }
}

/// Per-session facts every message handler needs.
struct Ctx<'a> {
    state: &'a AppState,
    context: &'a RequestContext,
    kind: Kind,
    correlation: &'a str,
}

#[derive(PartialEq, Eq)]
enum Flow {
    Continue,
    End,
}

async fn violation(socket: &mut WebSocket, correlation: &str, rejection: &Rejection) -> Flow {
    let error = AppError::InvalidInput;
    send(
        socket,
        &protocol::error_message(correlation, rejection.id.as_deref(), &error),
    )
    .await;
    if rejection.fatal {
        close_with(socket, close::PROTOCOL, "protocol violation").await;
        return Flow::End;
    }
    Flow::Continue
}

async fn handle(
    socket: &mut WebSocket,
    ctx: &Ctx<'_>,
    model_id: &mut Option<String>,
    text: &str,
) -> Flow {
    let Ctx {
        state,
        context,
        kind,
        correlation,
    } = *ctx;
    let message = match protocol::parse(text, kind) {
        Ok(message) => message,
        Err(rejection) => return violation(socket, correlation, &rejection).await,
    };
    match message {
        Client::Ping { id } => {
            send(
                socket,
                &protocol::message("pong", correlation, id.as_deref(), json!({})),
            )
            .await;
        }
        Client::Close => {
            close_with(socket, close::NORMAL, "bye").await;
            return Flow::End;
        }
        Client::Config {
            id,
            model_id: wanted,
        } => {
            match state
                .models
                .acquire(&wanted)
                .and_then(|guard| guard.require_task(task_for(kind)).map(|()| guard))
            {
                Ok(guard) => {
                    let backend = guard.slot().backend.unwrap_or_else(|| "cpu".to_owned());
                    *model_id = Some(wanted.clone());
                    send(
                        socket,
                        &protocol::message(
                            "ready",
                            correlation,
                            id.as_deref(),
                            json!({"model_id": wanted, "backend": backend}),
                        ),
                    )
                    .await;
                }
                Err(error) => {
                    *model_id = None;
                    send(
                        socket,
                        &protocol::error_message(correlation, id.as_deref(), &error),
                    )
                    .await;
                }
            }
        }
        Client::Media { id, data, options } => {
            let Some(active) = model_id.clone() else {
                let rejection = Rejection {
                    fatal: true,
                    id,
                    error: "invalid_input",
                };
                return violation(socket, correlation, &rejection).await;
            };
            let reply = media(state, context, kind, &active, data, options).await;
            let value = match reply {
                Ok((kind_name, body)) => {
                    protocol::message(kind_name, correlation, id.as_deref(), body)
                }
                Err(error) => protocol::error_message(correlation, id.as_deref(), &error),
            };
            if !send(socket, &value).await {
                return Flow::End;
            }
        }
    }
    Flow::Continue
}

async fn media(
    state: &AppState,
    context: &RequestContext,
    kind: Kind,
    model_id: &str,
    data: Vec<u8>,
    options: Options,
) -> AppResult<(&'static str, Value)> {
    let guard = state.models.acquire(model_id)?;
    guard.require_task(task_for(kind))?;
    let admission = state.pool.admit("ws")?;
    let audit_id = crate::api::begin_audit(state, context, "inference", model_id).await?;
    let result = admission
        .run(move || compute(kind, &guard, data, &options))
        .await;
    crate::api::finish_audit(state, audit_id, result.as_ref().err()).await;
    result
}

fn compute(
    kind: Kind,
    guard: &ModelGuard,
    data: Vec<u8>,
    options: &Options,
) -> AppResult<(&'static str, Value)> {
    match kind {
        Kind::Audio => {
            let rate = guard.sample_rate().ok_or(AppError::BackendUnavailable)?;
            let (text, duration_ms) = stt::run(guard, &data, rate)?;
            let language = guard.language().unwrap_or("und");
            Ok((
                "transcript",
                json!({"text": text, "language": language, "duration_ms": duration_ms}),
            ))
        }
        Kind::Classify => {
            let top_k = options.top_k.unwrap_or(DEFAULT_TOP_K);
            let mut results = classify_images(guard, &[Bytes::from(data)], top_k)?;
            let first = results.pop().ok_or(AppError::Internal)?;
            Ok(("classification", json!({"predictions": first.predictions})))
        }
        Kind::Detect => {
            let spec = guard.image_spec().ok_or(AppError::BackendUnavailable)?;
            let defaults = Thresholds::default();
            let limits = Thresholds {
                confidence: options.confidence.unwrap_or(defaults.confidence),
                iou: options.iou.unwrap_or(defaults.iou),
                max_detections: options
                    .max_detections
                    .map_or(defaults.max_detections, |value| value as usize),
            };
            let found = detect::run(guard, &data, spec, limits)?;
            let mut body = json!({"detection_count": found.len(), "detections": found});
            let warnings = detect::overlap_warnings(guard, options.iou);
            if !warnings.is_empty() {
                body["warnings"] = json!(warnings);
            }
            Ok(("detections", body))
        }
    }
}

/// Default interval between server pings.
pub const DEFAULT_PING_INTERVAL: Duration = Duration::from_secs(20);
const PING_ENV: &str = "TORCH_WS_PING_INTERVAL_MS";

/// Ping interval from `TORCH_WS_PING_INTERVAL_MS` (100 ms to 5 minutes);
/// anything else keeps the default.
#[must_use]
pub fn ping_interval_from_env() -> Duration {
    parse_interval(std::env::var(PING_ENV).ok().as_deref())
}

fn parse_interval(raw: Option<&str>) -> Duration {
    raw.and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|millis| (100..=300_000).contains(millis))
        .map_or(DEFAULT_PING_INTERVAL, Duration::from_millis)
}

#[cfg(all(test, feature = "onnx"))]
mod detr_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_interval_is_bounded_and_falls_back() {
        assert_eq!(parse_interval(None), DEFAULT_PING_INTERVAL);
        assert_eq!(parse_interval(Some("250")), Duration::from_millis(250));
        for bad in ["", "abc", "99", "300001", "-5"] {
            assert_eq!(parse_interval(Some(bad)), DEFAULT_PING_INTERVAL, "{bad}");
        }
    }
}
