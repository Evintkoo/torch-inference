// Copyright (c) 2026 Torviello.
//! T-LOG-04: a body refused at the configured limit logs one `body_limit_exceeded`
//! at info with the route and the limit, and nothing from the body. In its own
//! test binary so that no other test's events reach the capturing subscriber.
#[path = "../support/engine_config.rs"]
mod engine_config;

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::Request;
use serde_json::Value;
use torviello_engine::api::{build_state, router};
use tower::ServiceExt;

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

fn events(sink: &Sink) -> Vec<Value> {
    let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
    text.lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("json line"))
        .filter(|record| record["fields"]["event"] == "body_limit_exceeded")
        .collect()
}

#[tokio::test]
async fn an_oversized_body_logs_body_limit_exceeded_at_info_without_content() {
    let limit = 4_096;
    let mut config = engine_config::config();
    config.max_body_bytes = limit;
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
    let secret = "SECRET-BODY-CONTENT";
    let body = format!(
        r#"{{"note":"{}"}}"#,
        secret.repeat(limit / secret.len() + 1)
    );
    let request = Request::builder()
        .method("POST")
        .uri("/models/demo/download")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .expect("request");
    let response = app.oneshot(request).await.expect("response");
    assert_eq!(response.status(), 413);
    let found = events(&sink);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["level"], "INFO");
    let fields = &found[0]["fields"];
    assert_eq!(fields["route"], "/models/{modelId}/download");
    assert_eq!(fields["limit_bytes"], limit);
    assert_eq!(fields["reason"], "body");
    assert!(!found[0].to_string().contains("SECRET"), "{}", found[0]);
}
