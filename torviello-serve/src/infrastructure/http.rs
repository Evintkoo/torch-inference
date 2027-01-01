// Copyright (c) 2026 Torviello.
//! Serve's address and what it answers there.

use std::io;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get, post};
use serde_json::json;
use tokio::net::{TcpListener, TcpStream};

use super::import::{self, Imports};
use super::inventory::Inventory;
use super::log::Log;
use super::settings::Store;
use super::web::{self, Asset};
use super::{api, proxy};
use crate::application::engine_process::EngineProcess;
use crate::domain::catalog::Catalog;
use crate::domain::history::History;
use crate::domain::origin::{Fetch, Refused, allowed, fetched};
use crate::domain::settings::browser_opens;

/// How many ports after the first one are tried (FR-1: 8421 up to 8431).
const LATER_PORTS: u16 = 10;
const POLICY: &str = "default-src 'self'; img-src 'self' blob:; frame-ancestors 'none'";

/// What the routes need.
pub struct App {
    pub port: u16,
    /// `--port` was used, in place of the saved port.
    pub port_given: bool,
    /// The saved port another program had at the start.
    pub port_taken: Option<u16>,
    pub page: &'static [Asset],
    pub started_at: u64,
    pub log: Arc<Log>,
    pub engine: EngineProcess,
    pub history: Arc<History>,
    pub client: proxy::Client,
    pub catalog: Catalog,
    pub inventory: Inventory,
    pub kept: Arc<Store>,
    pub imports: Imports,
}

/// Serve can be ended with this; the engine is ended first.
pub async fn stop_asked() {
    let interrupted = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminated = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut signal) => drop(signal.recv().await),
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminated = std::future::pending::<()>();
    tokio::select! {
        () = interrupted => {},
        () = terminated => {},
    }
}

/// Every answer, a refusal included, passes through both layers.
pub fn router(app: Arc<App>) -> Router {
    api_routes()
        .into_iter()
        .fold(Router::new(), |router, (path, calls)| {
            router.route(path, calls)
        })
        .fallback(other)
        .method_not_allowed_fallback(wrong_method)
        .layer(middleware::from_fn_with_state(Arc::clone(&app), guard))
        .layer(middleware::from_fn(secure))
        .with_state(app)
}

type Route = (&'static str, MethodRouter<Arc<App>>);

fn route(path: &'static str, calls: MethodRouter<Arc<App>>) -> Route {
    (path, calls)
}

/// Every address Serve answers itself, apart from the page. The test of the
/// `Host` and `Origin` rule asks each of [`api_paths`], so a route added here
/// cannot be left out of it.
fn api_routes() -> [Route; 8] {
    [
        route("/api/status", get(api::status)),
        route("/api/engine/restart", post(api::restart)),
        route("/api/activity", get(api::activity)),
        route("/api/models", get(api::models)),
        // The handler holds the file to its own limit, chunk by chunk.
        route(
            "/api/models/import",
            post(import::import).layer(DefaultBodyLimit::disable()),
        ),
        route("/api/settings", get(api::settings).put(api::save_settings)),
        route("/api/logs", get(api::logs)),
        route("/api/requests", get(api::requests)),
    ]
}

#[must_use]
pub fn api_paths() -> Vec<&'static str> {
    api_routes().into_iter().map(|(path, _)| path).collect()
}

/// The first free port from `first` on that a browser opens, on the loopback
/// address only.
pub async fn listen(first: u16) -> io::Result<TcpListener> {
    let mut failed = io::Error::from(io::ErrorKind::AddrInUse);
    for port in first..=first.saturating_add(LATER_PORTS) {
        if !browser_opens(port) || answered(port).await {
            failed = io::Error::from(io::ErrorKind::AddrInUse);
            continue;
        }
        match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
            Ok(listener) => return Ok(listener),
            Err(error) => failed = error,
        }
    }
    Err(failed)
}

/// Whether something accepts connections there. Asked first, because with
/// `SO_REUSEADDR`, which a quick restart needs, macOS binds the loopback address
/// beside a program that holds the port on every address.
async fn answered(port: u16) -> bool {
    let connected = TcpStream::connect((Ipv4Addr::LOCALHOST, port));
    let asked = tokio::time::timeout(Duration::from_millis(200), connected).await;
    asked.is_ok_and(|connected| connected.is_ok())
}

async fn wrong_method() -> Response {
    let detail = "This address does not take that method.";
    problem(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed", detail)
}

async fn guard(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let host = only(headers, &header::HOST);
    let origin = only(headers, &header::ORIGIN);
    // A request target in absolute form carries a host of its own, which then
    // counts instead of `Host`.
    let verdict = allowed(host, origin, app.port).and_then(|()| {
        request
            .uri()
            .authority()
            .map_or(Ok(()), |name| allowed(Some(name.as_str()), None, app.port))
    });
    let said = |name| only(headers, &HeaderName::from_static(name));
    let fetch = Fetch {
        site: said("sec-fetch-site"),
        mode: said("sec-fetch-mode"),
        dest: said("sec-fetch-dest"),
    };
    let method = request.method().as_str();
    let verdict = verdict.and_then(|()| fetched(method, request.uri().path(), fetch));
    match verdict {
        Ok(()) => next.run(request).await,
        Err(reason) => {
            app.log.request_refused(reason);
            refusal(reason)
        }
    }
}

/// The value of a header that may be sent once. A doubled or unreadable one
/// reads as empty, which is never allowed.
fn only<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?;
    Some(match values.next() {
        None => first.to_str().unwrap_or(""),
        Some(_) => "",
    })
}

async fn secure(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-cache"));
    response
}

/// The calls for the engine, which the proxy checks itself, and the page.
async fn other(state: State<Arc<App>>, request: Request) -> Response {
    if request.uri().path().starts_with("/engine/") {
        proxy::forward(state, request).await
    } else {
        page(&state.0, &request)
    }
}

fn page(app: &App, request: &Request) -> Response {
    let Some(found) = web::file(app.page, request.uri().path()) else {
        return problem(
            StatusCode::NOT_FOUND,
            "not_found",
            "Serve has nothing at this address.",
        );
    };
    if matches!(*request.method(), Method::GET | Method::HEAD) {
        found
    } else {
        let detail = "The page can only be read.";
        problem(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed", detail)
    }
}

fn refusal(reason: Refused) -> Response {
    let detail = match reason {
        Refused::Host => "Serve answers only under its own local address.",
        Refused::Origin => "Serve answers only its own page.",
    };
    problem(StatusCode::FORBIDDEN, "forbidden", detail)
}

/// An error in the shape the engine sends.
pub(super) fn problem(status: StatusCode, code: &str, detail: &str) -> Response {
    let title = status.canonical_reason().unwrap_or("Error");
    let body = json!({"title": title, "status": status.as_u16(), "code": code, "detail": detail});
    let kind = [(header::CONTENT_TYPE, "application/problem+json")];
    (status, kind, body.to_string()).into_response()
}
