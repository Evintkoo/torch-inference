// Copyright (c) 2026 Torviello.

use serde_json::{Value, json};
use torviello_serve::domain::catalog::Catalog;
use torviello_serve::domain::listing::{models, state};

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
    let catalog = Catalog::parse("model = []").unwrap();
    let mut summary = summary.clone();
    summary["model_id"] = "own".into();
    let jobs = job.map(|job| ("own".to_owned(), job)).into_iter().collect();
    models(&catalog, &[summary], &jobs, |_| installed).remove(0)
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
        ("internal", "The download failed. Download it again."),
    ] {
        let model = shown(&failed, Some(json!({"error_code": code})), false);
        assert_eq!(model["error"], words, "{code}");
    }
    let unloadable = json!({"locally_available": true, "load_state": "failed"});
    let model = shown(&unloadable, None, true);
    assert_eq!(
        model["error"],
        "The model could not be loaded. Download it again."
    );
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
