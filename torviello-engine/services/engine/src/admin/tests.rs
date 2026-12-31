// Copyright (c) 2026 Torviello.
//! T-REG-1 to 5: models added and deleted over the API of a running engine.
use axum::http::StatusCode;
use serde_json::json;

use super::test_support::{Engine, imported, linear};
use crate::runtime::test_support::LINEAR_BODY;

const BYTES: &[u8] = LINEAR_BODY.as_bytes();

fn swapped() -> Vec<u8> {
    LINEAR_BODY
        .replace("[[1.0,0.0],[0.0,1.0]]", "[[0.0,1.0],[1.0,0.0]]")
        .into_bytes()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_registered_model_survives_a_restart() {
    let engine = Engine::new("reg-restart");
    engine.offer("mine.bin", BYTES);
    let (status, body) = engine.register(imported("mine", BYTES, "mine.bin")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["model_id"], "mine");
    assert_eq!(body["data"]["locally_available"], true);
    assert_eq!(body["data"]["size_bytes"], BYTES.len());
    assert!(!engine.root().join("import/mine.bin").exists(), "moved");
    assert!(engine.root().join("user-models.toml").is_file());

    let engine = engine.restart();
    let (status, body) = engine.send("GET", "/models/mine", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["download_state"], "ready");
    let (status, body) = engine.load("mine").await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert!(engine.scores("mine")[0] > engine.scores("mine")[1]);
    engine.clean();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_id_with_another_descriptor_is_a_conflict() {
    let engine = Engine::new("reg-conflict");
    engine.offer("mine.bin", BYTES);
    let first = imported("mine", BYTES, "mine.bin");
    assert_eq!(engine.register(first.clone()).await.0, StatusCode::CREATED);
    assert_eq!(
        engine.register(first).await.0,
        StatusCode::CREATED,
        "identical"
    );
    assert_eq!(
        engine.register(linear("mine", BYTES)).await.0,
        StatusCode::CREATED
    );

    let (status, body) = engine.register(linear("mine", &swapped())).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "model.exists");
    let (status, body) = engine.register(linear("shipped", &swapped())).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(
        engine.register(linear("shipped", BYTES)).await.0,
        StatusCode::CREATED
    );
    let (_, list) = engine.send("GET", "/models", None).await;
    assert_eq!(list["data"].as_array().map(Vec::len), Some(2), "{list}");
    engine.clean();
}

/// The preparation is part of the descriptor: kept with the model, and another one conflicts.
#[tokio::test(flavor = "multi_thread")]
async fn a_model_keeps_the_resample_it_was_added_with() {
    let engine = Engine::new("reg-resample");
    engine.offer("mine.bin", BYTES);
    let mut asked = imported("mine", BYTES, "mine.bin");
    asked["resample"] = serde_json::json!("pillow");
    assert_eq!(engine.register(asked.clone()).await.0, StatusCode::CREATED);
    let saved = std::fs::read_to_string(engine.root().join("user-models.toml")).expect("saved");
    assert!(saved.contains("resample = \"pillow\""), "{saved}");
    assert_eq!(engine.register(asked.clone()).await.0, StatusCode::CREATED);
    asked.as_object_mut().expect("object").remove("resample");
    let (status, body) = engine.register(asked).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "model.exists");
    engine.clean();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_loaded_model_cannot_be_deleted() {
    let engine = Engine::new("reg-loaded");
    engine.offer("mine.bin", BYTES);
    engine.register(imported("mine", BYTES, "mine.bin")).await;
    assert_eq!(engine.load("mine").await.0, StatusCode::ACCEPTED);
    let (status, body) = engine.delete("mine").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "model.busy");
    assert!(engine.root().join("mine/asset.bin").is_file());
    assert_eq!(engine.unload("mine").await.0, StatusCode::ACCEPTED);
    assert_eq!(engine.delete("mine").await.0, StatusCode::NO_CONTENT);
    engine.clean();
}

