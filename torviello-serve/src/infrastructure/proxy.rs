// Copyright (c) 2026 Torviello.
//! Passes the listed calls to the engine, with Serve's own token in place of
//! whatever the caller sent. Bodies stream both ways.

use std::error::Error;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Instant;

use axum::body::{Body, HttpBody};
use axum::extract::{Request, State};
use axum::http::response::Parts;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::body::{Frame, Incoming, SizeHint};
use hyper_util::client::legacy::Client as HyperClient;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde_json::Value;

use super::http::{App, problem};
use super::import::discard;
use super::log::now_ms;
use crate::application::engine_process::Upstream;
use crate::domain::catalog::Catalog;
use crate::domain::history::{Sample, Task, reason};
use crate::domain::route::{Call, listed};

/// Calls the engine, over plain HTTP on the loopback address.
pub type Client = HyperClient<HttpConnector, Body>;

#[must_use]
pub fn client() -> Client {
    HyperClient::builder(TokioExecutor::new()).build_http()
}

/// The most of a refusal that is read to find its reason.
const PROBLEM_LIMIT: u64 = 64 * 1024;

/// Headers that belong to one connection, not to the message.
const HOP_BY_HOP: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];
/// Who the caller is, where they are and what they expect of Serve.
const CALLERS: [&str; 6] = [
    "authorization",
    "cookie",
    "host",
    "expect",
    "forwarded",
    "x-real-ip",
];

