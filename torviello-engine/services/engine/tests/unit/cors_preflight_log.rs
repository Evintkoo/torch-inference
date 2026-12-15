// Copyright (c) 2026 Torviello.
//! T-CORS-03 and T-LOG-03: an allowed preflight is answered at the outermost
//! layer: no handler, no metrics, no request id; it logs one `cors_preflight`
//! at debug naming the route and nothing else. In its own test binary so the
//! process-wide metrics registry and the capturing subscriber see only it.
#[path = "../support/engine_config.rs"]
mod engine_config;

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use serde_json::Value;
use torviello_engine::api::{build_state, router};
use tower::ServiceExt;

const CONSOLE: &str = "https://console.example.test";

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("sink").extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn an_allowed_preflight_reaches_no_handler_and_logs_cors_preflight_at_debug() {
    let mut config = engine_config::config();
    config.auth_enabled = true;
    config.cors_allowed_origin = CONSOLE.to_owned();
    let app = router(&build_state(config).expect("state"));
    let sink = Sink::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer({
            let sink = sink.clone();
            move || sink.clone()
        })
        .finish();
    let _default = tracing::subscriber::set_default(subscriber);

    let preflight = Request::builder()
        .method("OPTIONS")
        .uri("/api/v1/detect")
        .header("origin", CONSOLE)
        .header("access-control-request-method", "POST")
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(preflight).await.expect("response");
    assert_eq!(response.status(), 204);
    assert!(response.headers().get("x-request-id").is_none());

    // /metrics is public: the preflight never reached record_metrics (the
    // innermost wrapper of every handler), so no series names its path.
    let scrape = Request::builder()
        .uri("/metrics")
        .body(Body::empty())
        .expect("request");
    let response = app.oneshot(scrape).await.expect("response");
    assert_eq!(response.status(), 200);
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let text = String::from_utf8(bytes.to_vec()).expect("utf8");
    assert!(!text.contains("/api/v1/detect"), "{text}");

    let logs = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
    let events: Vec<Value> = logs
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("json line"))
        .filter(|record| record["fields"]["event"] == "cors_preflight")
        .collect();
    assert_eq!(events.len(), 1, "{logs}");
    assert_eq!(events[0]["level"], "DEBUG");
    assert_eq!(events[0]["fields"]["route"], "/api/v1/detect");
    assert!(!events[0].to_string().contains(CONSOLE), "{}", events[0]);
}
