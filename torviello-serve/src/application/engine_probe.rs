// Copyright (c) 2026 Torviello.
//! The questions Serve asks a running engine.

use std::time::{Duration, Instant};

use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use tokio::time::sleep;

use super::engine_process::Upstream;
use crate::domain::health::PROBE_LIMIT;
use crate::domain::version;

/// The version of the engine that was built with this program.
const ENGINE_VERSION: &str = env!("TORVIELLO_ENGINE_VERSION");
const TOO_OLD: &str = concat!(
    "The engine is older than version ",
    env!("TORVIELLO_ENGINE_VERSION"),
    ", which this Serve needs. Download Torviello Serve again."
);
const NO_VERSION: &str =
    "The engine does not say which version it is. Download Torviello Serve again.";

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

/// The engine's version and the device it computes on; `None` when it did not
/// answer.
pub(super) async fn describe(
    client: &Client,
    upstream: &Upstream,
    limit: Duration,
) -> Option<(Option<String>, Option<String>)> {
    let url = format!("http://127.0.0.1:{}/system", upstream.port);
    let asked = client
        .get(url)
        .bearer_auth(&upstream.token)
        .timeout(limit)
        .send()
        .await;
    let answer = asked.ok().filter(|answer| answer.status().is_success())?;
    let body = answer.bytes().await.ok()?;
    let system: Value = serde_json::from_slice(&body).unwrap_or(json!(null));
    let word = |name: &str| system[name].as_str().map(str::to_owned);
    Some((word("version"), word("device")))
}

/// [`describe`] for an engine that has just started. A late answer is waited
/// for and a refused one asked again, for as long as a start may take; `None`
/// when none could be read in that time, which says nothing about its age.
pub(super) async fn describe_at_start(
    client: &Client,
    upstream: &Upstream,
    begun: Instant,
    start_limit: Duration,
) -> Option<(Option<String>, Option<String>)> {
    loop {
        let left = start_limit.saturating_sub(begun.elapsed()).max(PROBE_LIMIT);
        if let Some(found) = describe(client, upstream, left).await {
            return Some(found);
        }
        if begun.elapsed() > start_limit {
            return None;
        }
        sleep(Duration::from_millis(200)).await;
    }
}

/// Why an engine of this version is not used: the log's word and the reason a
/// person reads.
pub(super) fn refusal(found: Option<&str>) -> Option<(&'static str, &'static str)> {
    match found {
        None => Some(("no_version", NO_VERSION)),
        Some(found) if version::older(found, ENGINE_VERSION) => Some(("too_old", TOO_OLD)),
        Some(_) => None,
    }
}
