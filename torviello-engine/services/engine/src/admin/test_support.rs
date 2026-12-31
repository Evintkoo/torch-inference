// Copyright (c) 2026 Torviello.
//! A real router over a scratch model root with one shipped entry.
use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::{AppState, build_state, router};
use crate::model::sha256_hex;
use crate::runtime::TensorInput;
use crate::runtime::test_support::{LINEAR_BODY, config, scratch};

pub(crate) struct Engine {
    pub dir: PathBuf,
    pub state: AppState,
    pub app: Router,
}

impl Engine {
    pub fn new(name: &str) -> Self {
        let dir = scratch(name);
        let shipped = format!(
            "[[models]]\nid = \"shipped\"\nversion = \"1.0.0\"\ncontent_hash = \"{}\"\n\
             source_url = \"https://models.example/s.bin\"\ntask = \"classification\"\n\
             format = \"torviello-tensor-v1\"\n",
            sha256_hex(LINEAR_BODY.as_bytes())
        );
        std::fs::write(dir.join("registry.toml"), shipped).expect("registry");
        Self::open(dir)
    }

    /// Start (again) over the files already in `dir`.
    pub fn open(dir: PathBuf) -> Self {
        let state = build_state(config_in(&dir)).expect("state");
        let app = router(&state);
        Self { dir, state, app }
    }

    pub fn restart(self) -> Self {
        Self::open(self.dir)
    }

    pub fn root(&self) -> PathBuf {
        self.state.assets.root().to_path_buf()
    }

    /// Put `bytes` in the import folder.
    pub fn offer(&self, name: &str, bytes: &[u8]) {
        let import = self.root().join("import");
        std::fs::create_dir_all(&import).expect("import dir");
        std::fs::write(import.join(name), bytes).expect("import file");
    }

    pub async fn send(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        send(&self.app, method, uri, body).await
    }

    pub async fn register(&self, body: Value) -> (StatusCode, Value) {
        self.send("POST", "/api/v1/models", Some(body)).await
    }

    pub async fn delete(&self, id: &str) -> (StatusCode, Value) {
        self.send("DELETE", &format!("/api/v1/models/{id}"), None)
            .await
    }

    pub async fn load(&self, id: &str) -> (StatusCode, Value) {
        self.send("POST", &format!("/models/{id}/load"), None).await
    }

    pub async fn unload(&self, id: &str) -> (StatusCode, Value) {
        self.send("POST", &format!("/models/{id}/unload"), None)
            .await
    }

    pub async fn download(&self, id: &str, path: &str) -> (StatusCode, Value) {
        let body = json!({"source": {"scheme": "local", "path": path}});
        self.send("POST", &format!("/models/{id}/download"), Some(body))
            .await
    }

    /// The scores a loaded two-input linear model gives for `[1, 0]`.
    pub fn scores(&self, id: &str) -> Vec<f32> {
        let guard = self.state.models.acquire(id).expect("loaded");
        let input = TensorInput::new(&[1.0, 0.0], &[1, 2]);
        guard.infer(input).expect("infer").data
    }

    pub fn clean(self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn config_in(dir: &Path) -> crate::config::Config {
    let mut config = config();
    config.auth_enabled = false;
    config.timeout_ms = 30_000;
    config.download_timeout_ms = 30_000;
    config.max_body_bytes = 65_536;
    config.rate_limit_per_minute = 1_000_000;
    config.model_registry = dir.join("registry.toml").display().to_string();
    config.model_root = dir.join("models").display().to_string();
    config
}

pub(crate) async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |value| Body::from(value.to_string())))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response.into_body().collect().await.expect("body");
    let value = serde_json::from_slice(&bytes.to_bytes()).unwrap_or(Value::Null);
    (status, value)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    sha256_hex(bytes).trim_start_matches("sha256:").to_owned()
}

/// A registration of a linear model whose bytes are `body`.
pub(crate) fn linear(id: &str, body: &[u8]) -> Value {
    json!({
        "model_id": id,
        "task": "classification",
        "format": "torviello-tensor-v1",
        "asset_digest": {"algorithm": "sha256", "value": hex(body)},
    })
}

/// [`linear`] with the file to import.
pub(crate) fn imported(id: &str, body: &[u8], file: &str) -> Value {
    let mut request = linear(id, body);
    request["import_file"] = json!(file);
    request
}
