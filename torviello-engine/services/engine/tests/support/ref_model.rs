// Copyright (c) 2026 Torviello.
//! A state with the reference linear classifier loaded: a real model slot with a
//! real reference count, without libtorch.
#![allow(dead_code)]

use std::fmt::Write as _;

use torviello_engine::api::{AppState, build_state};
use torviello_engine::model::sha256_hex;

pub const MODEL_ID: &str = "pool-reference";
const MODEL_BYTES: &[u8] = br#"{"kind":"linear-classifier","input_dim":2,"classes":["alpha","beta"],"weights":[[1.0,0.0],[0.0,1.0]],"bias":[0.0,0.0]}"#;

/// Build a state from `config` whose registry holds one loaded reference model.
pub async fn state_with_model(mut config: torviello_engine::config::Config) -> AppState {
    let root = std::env::temp_dir().join(format!("torviello-pool-{}", uuid::Uuid::new_v4()));
    let models = root.join("models");
    std::fs::create_dir_all(models.join("seed")).expect("seed dir");
    std::fs::write(
        models.join("seed").join(format!("{MODEL_ID}.json")),
        MODEL_BYTES,
    )
    .expect("seed asset");
    let mut registry = String::new();
    write!(
        registry,
        "[[models]]\nid = \"{MODEL_ID}\"\nversion = \"1.0.0\"\ntask = \"classification\"\nformat = \"torviello-tensor-v1\"\nsize_bytes = {}\ncontent_hash = \"{}\"\nsource_url = \"https://models.torviello.local/{MODEL_ID}.json\"\nlicense = \"Apache-2.0\"\n",
        MODEL_BYTES.len(),
        sha256_hex(MODEL_BYTES)
    )
    .expect("registry entry");
    let registry_path = root.join("registry.toml");
    std::fs::write(&registry_path, registry).expect("registry");
    config.model_registry = registry_path.to_string_lossy().into_owned();
    config.model_root = models.to_string_lossy().into_owned();
    let state = build_state(config).expect("state");
    let app = torviello_engine::api::router(&state);
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(format!("/models/{MODEL_ID}/download"))
        .header("content-type", "application/json")
        .body(axum::body::Body::from(format!(
            r#"{{"source":{{"scheme":"local","path":"seed/{MODEL_ID}.json"}}}}"#
        )))
        .expect("request");
    let response = tower::ServiceExt::oneshot(app.clone(), request)
        .await
        .expect("response");
    assert_eq!(response.status(), axum::http::StatusCode::ACCEPTED);
    for _ in 0..200 {
        if state.assets.ready_asset(MODEL_ID).is_ok() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let slot = state.models.load(MODEL_ID).await.expect("load");
    assert_eq!(slot.references, 0);
    state
}
