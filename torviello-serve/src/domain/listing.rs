// Copyright (c) 2026 Torviello.
//! What `/api/models` says of each model: the catalog, the person's own models,
//! and what the engine says of both.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use super::catalog::{Catalog, Entry};

/// The one state the page shows, from the engine's summary of a model.
#[must_use]
pub fn state(summary: &Value) -> &'static str {
    match summary["load_state"].as_str() {
        Some("ready") => return "loaded",
        Some("queued" | "loading" | "draining") => return "loading",
        Some("failed") => return "failed",
        _ => {}
    }
    if summary["locally_available"] == true {
        return "ready";
    }
    match summary["download_state"].as_str() {
        Some("queued" | "downloading" | "verifying" | "extracting") => "downloading",
        Some("failed") => "failed",
        _ => "absent",
    }
}

/// Why a model failed and what to do, as the page shows it.
fn reason(summary: &Value, job: Option<&Value>) -> &'static str {
    if summary["load_state"] == "failed" {
        return "The model could not be loaded. Download it again.";
    }
    match job.and_then(|job| job["error_code"].as_str()) {
        Some("model.digest_mismatch") => {
            "The file did not match the catalog, so nothing was installed. Download it again."
        }
        Some("model.storage_full") => "There is not enough disk space. Download it again.",
        Some("model.source_unreachable") => {
            "The download failed: no connection to the model's server. Check the internet \
             connection and download it again."
        }
        Some("model.source_timeout") => {
            "The download stopped: the model's server sent nothing for 30 seconds. Download it \
             again."
        }
        _ => "The download failed. Download it again.",
    }
}

/// What is known of one model at this moment.
struct Now {
    state: &'static str,
    downloaded_bytes: Option<u64>,
    error: Option<&'static str>,
    /// What a loaded model runs on, as the engine names it.
    runs_on: Option<String>,
}

fn now(summary: &Value, job: Option<&Value>, on_disk: impl Fn() -> bool) -> Now {
    let mut state = state(summary);
    // A download that ends while the engine puts its list together reads as
    // neither there nor under way. The disk says which it is.
    if state == "absent" && summary["download_state"] == "ready" && on_disk() {
        state = "ready";
    }
    let downloading = state == "downloading";
    Now {
        state,
        downloaded_bytes: job
            .filter(|_| downloading)
            .and_then(|job| job["bytes_transferred"].as_u64()),
        error: (state == "failed").then(|| reason(summary, job)),
        runs_on: summary["backend"]
            .as_str()
            .filter(|_| state == "loaded")
            .map(str::to_owned),
    }
}

fn catalog_model(entry: &Entry, now: &Now) -> Value {
    json!({
        "id": entry.id, "name": entry.name, "task": entry.task,
        "description": entry.description, "source": "catalog",
        "size_bytes": entry.files[0].size_bytes, "licence": entry.licence,
        "memory_bytes": entry.memory_bytes, "speed_ms": entry.speed_ms,
        "measured_on": entry.measured_on, "recommended": entry.recommended,
        "state": now.state, "downloaded_bytes": now.downloaded_bytes, "error": now.error,
        "runs_on": now.runs_on,
    })
}

fn user_model(summary: &Value, id: &str, now: &Now) -> Value {
    json!({
        "id": id, "name": summary["display_name"].as_str().unwrap_or(id),
        "task": summary["task"], "description": "", "source": "user",
        "size_bytes": summary["size_bytes"].as_u64().filter(|size| *size > 0),
        "licence": null, "memory_bytes": null, "speed_ms": null,
        "measured_on": null, "recommended": false,
        "state": now.state, "downloaded_bytes": now.downloaded_bytes, "error": now.error,
        "runs_on": now.runs_on,
    })
}

/// A person's model that was just kept: on disk and not loaded.
#[must_use]
pub fn added(id: &str, name: &str, detection: bool, size_bytes: u64) -> Value {
    let task = if detection {
        "detection"
    } else {
        "classification"
    };
    let summary = json!({"display_name": name, "task": task, "size_bytes": size_bytes});
    let now = Now {
        state: "ready",
        downloaded_bytes: None,
        error: None,
        runs_on: None,
    };
    user_model(&summary, id, &now)
}

/// The catalog's models in its order, then the person's. `summaries` is what
/// the engine lists and `jobs` its download status by id; `installed` says which
/// files are on disk, for the catalog models the engine does not speak of.
#[must_use]
pub fn models(
    catalog: &Catalog,
    summaries: &[Value],
    jobs: &BTreeMap<String, Value>,
    installed: impl Fn(&str) -> bool,
) -> Vec<Value> {
    let listed: HashMap<&str, &Value> = summaries
        .iter()
        .filter_map(|summary| Some((summary["model_id"].as_str()?, summary)))
        .collect();
    let mut all: Vec<Value> = catalog
        .models
        .iter()
        .map(|entry| {
            let id = entry.id.as_str();
            let unasked = json!({"locally_available": installed(id)});
            let summary = listed.get(id).copied().unwrap_or(&unasked);
            catalog_model(entry, &now(summary, jobs.get(id), || installed(id)))
        })
        .collect();
    all.extend(summaries.iter().filter_map(|summary| {
        let id = summary["model_id"].as_str()?;
        catalog
            .find(id)
            .is_none()
            .then(|| user_model(summary, id, &now(summary, jobs.get(id), || installed(id))))
    }));
    all
}
