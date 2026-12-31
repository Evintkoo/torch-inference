// Copyright (c) 2026 Torviello.
//! What Serve answers about itself and its engine.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use serde_json::{Value, json};

use super::http::App;
use super::log::now_ms;
use super::memory;
use crate::domain::engine_log::Level;
use crate::domain::history::Task;
use crate::domain::listing;

pub(super) async fn status(State(app): State<Arc<App>>) -> Json<Value> {
    let engine = app.engine.status();
    Json(json!({
        "serve_version": env!("CARGO_PKG_VERSION"),
        "port": app.port,
        "serve_started_at": app.started_at,
        "engine": {
            "state": engine.state.name(),
            "version": engine.version,
            "device": engine.device,
            "memory_bytes": engine.memory_bytes,
            "started_at": engine.started_at,
            "reason": engine.reason,
        },
    }))
}

pub(super) async fn restart(State(app): State<Arc<App>>) -> StatusCode {
    app.engine.restart();
    StatusCode::ACCEPTED
}

/// The value of one query parameter. The values asked for here are numbers,
/// words and model ids, none of which a browser encodes.
fn value<'a>(query: Option<&'a str>, name: &str) -> Option<&'a str> {
    query?
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(key, value)| (key == name && !value.is_empty()).then_some(value))
}

fn number(query: Option<&str>, name: &str) -> Option<u64> {
    value(query, name)?.parse().ok()
}

pub(super) async fn activity(
    State(app): State<Arc<App>>,
    RawQuery(query): RawQuery,
) -> Json<Value> {
    let query = query.as_deref();
    let (now, minutes) = (now_ms(), number(query, "minutes").unwrap_or(60));
    let points: Vec<Value> = app
        .history
        .series(now, minutes, value(query, "model"))
        .into_iter()
        .map(|point| {
            json!({
                "at": point.at, "rps": point.rps, "p50_ms": point.p50_ms,
                "p99_ms": point.p99_ms, "errors": point.errors,
                "memory_bytes": point.memory_bytes, "queue": point.queue,
            })
        })
        .collect();
    let models: Vec<Value> = app
        .history
        .models(now, minutes)
        .into_iter()
        .map(|model| {
            json!({
                "id": model.id, "requests": model.requests, "errors": model.errors,
                "p50_ms": model.p50_ms, "p99_ms": model.p99_ms,
            })
        })
        .collect();
    Json(json!({"now": now, "points": points, "models": models}))
}

pub(super) async fn logs(State(app): State<Arc<App>>, RawQuery(query): RawQuery) -> Json<Value> {
    let query = query.as_deref();
    let level = value(query, "level")
        .and_then(Level::named)
        .unwrap_or(Level::Debug);
    let after = number(query, "after").unwrap_or(0);
    let (lines, next) = app.engine.lines(after, level, value(query, "model"));
    let lines: Vec<Value> = lines
        .into_iter()
        .map(|line| {
            json!({
                "seq": line.seq, "at": line.at, "level": line.level.name(),
                "event": line.event, "model": line.model, "text": line.text,
            })
        })
        .collect();
    Json(json!({"lines": lines, "next": next}))
}

pub(super) async fn requests(
    State(app): State<Arc<App>>,
    RawQuery(query): RawQuery,
) -> Json<Value> {
    let query = query.as_deref();
    let limit = number(query, "limit").map_or(200, |limit| usize::try_from(limit).unwrap_or(200));
    let (found, next) = app.history.requests(number(query, "after"), limit);
    let requests: Vec<Value> = found
        .into_iter()
        .map(|request| {
            let sample = request.sample;
            let task = match sample.route {
                Task::Classification => "classification",
                Task::Detection => "detection",
            };
            json!({
                "seq": request.seq, "at": sample.at, "request_id": sample.request_id,
                "model": sample.model, "task": task, "ms": sample.millis, "error": sample.error,
            })
        })
        .collect();
    Json(json!({"requests": requests, "next": next}))
}

/// The models the engine is downloading, or failed to; only these have more to
/// say than the list does.
fn needs_job(summary: &Value) -> Option<&str> {
    let state = listing::state(summary);
    (state == "downloading" || state == "failed").then(|| summary["model_id"].as_str())?
}

pub(super) async fn models(State(app): State<Arc<App>>) -> Json<Value> {
    let listed = app.engine.ask("/models").await;
    let summaries = listed
        .as_ref()
        .and_then(|listed| listed["data"].as_array())
        .map_or(&[][..], Vec::as_slice);
    let mut jobs = BTreeMap::new();
    for id in summaries.iter().filter_map(needs_job) {
        if let Some(job) = app.engine.ask(&format!("/models/{id}/status")).await {
            jobs.insert(id.to_owned(), job["data"].clone());
        }
    }
    let installed = |id: &str| {
        app.data
            .join("models")
            .join(id)
            .join("manifest.json")
            .is_file()
    };
    let models = listing::models(&app.catalog, summaries, &jobs, installed);
    let (computer, available) = memory::computer_bytes().await;
    Json(json!({
        "models": models,
        "disk_free_bytes": memory::disk_free_bytes(&app.data).await,
        "computer_memory_bytes": computer,
        "available_memory_bytes": available,
    }))
}
