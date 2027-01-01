// Copyright (c) 2026 Torviello.
//! A deletion against a load, a download or another registration at the same moment.
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;

use super::test_support::{Engine, config_in, imported, linear, send};
use crate::api::{build_state, router};
use crate::error::AppError;
use crate::runtime::LoadState;
use crate::runtime::test_support::LINEAR_BODY;

const BYTES: &[u8] = LINEAR_BODY.as_bytes();
const ROUNDS: usize = 200;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_load_that_meets_a_deletion_wins_or_finds_no_model() {
    let engine = Engine::new("race-load");
    let (mut loads, mut deletes) = (0, 0);
    for round in 0..ROUNDS {
        let id = format!("m{round}");
        engine.offer("m.bin", BYTES);
        let (status, body) = engine.register(imported(&id, BYTES, "m.bin")).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let load = || {
            let (models, loading) = (Arc::clone(&engine.state.models), id.clone());
            tokio::spawn(async move {
                // Let the deletion get ahead in some rounds.
                for _ in 0..round % 8 {
                    tokio::task::yield_now().await;
                }
                models.load(&loading).await
            })
        };
        let delete = || {
            let (app, uri) = (engine.app.clone(), format!("/api/v1/models/{id}"));
            tokio::spawn(async move { send(&app, "DELETE", &uri, None).await })
        };
        // The first two rounds fix the order, so each outcome happens on any
        // machine; the others race.
        let (load, answer) = match round {
            0 => {
                let first = load().await;
                (first, delete().await)
            }
            1 => {
                let first = delete().await;
                (load().await, first)
            }
            _ => {
                let (load, delete) = (load(), delete());
                (load.await, delete.await)
            }
        };
        let (load, (status, body)) = (load.expect("load"), answer.expect("delete"));
        if status == StatusCode::NO_CONTENT {
            deletes += 1;
            assert!(matches!(load, Err(AppError::ModelNotFound)), "{load:?}");
            assert!(!engine.root().join(&id).exists());
        } else {
            loads += 1;
            assert_eq!(status, StatusCode::CONFLICT, "{body}");
            assert_eq!(load.expect("loaded").state, LoadState::Ready);
            engine.state.models.unload(&id).await.expect("unload");
            assert_eq!(engine.delete(&id).await.0, StatusCode::NO_CONTENT);
        }
    }
    assert!(loads > 0 && deletes > 0, "both orders: {loads} {deletes}");
    engine.clean();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_deletion_waits_out_a_running_download_or_removes_what_it_left() {
    let engine = Engine::new("race-download");
    std::fs::write(engine.root().join("seed.json"), BYTES).expect("seed");
    let files = engine.root().join("shipped");
    let (mut refused, mut removed) = (0, 0);
    let concurrency = u32::try_from(engine.state.config.download_concurrency).expect("fits");
    for round in 0..ROUNDS {
        // Round 0 holds the job back, so it is unfinished at the deletion; round
        // 1 lets it end first. The others delete from at once to well after.
        let gate = match round {
            0 => Some(engine.state.acquisition.hold_jobs(concurrency).await),
            _ => None,
        };
        let (status, body) = engine.download("shipped", "seed.json").await;
        assert_eq!(status, StatusCode::ACCEPTED, "{body}");
        if round == 1 {
            assert!(wait_for_job(&engine).await);
        } else {
            tokio::time::sleep(Duration::from_millis(round as u64 % 8)).await;
        }
        let (status, body) = engine.delete("shipped").await;
        drop(gate);
        if status == StatusCode::CONFLICT {
            refused += 1;
            assert_eq!(body["code"], "model.download_in_progress");
            assert!(wait_for_job(&engine).await, "the download goes on");
            assert!(engine.state.assets.is_ready("shipped"));
            assert_eq!(engine.delete("shipped").await.0, StatusCode::NO_CONTENT);
        } else {
            removed += 1;
            assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        }
        // A job that outlived the deletion would put the files back.
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!files.exists(), "round {round}");
    }
    assert!(refused > 0 && removed > 0, "both: {refused} {removed}");
    engine.clean();
}