#[tokio::test(flavor = "multi_thread")]
async fn deletion_removes_the_files_and_no_old_answer_returns() {
    let engine = Engine::new("reg-delete");
    engine.offer("mine.bin", BYTES);
    engine.register(imported("mine", BYTES, "mine.bin")).await;
    engine.load("mine").await;
    let before = engine.scores("mine");
    engine.unload("mine").await;
    assert_eq!(engine.delete("mine").await.0, StatusCode::NO_CONTENT);
    assert!(!engine.root().join("mine").exists());
    for (method, uri) in [("GET", "/models/mine"), ("POST", "/models/mine/load")] {
        let (status, body) = engine.send(method, uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri} {body}");
        assert_eq!(body["code"], "model.not_found");
    }
    let (status, body) = engine.send("GET", "/models/mine/status", None).await;
    assert_eq!(body["code"], "model.not_ready", "{status} {body}");
    assert_eq!(engine.delete("mine").await.0, StatusCode::NOT_FOUND);

    engine.offer("other.bin", &swapped());
    let (status, body) = engine
        .register(imported("mine", &swapped(), "other.bin"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(engine.load("mine").await.0, StatusCode::ACCEPTED);
    let after = engine.scores("mine");
    assert_eq!(after, [before[1], before[0]]);

    let engine = engine.restart();
    assert_eq!(engine.load("mine").await.0, StatusCode::ACCEPTED);
    assert_eq!(engine.scores("mine"), after);
    engine.clean();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_shipped_entry_stays_listed_as_not_downloaded() {
    let engine = Engine::new("reg-shipped");
    let seed = engine.root().join("seed.json");
    std::fs::write(&seed, BYTES).expect("seed");
    assert_eq!(
        engine.download("shipped", "seed.json").await.0,
        StatusCode::ACCEPTED
    );
    for _ in 0..200 {
        let (_, body) = engine.send("GET", "/models/shipped/status", None).await;
        if body["data"]["state"] == "ready" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    engine.load("shipped").await;
    assert_eq!(engine.delete("shipped").await.0, StatusCode::CONFLICT);
    engine.unload("shipped").await;
    assert_eq!(engine.delete("shipped").await.0, StatusCode::NO_CONTENT);
    assert!(!engine.root().join("shipped").exists());
    assert!(seed.is_file());
    let (status, body) = engine.send("GET", "/models/shipped", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["locally_available"], false);
    assert_eq!(body["data"]["download_state"], "absent");
    assert_eq!(body["data"]["load_state"], "unloaded");
    let (_, body) = engine.load("shipped").await;
    assert_eq!(body["code"], "model.not_ready");
    assert_eq!(
        engine.delete("shipped").await.0,
        StatusCode::NO_CONTENT,
        "again"
    );

    let engine = engine.restart();
    let (_, list) = engine.send("GET", "/models", None).await;
    assert_eq!(list["data"][0]["model_id"], "shipped");
    assert_eq!(list["data"][0]["locally_available"], false);
    engine.clean();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_without_a_file_has_no_source_address() {
    let engine = Engine::new("reg-nosource");
    let (status, body) = engine.register(linear("later", BYTES)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["locally_available"], false);
    assert_eq!(body["data"]["provenance"]["source_scheme"], "local");
    std::fs::write(engine.root().join("seed.json"), BYTES).expect("seed");
    let (status, body) = engine.download("later", "seed.json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "model.invalid_source");

    // A load that found no files does not mark the model once they are there.
    assert_eq!(engine.load("later").await.0, StatusCode::CONFLICT);

    // The same registration with a file then makes it ready.
    engine.offer("later.bin", BYTES);
    let (status, body) = engine.register(imported("later", BYTES, "later.bin")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["locally_available"], true);
    assert_eq!(body["data"]["load_state"], "unloaded", "{body}");
    assert_eq!(body["data"]["size_bytes"], BYTES.len());
    assert_eq!(json!(engine.load("later").await.0.as_u16()), 202);
    engine.clean();
}

#[tokio::test(flavor = "multi_thread")]
async fn registering_takes_over_leftovers_and_deletes_nothing() {
    let engine = Engine::new("reg-leftover");
    let folder = engine.root().join("mine");
    engine.offer("mine.bin", BYTES);
    engine.register(imported("mine", BYTES, "mine.bin")).await;
    // As after a crash before the user file was written: files without an entry.
    std::fs::remove_file(engine.root().join("user-models.toml")).expect("forget");
    std::fs::write(folder.join("notes.txt"), "someone's").expect("other file");
    let engine = engine.restart();
    let (status, body) = engine.register(linear("mine", &swapped())).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["locally_available"], false, "old files");
    assert!(folder.join("notes.txt").is_file());
    engine.clean();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_replaces_the_answer_of_a_failed_download() {
    let engine = Engine::new("reg-failed-job");
    std::fs::write(engine.root().join("bad.json"), b"not the model").expect("seed");
    let (status, body) = engine.download("shipped", "bad.json").await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let mut state = String::new();
    for _ in 0..200 {
        let (_, body) = engine.send("GET", "/models/shipped/status", None).await;
        body["data"]["state"]
            .as_str()
            .unwrap_or_default()
            .clone_into(&mut state);
        if state == "failed" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(state, "failed");

    engine.offer("s.bin", BYTES);
    let (status, body) = engine.register(imported("shipped", BYTES, "s.bin")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let (_, body) = engine.send("GET", "/models/shipped/status", None).await;
    assert_eq!(body["data"]["state"], "ready", "{body}");
    assert!(body["data"]["error_code"].is_null(), "{body}");
    engine.clean();
}

/// A real ONNX file, imported, used and deleted; a file that does not load
/// leaves nothing behind once it is deleted.
#[cfg(feature = "onnx")]
#[tokio::test(flavor = "multi_thread")]
async fn an_onnx_file_is_imported_loaded_and_deleted() {
    const MODEL: &[u8] = include_bytes!("../../tests/fixtures/tiny-detr.onnx");
    let engine = Engine::new("reg-onnx");
    for (id, bytes, loads) in [("detr", MODEL, 202), ("broken", BYTES, 503)] {
        engine.offer("model.onnx", bytes);
        let mut request = imported(id, bytes, "model.onnx");
        request["task"] = json!("detection");
        request["format"] = json!("onnx");
        request["detector_output"] = json!("detr");
        request["labels"] = json!(["cat", "dog"]);
        request["input_height"] = json!(32);
        request["input_width"] = json!(32);
        let (status, body) = engine.register(request).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let (status, body) = engine.load(id).await;
        assert_eq!(status.as_u16(), loads, "{body}");
        engine.unload(id).await;
        assert_eq!(engine.delete(id).await.0, StatusCode::NO_CONTENT);
        assert!(!engine.root().join(id).exists());
    }
    engine.clean();
}

#[test]
fn a_start_removes_the_staging_files_of_an_earlier_run() {
    let engine = Engine::new("start-sweep");
    let left = engine.root().join(".staging/left.part");
    std::fs::write(&left, b"half").expect("left");
    let Engine { dir, state, app } = engine;
    drop((app, state));
    let engine = Engine::open(dir);
    assert!(!left.exists());
    engine.clean();
}
