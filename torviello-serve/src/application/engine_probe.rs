// Copyright (c) 2026 Torviello.
//! The two questions Serve asks a running engine.

use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde_json::{Value, json};

use super::engine_process::Upstream;

/// The status the liveness check answered with, if it answered in `limit`.
pub(super) async fn health(client: &Client, port: u16, limit: Duration) -> Option<StatusCode> {
    let url = format!("http://127.0.0.1:{port}/health/live");
    let asked = client.get(url).timeout(limit).send().await;
    asked.ok().map(|answer| answer.status())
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