fn end_to_end(headers: &HeaderMap, also: impl Fn(&str) -> bool) -> HeaderMap {
    let named: Vec<String> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|name| name.trim().to_ascii_lowercase())
        .collect();
    let stays = |name: &HeaderName| {
        let name = name.as_str();
        HOP_BY_HOP.contains(&name) || named.iter().any(|one| one == name) || also(name)
    };
    headers
        .iter()
        .filter(|(name, _)| !stays(name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// What of the caller's headers goes on to the engine.
#[must_use]
pub fn forwardable(headers: &HeaderMap) -> HeaderMap {
    end_to_end(headers, |name| {
        CALLERS.contains(&name) || name.starts_with("x-forwarded-")
    })
}

/// What of the engine's headers goes back to the caller. Serve alone says who
/// may read an answer, and it says nobody else.
#[must_use]
pub fn answer_headers(headers: &HeaderMap) -> HeaderMap {
    end_to_end(headers, |name| {
        name == "set-cookie" || name.starts_with("access-control-")
    })
}

/// The caller's body, of which the rest can still be read once the call to the
/// engine has ended.
#[derive(Clone)]
struct Shared(Arc<Mutex<Body>>);

impl Shared {
    fn with<T>(&self, act: impl FnOnce(&mut Body) -> T) -> T {
        act(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl HttpBody for Shared {
    type Data = <Body as HttpBody>::Data;
    type Error = <Body as HttpBody>::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        self.with(|body| Pin::new(body).poll_frame(context))
    }

    fn is_end_stream(&self) -> bool {
        self.with(|body| body.is_end_stream())
    }

    fn size_hint(&self) -> SizeHint {
        self.with(|body| body.size_hint())
    }
}

/// Why a call got no answer from the engine.
enum Failed {
    TooLarge,
    /// The caller stopped sending.
    CallerLeft,
    Engine,
}

impl Failed {
    fn of(error: &(dyn Error + 'static), caller_left: &AtomicBool) -> Self {
        let mut cause = Some(error);
        while let Some(error) = cause {
            if error.is::<LengthLimitError>() {
                return Self::TooLarge;
            }
            cause = error.source();
        }
        if caller_left.load(Ordering::Relaxed) {
            Self::CallerLeft
        } else {
            Self::Engine
        }
    }
}

fn call_word(call: Call) -> &'static str {
    match call {
        Call::Classify => "classify",
        Call::Detect => "detect",
        Call::Model => "model",
    }
}

/// The download call as Serve writes it from the catalog. What the caller sent,
/// query and body, is left behind, so that nobody can make Serve fetch another
/// address. `None` for a model that is not in the catalog.
fn from_catalog(catalog: &Catalog, path: &str, request: Request) -> Option<Request> {
    let id = path.strip_prefix("/models/")?.strip_suffix("/download")?;
    let body = catalog.download(id)?;
    let (mut parts, _) = request.into_parts();
    parts.uri = parts.uri.path().parse().ok()?;
    parts.headers = HeaderMap::new();
    let json = HeaderValue::from_static("application/json");
    parts.headers.insert(header::CONTENT_TYPE, json);
    parts
        .headers
        .insert(header::CONTENT_LENGTH, body.len().into());
    Some(Request::from_parts(parts, Body::from(body)))
}

/// Sends the call on to the engine, under Serve's token.
async fn send(
    app: &App,
    engine: &Upstream,
    request: Request,
    path: &str,
) -> Result<axum::http::Response<Incoming>, Failed> {
    let uri = request.uri();
    let query = uri
        .query()
        .map_or_else(String::new, |query| format!("?{query}"));
    let url = format!("http://127.0.0.1:{}{path}{query}", engine.port);
    let method = request.method().clone();
    let (parts, body) = request.into_parts();
    let whole = Shared(Arc::new(Mutex::new(body)));
    let caller_left = Arc::new(AtomicBool::new(false));
    let left = Arc::clone(&caller_left);
    let body = Limited::new(whole.clone(), app.engine.max_body_bytes()).map_err(move |error| {
        if !error.is::<LengthLimitError>() {
            left.store(true, Ordering::Relaxed);
        }
        error
    });
    // The engine reads the first `Authorization`. Serve's comes after the
    // caller's headers, so one of theirs that got through would be refused.
    let mut onward = axum::http::Request::builder().method(method).uri(url);
    for (name, value) in &forwardable(&parts.headers) {
        onward = onward.header(name, value);
    }
    let onward = onward
        .header(header::AUTHORIZATION, format!("Bearer {}", engine.token))
        // The engine hangs up on a larger body while it is still being sent,
        // and its refusal is then lost. So Serve stops at the same size itself.
        .body(Body::new(body));
    let sent = match onward {
        Ok(onward) => {
            let mut gone = engine.gone.clone();
            tokio::select! {
                biased;
                // Dropped with the call: it is not tried again on a port that
                // another program may hold by now.
                _ = gone.changed() => Err(Failed::Engine),
                sent = app.client.request(onward) => {
                    sent.map_err(|error| Failed::of(&error, &caller_left))
                }
            }
        }
        Err(_) => Err(Failed::Engine),
    };
    let too_large = match &sent {
        Ok(answer) => answer.status() == StatusCode::PAYLOAD_TOO_LARGE,
        Err(failed) => matches!(failed, Failed::TooLarge),
    };
    if too_large {
        // The refusal is lost on a caller that is hung up on while it sends.
        discard(whole, app.imports.idle).await;
    }
    sent
}

/// The engine's answer as it goes back, and the reason of its refusal.
async fn relay(answer: axum::http::Response<Incoming>) -> (Parts, Body, Option<String>) {
    let (mut parts, body) = answer.into_parts();
    parts.headers = answer_headers(&parts.headers);
    let refused = parts.status.is_client_error() || parts.status.is_server_error();
    let mut error = parts
        .status
        .canonical_reason()
        .filter(|_| refused)
        .map(str::to_owned);
    let mut body = Body::new(body);
    let small = body
        .size_hint()
        .upper()
        .is_some_and(|size| size <= PROBLEM_LIMIT);
    if refused && small {
        if let Ok(bytes) = axum::body::to_bytes(body, usize::MAX).await {
            let problem: Option<Value> = serde_json::from_slice(&bytes).ok();
            // The engine writes `detail` for people; it holds no content of a
            // request.
            if let Some(detail) = problem.as_ref().and_then(|p| p["detail"].as_str()) {
                error = Some(reason(detail));
            }
            body = Body::from(bytes);
        } else {
            body = Body::empty();
            parts.headers.remove(header::CONTENT_LENGTH);
        }
    }
    (parts, body, error)
}

/// What a call changes about the downloads Serve knows to be under way.
struct Noted<'a> {
    method: Method,
    /// The model of a download call, or of a deletion.
    model: Option<&'a str>,
    /// A download this call was the first to start.
    new: bool,
}

impl<'a> Noted<'a> {
    /// Before the engine is asked: its word that a download failed may come
    /// ahead of its answer.
    fn before(app: &App, method: &Method, path: &'a str) -> Self {
        let download = path
            .strip_prefix("/models/")
            .and_then(|rest| rest.strip_suffix("/download"));
        let new = *method == Method::POST
            && download.is_some_and(|id| {
                let folder = app.kept.models();
                app.engine.outcomes().download_started(id, &folder)
            });
        Self {
            method: method.clone(),
            model: download.or_else(|| path.strip_prefix("/api/v1/models/")),
            new,
        }
    }

    /// Over: a cancelled download, a deleted model, or one that was not begun.
    fn after(&self, app: &App, sent: &Result<axum::http::Response<Incoming>, Failed>) {
        let done = sent
            .as_ref()
            .is_ok_and(|answer| answer.status().is_success());
        let over = (self.method == Method::DELETE && done)
            || (self.method == Method::POST && self.new && !done);
        if let Some(id) = self.model.filter(|_| over) {
            app.engine.outcomes().download_over(id);
        }
    }
}

pub(super) async fn forward(State(app): State<Arc<App>>, request: Request) -> Response {
    let (method, uri) = (request.method().clone(), request.uri().clone());
    let Some((call, path)) = listed(method.as_str(), uri.path()) else {
        app.log.route_refused();
        let detail = "Serve does not pass this call to the engine.";
        return problem(StatusCode::NOT_FOUND, "not_found", detail);
    };
    let request = if method == Method::POST && path.ends_with("/download") {
        let Some(request) = from_catalog(&app.catalog, path, request) else {
            app.log.route_refused();
            let detail = "Serve downloads the models of its catalog only.";
            return problem(StatusCode::NOT_FOUND, "not_found", detail);
        };
        request
    } else {
        request
    };
    let Some(engine) = app.engine.upstream() else {
        let detail = "The engine is not running.";
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "engine_unavailable",
            detail,
        );
    };
    let task = match call {
        Call::Classify => Some(Task::Classification),
        Call::Detect => Some(Task::Detection),
        Call::Model => None,
    };
    let noted = Noted::before(&app, &method, path);
    let _running = task.map(|_| app.history.begin());
    let begun = Instant::now();
    let sent = send(&app, &engine, request, path).await;
    noted.after(&app, &sent);
    let record = |status: StatusCode, headers: &HeaderMap, error: Option<String>| {
        let Some(route) = task else { return };
        let word = |name| Some(headers.get(name)?.to_str().ok()?.to_owned());
        app.history.record(Sample {
            at: now_ms(),
            model: word("x-model-id"),
            route,
            millis: begun.elapsed().as_secs_f64() * 1000.0,
            status: status.as_u16(),
            request_id: word("x-request-id"),
            error,
        });
    };
    let answer = match sent {
        Ok(answer) => answer,
        Err(failed) => {
            let (status, code, detail) = match failed {
                Failed::TooLarge => {
                    let detail = "The request is larger than the engine takes.";
                    (StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large", detail)
                }
                Failed::CallerLeft => {
                    // Nothing was asked of the engine, so nothing is counted.
                    let detail = "The request ended before it was whole.";
                    return problem(StatusCode::BAD_REQUEST, "bad_request", detail);
                }
                Failed::Engine => {
                    app.log.engine_call_failed(call_word(call), "no_answer");
                    let detail = "The engine did not answer.";
                    (StatusCode::BAD_GATEWAY, "engine_failed", detail)
                }
            };
            record(status, &HeaderMap::new(), Some(reason(detail)));
            return problem(status, code, detail);
        }
    };
    let (parts, body, error) = relay(answer).await;
    record(parts.status, &parts.headers, error);
    Response::from_parts(parts, body)
}
