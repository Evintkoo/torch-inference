// Copyright (c) 2026 Torviello.
//! Route-to-role mapping, rate-limit budgets and CORS handling for the HTTP boundary (split out of api/mod.rs for the CQ-02 500-line bound).

use axum::extract::Request;
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN,
    ACCESS_CONTROL_REQUEST_METHOD, CACHE_CONTROL, ORIGIN, VARY,
};
use axum::http::{HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::api::AppState;
use crate::auth::Principal;
use crate::error::{AppError, AppResult};

pub(super) fn required_access(method: &Method, path: &str) -> (&'static str, &'static str) {
    if path.starts_with("/system") {
        return ("admin", "engine.admin");
    }
    // Changing the registry is administrative (ENG-025).
    if (method == Method::POST && path == "/api/v1/models")
        || method == Method::DELETE && path == "/api/v1/models/{modelId}"
    {
        return ("admin", "engine.admin");
    }
    if cancels_download(method, path)
        || method == Method::POST
            && (path.ends_with("/download") || path.ends_with("/load") || path.ends_with("/unload"))
    {
        return ("operator", "engine.models.write");
    }
    ("inference", "engine.inference")
}

fn cancels_download(method: &Method, path: &str) -> bool {
    method == Method::DELETE && path == "/models/{modelId}/download"
}

/// A change that needs the admin role, and a cancel, need a known caller
/// whatever the public list says: that list names paths, so opening one method
/// of a path would open these too.
pub(super) fn always_authenticated(method: &Method, path: &str) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
        && required_access(method, path).0 == "admin"
        || cancels_download(method, path)
}

/// A refused registration has its own contract event.
pub(super) fn log_denial(method: &Method, path: &str, principal: &Principal, error: &AppError) {
    if method == Method::POST && path == "/api/v1/models" {
        super::admin::denied(&principal.actor, None, error);
    }
}

pub(super) fn cors_headers(response: &mut Response, cors_origin: &str) {
    if let Ok(value) = HeaderValue::from_str(cors_origin) {
        response
            .headers_mut()
            .insert(ACCESS_CONTROL_ALLOW_ORIGIN, value);
    }
    response.headers_mut().insert(
        ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, DELETE"),
    );
    response.headers_mut().insert(
        ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("authorization, content-type, idempotency-key"),
    );
    response
        .headers_mut()
        .append(VARY, HeaderValue::from_static("Origin"));
}

pub(super) async fn apply_cors(cors_origin: &str, request: Request, next: Next) -> Response {
    let origin = request
        .headers()
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let preflight = request.method() == Method::OPTIONS
        && request
            .headers()
            .contains_key(ACCESS_CONTROL_REQUEST_METHOD);
    let mut response = if preflight {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };
    if origin.as_deref() == Some(cors_origin) {
        cors_headers(&mut response, cors_origin);
    }
    response
}

/// The 204 for a CORS preflight (OPTIONS with Access-Control-Request-Method)
/// from the configured origin; `None` for anything else, which then goes
/// through auth as usual. An empty configured origin matches nothing.
pub(super) fn preflight(cors_origin: &str, request: &Request) -> Option<Response> {
    let origin = request.headers().get(ORIGIN)?.to_str().ok()?;
    if cors_origin.is_empty()
        || origin != cors_origin
        || request.method() != Method::OPTIONS
        || !request
            .headers()
            .contains_key(ACCESS_CONTROL_REQUEST_METHOD)
    {
        return None;
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    cors_headers(&mut response, cors_origin);
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Some(response)
}

/// ENG-018: health and metrics are never limited while they are open.
const UNLIMITED_ROUTES: [&str; 5] = [
    "/health",
    "/health/live",
    "/health/ready",
    "/api/v1/health",
    "/metrics",
];

/// Charge one request to its budget. Only a valid token spends the
/// authenticated one, so anonymous and bad-token traffic cannot exhaust it.
pub(super) fn spend_budget(state: &AppState, route: &str, authenticated: bool) -> AppResult<()> {
    if UNLIMITED_ROUTES.contains(&route) && !state.config.access_control.requires_auth(route) {
        return Ok(());
    }
    let limiter = if authenticated {
        &state.rate
    } else {
        &state.anon_rate
    };
    limiter.lock().map_err(|_| AppError::Internal)?.check()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_access_matches_route_semantics() {
        assert_eq!(
            required_access(&Method::GET, "/system/status"),
            ("admin", "engine.admin")
        );
        assert_eq!(
            required_access(&Method::POST, "/models/demo/load"),
            ("operator", "engine.models.write")
        );
        assert_eq!(
            required_access(&Method::POST, "/models/demo/download"),
            ("operator", "engine.models.write")
        );
        assert_eq!(
            required_access(&Method::POST, "/models/demo/unload"),
            ("operator", "engine.models.write")
        );
        assert_eq!(
            required_access(&Method::POST, "/classify"),
            ("inference", "engine.inference")
        );
        assert_eq!(
            required_access(&Method::GET, "/models"),
            ("inference", "engine.inference")
        );
        assert_eq!(
            required_access(&Method::DELETE, "/models/{modelId}/download"),
            ("operator", "engine.models.write")
        );
        for (method, path) in [
            (Method::POST, "/api/v1/models"),
            (Method::DELETE, "/api/v1/models/{modelId}"),
        ] {
            assert_eq!(required_access(&method, path), ("admin", "engine.admin"));
        }
        assert_eq!(
            required_access(&Method::GET, "/api/v1/models"),
            ("inference", "engine.inference")
        );
    }
}