/// Whether a job is left and ended ready; a failed one is a broken download.
async fn wait_for_job(engine: &Engine) -> bool {
    for _ in 0..1_000 {
        match engine.state.acquisition.state("shipped").await {
            None => return false,
            Some(state) if state.is_terminal() => {
                assert_eq!(state.as_str(), "ready");
                return true;
            }
            Some(_) => tokio::time::sleep(Duration::from_millis(2)).await,
        }
    }
    panic!("the download did not end");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unfinished_download_refuses_deletion_and_import() {
    let engine = Engine::new("race-held");
    let mut config = config_in(&engine.dir);
    config.download_concurrency = 0;
    let state = build_state(config).expect("state");
    let app = router(&state);
    std::fs::write(engine.root().join("seed.json"), BYTES).expect("seed");
    let source = serde_json::json!({"source": {"scheme": "local", "path": "seed.json"}});
    let (status, _) = send(&app, "POST", "/models/shipped/download", Some(source)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, body) = send(&app, "DELETE", "/api/v1/models/shipped", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "model.download_in_progress");
    engine.offer("shipped.bin", BYTES);
    let request = imported("shipped", BYTES, "shipped.bin");
    let (status, body) = send(&app, "POST", "/api/v1/models", Some(request)).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(engine.root().join("import/shipped.bin").is_file());
    engine.clean();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn registrations_at_the_same_time_are_serialised() {
    let engine = Engine::new("race-register");
    let ids: Vec<String> = (0..16).map(|number| format!("m{number}")).collect();
    let mut requests = Vec::new();
    for id in &ids {
        requests.push(linear(id, BYTES));
        // Two descriptors compete for one id: one of them wins.
        requests.push(linear("contested", id.as_bytes()));
    }
    let tasks: Vec<_> = requests
        .into_iter()
        .map(|request| {
            let app = engine.app.clone();
            tokio::spawn(async move { send(&app, "POST", "/api/v1/models", Some(request)).await })
        })
        .collect();
    let mut answers = Vec::new();
    for task in tasks {
        answers.push(task.await.expect("register").0);
    }
    let count = |wanted| answers.iter().filter(|status| **status == wanted).count();
    assert_eq!(count(StatusCode::CREATED), 17, "{answers:?}");
    assert_eq!(count(StatusCode::CONFLICT), 15, "{answers:?}");
    let engine = engine.restart();
    let registry = engine.state.registry.snapshot();
    assert_eq!(registry.all().len(), 18);
    assert!(ids.iter().all(|id| registry.find(id).is_some()));
    engine.clean();
}

/// A caller that goes away leaves no model half way: not loading, not unloading.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_load_or_an_unload_whose_caller_left_still_ends() {
    let engine = Engine::new("race-abandoned");
    engine.offer("m.bin", BYTES);
    let (status, body) = engine.register(imported("m", BYTES, "m.bin")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let models = Arc::clone(&engine.state.models);
    let reaches = async |state| {
        for _ in 0..200 {
            if models.slot_state("m").expect("slot").state == state {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        false
    };
    let patience = Duration::from_millis(100);
    // The load waits behind a claim on the slot while its caller gives up.
    let claim = models.claim("m").expect("claim");
    let asked = send(&engine.app, "POST", "/models/m/load", None);
    assert!(tokio::time::timeout(patience, asked).await.is_err());
    drop(claim);
    assert!(reaches(LoadState::Ready).await, "loaded");
    // The unload waits for a request in flight.
    let guard = models.acquire("m").expect("in use");
    let asked = send(&engine.app, "POST", "/models/m/unload", None);
    assert!(tokio::time::timeout(patience, asked).await.is_err());
    drop(guard);
    assert!(reaches(LoadState::Unloaded).await, "unloaded");
    engine.clean();
}
