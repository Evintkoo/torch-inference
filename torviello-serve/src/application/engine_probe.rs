// Copyright (c) 2026 Torviello.
//! The questions Serve asks a running engine.

use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde_json::{Value, json};

use super::engine_process::Upstream;

/// How long the page's own question may take.
const READ_LIMIT: Duration = Duration::from_secs(5);

/// The status the liveness check answered with, if it answered in `limit`.
pub(super) async fn health(client: &Client, port: u16, limit: Duration) -> Option<StatusCode> {
    let url = format!("http://127.0.0.1:{port}/health/live");
    let asked = client.get(url).timeout(limit).send().await;
    asked.ok().map(|answer| answer.status())
}

/// What the engine answers to `GET path`, if it answers with JSON.
pub(super) async fn read(client: &Client, upstream: &Upstream, path: &str) -> Option<Value> {
    let url = format!("http://127.0.0.1:{}{path}", upstream.port);
    let asked = client
        .get(url)
        .bearer_auth(&upstream.token)
        .timeout(READ_LIMIT)
        .send();
    let mut gone = upstream.gone.clone();
    let answer = tokio::select! {
        biased;
        // As a forwarded call: nothing goes to a port the engine no longer has.
        _ = gone.changed() => return None,
        answer = asked => answer.ok()?,
    };
    if !answer.status().is_success() {
        return None;
    }
    serde_json::from_slice(&answer.bytes().await.ok()?).ok()
}

/// The engine's version and the device it computes on.
pub(super) async fn describe(
    client: &Client,
    upstream: &Upstream,
    limit: Duration,
) -> (Option<String>, Option<String>) {
    let url = format!("http://127.0.0.1:{}/system", upstream.port);
    let asked = client
        .get(url)
        .bearer_auth(&upstream.token)
        .timeout(limit)
        .send()
        .await;
    let Ok(answer) = asked else {
        return (None, None);
    };
    let Ok(body) = answer.bytes().await else {
        return (None, None);
    };
    let system: Value = serde_json::from_slice(&body).unwrap_or(json!(null));
    let word = |name: &str| system[name].as_str().map(str::to_owned);
    (word("version"), word("device"))
}
