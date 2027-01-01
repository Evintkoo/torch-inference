// Copyright (c) 2026 Torviello.

use serde_json::{Value, json};
use torviello_serve::domain::catalog::Catalog;
use torviello_serve::domain::listing::{models, state};
use torviello_serve::domain::outcomes::Outcomes;

#[test]
fn what_the_engine_says_becomes_one_state() {
    let cases = [
        (false, "absent", "unloaded", "absent"),
        (false, "queued", "unloaded", "downloading"),
        (false, "downloading", "unloaded", "downloading"),
        (false, "verifying", "unloaded", "downloading"),
        (false, "extracting", "unloaded", "downloading"),
        (false, "failed", "unloaded", "failed"),
        (false, "cancelled", "unloaded", "absent"),
        // A job that ended well, and files that were deleted since.
        (false, "ready", "unloaded", "absent"),
        (true, "ready", "unloaded", "ready"),
        (true, "ready", "queued", "loading"),
        (true, "ready", "loading", "loading"),
        (true, "ready", "ready", "loaded"),
        (true, "ready", "draining", "loading"),
        (true, "ready", "failed", "failed"),
    ];
    for (there, download, load, shown) in cases {
        let summary =
            json!({"locally_available": there, "download_state": download, "load_state": load});
        assert_eq!(state(&summary), shown, "{summary}");
    }
}

fn shown(summary: &Value, job: Option<Value>, installed: bool) -> Value {
    seen(summary, job, installed, &Outcomes::default())
}

fn seen(summary: &Value, job: Option<Value>, installed: bool, outcomes: &Outcomes) -> Value {
    let catalog = Catalog::parse("model = []").unwrap();
    let mut summary = summary.clone();
    summary["model_id"] = "own".into();
    let jobs = job.map(|job| ("own".to_owned(), job)).into_iter().collect();
    models(&catalog, &[summary], &jobs, outcomes, |_| installed).remove(0)
}

#[test]
fn a_download_that_just_ended_is_not_shown_as_absent() {
    let ended =
        json!({"locally_available": false, "download_state": "ready", "load_state": "unloaded"});
    assert_eq!(shown(&ended, None, true)["state"], "ready");
    assert_eq!(shown(&ended, None, false)["state"], "absent");
}

#[test]
fn a_failure_says_what_went_wrong() {
    let failed = json!({"download_state": "failed", "load_state": "unloaded"});
    for (code, words) in [
        (
            "model.digest_mismatch",
            "The file did not match the catalog, so nothing was installed. Download it again.",
        ),
        (
            "model.storage_full",
            "There is not enough disk space. Download it again.",
        ),
        (
            "model.source_unreachable",
            "The download failed: no connection to the model's server. Check the internet \
             connection and download it again.",
        ),
        (
            "model.source_unavailable",
            "The download failed. Download it again.",
        ),
        (
            "model.source_timeout",
            "The download stopped: the model's server sent nothing for 30 seconds. Download it \
             again.",
        ),
        (
            "timeout",
            "The download took longer than an hour and was stopped. Download it again.",
        ),
        (
            "model.interrupted",
            "The download stopped because the engine ended. Download it again.",
        ),
        ("internal", "The download failed. Download it again."),
    ] {
        let model = shown(&failed, Some(json!({"error_code": code})), false);
        assert_eq!(model["error"], words, "{code}");
    }
}

/// Downloading again does not mend a model that could not be loaded: a person's
/// own has nothing to download, and a limit is not the file's fault.
#[test]
fn a_model_that_could_not_be_loaded_says_why() {
    let unloadable = json!({"locally_available": true, "load_state": "failed"});
    for (code, words) in [
        (
            "model.capacity_exceeded",
            "The model was not loaded: as many models as the limit allows are loaded already. \
             Unload one, then load it.",
        ),
        (
            "model.backend_unavailable",
            "The engine could not run this model.",
        ),
        (
            "model.digest_mismatch",
            "The model was not loaded: its file has changed since it was saved.",
        ),
        (
            "model.not_ready",
            "The model was not loaded: its file is missing or not whole.",
        ),
        (
            "model.too_large",
            "The model was not loaded: its file is larger than the engine takes.",
        ),
        ("internal", "The model could not be loaded."),
    ] {
        let mut outcomes = Outcomes::default();
        outcomes.load_failed("own", code);
        let model = seen(&unloadable, None, true, &outcomes);
        assert_eq!(model["error"], words, "{code}");
    }
    // The engine's line about it has not been read yet.
    let model = shown(&unloadable, None, true);
    assert_eq!(model["error"], "The model could not be loaded.");
}

#[test]
fn a_model_says_what_it_runs_on_only_while_it_is_loaded() {
    let loaded = json!({"locally_available": true, "load_state": "ready", "backend": "coreml"});
    assert_eq!(shown(&loaded, None, true)["runs_on"], "coreml");
    for other in [
        json!({"locally_available": true, "load_state": "unloaded"}),
        json!({"locally_available": true, "load_state": "ready"}),
    ] {
        assert_eq!(shown(&other, None, true).get("runs_on"), Some(&Value::Null));
    }
}

/// What the page offers depends on it: a download that failed is downloaded
/// again, a load that failed is tried again, a damaged file is replaced.
#[test]
fn a_failed_model_says_what_kind_of_failure_it_is() {
    let download = json!({"download_state": "failed", "load_state": "unloaded"});
    assert_eq!(shown(&download, None, false)["failure"], "download");
    let load = json!({"locally_available": true, "load_state": "failed"});
    // Also while the engine's word about it has not been read.
    assert_eq!(shown(&load, None, true)["failure"], "load");
    for (code, kind) in [
        ("model.capacity_exceeded", "load"),
        ("model.backend_unavailable", "load"),
        ("model.too_large", "load"),
        ("model.digest_mismatch", "file"),
        ("model.not_ready", "file"),
    ] {
        let mut outcomes = Outcomes::default();
        outcomes.load_failed("own", code);
        assert_eq!(
            seen(&load, None, true, &outcomes)["failure"],
            kind,
            "{code}"
        );
    }
    let mut outcomes = Outcomes::default();
    outcomes.download_started("own", std::path::Path::new("models"));
    outcomes.engine_gone(|_, _| false);
    let absent = json!({"locally_available": false, "load_state": "unloaded"});
    assert_eq!(seen(&absent, None, false, &outcomes)["failure"], "download");
    assert_eq!(shown(&absent, None, false)["failure"], Value::Null);
}
