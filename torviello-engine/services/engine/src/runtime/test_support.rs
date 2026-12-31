// Copyright (c) 2026 Torviello.
//! Shared fixtures for the in-crate runtime tests: a real config, real asset
//! files under a scratch directory, and a scoped capture of tracing events.
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::api::classify::prep::Resample;
use crate::asset::{AssetStore, digest_file};
use crate::config::{Accelerators, AccessControl, AuthMode, Config};
use crate::model::{ModelRecord, ModelRegistry};
use crate::registration::SharedRegistry;
use crate::runtime::{DetectorOutput, ModelManager};

pub(crate) fn config() -> Config {
    Config {
        host: "127.0.0.1".to_owned(),
        port: 8000,
        auth_enabled: true,
        auth_mode: AuthMode::Local,
        oidc_issuer: String::new(),
        oidc_audience: String::new(),
        oidc_jwks_url: String::new(),
        oidc_clock_skew_seconds: 60,
        max_body_bytes: 1024,
        max_batch_size: 8,
        timeout_ms: 1000,
        retention_max_age_days: 7,
        max_queue_depth: 4,
        inference_permits: 4,
        inference_queue_wait_ms: 0,
        inference_prepare_slots: 0,
        inference_batch_max: 1,
        inference_batch_wait_us: 0,
        inference_batch_queue: 4,
        model_variant: crate::asset::variant::ModelVariant::Plain,
        inference_input_layout: crate::runtime::layout::InputLayout::Nchw,
        inference_intra_threads: 0,
        inference_adaptive_threads: false,
        freeze_at_load: false,
        digest_cache: true,
        inference_scaled_jpeg: false,
        inference_onnx_sessions: 0,
        model_registry: "registry.toml".to_owned(),
        database_url: "sqlite://data/engine.db".to_owned(),
        model_root: "models".to_owned(),
        max_model_bytes: 1_048_576,
        max_loaded_models: 4,
        download_concurrency: 2,
        download_timeout_ms: 1000,
        download_idle_timeout_ms: 0,
        model_source_allowlist: vec!["models.example".to_owned()],
        max_frame_bytes: 1024,
        shutdown_timeout_ms: 1000,
        max_size_bytes: 1024,
        rate_limit_per_minute: 60,
        decompression_max_expansion_bytes: 1024,
        tls_min_version: "1.3".to_owned(),
        cors_allowed_origin: "https://console.example".to_owned(),
        accelerator_fallback: "cpu".to_owned(),
        accelerators: Accelerators::default(),
        access_control: AccessControl::default(),
    }
}

/// A new empty directory, unique to this call.
pub(crate) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("torviello-rt-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

pub(crate) const LINEAR_BODY: &str = r#"{"kind":"linear-classifier","input_dim":2,"classes":["a","b"],"weights":[[1.0,0.0],[0.0,1.0]],"bias":[0.0,0.0]}"#;

pub(crate) fn record(id: &str, format: &str, task: &str, labels: &[&str]) -> ModelRecord {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "version": "1.0.0",
        "content_hash": format!("sha256:{}", "0".repeat(64)),
        "source_url": "https://models.example/m.bin",
        "task": task,
        "format": format,
        "labels": labels,
        "input_channels": 3,
        "input_height": 8,
        "input_width": 8,
    }))
    .expect("record")
}

/// Write `body` as the ready asset of `record` and return the store.
pub(crate) fn plant(store: &AssetStore, id: &str, body: &[u8]) {
    let staging = store.staging_path("plant").expect("staging path");
    std::fs::write(&staging, body).expect("write staging");
    let (digest, _) = digest_file(&staging).expect("digest");
    store.commit(&staging, id, &digest).expect("commit");
}

/// A manager over real assets: each `(record, body)` is registered and planted.
pub(crate) fn manager(
    models: Vec<(ModelRecord, Vec<u8>)>,
    tweak: impl FnOnce(&mut Config),
) -> (ModelManager, Arc<AssetStore>) {
    let dir = scratch("manager");
    let store = Arc::new(AssetStore::new(&dir.join("models"), 1_048_576).expect("store"));
    let mut records = Vec::new();
    for (record, body) in models {
        plant(&store, &record.id, &body);
        records.push(record);
    }
    let registry_path = dir.join("registry.toml");
    let text: String = records.iter().map(registry_entry).collect();
    std::fs::write(&registry_path, text).expect("registry file");
    let shipped = ModelRegistry::from_path(&registry_path).expect("registry");
    let registry = Arc::new(SharedRegistry::from(shipped));
    let mut config = config();
    tweak(&mut config);
    let manager = ModelManager::new(&config, Arc::clone(&store), registry).expect("manager");
    (manager, store)
}

fn registry_entry(record: &ModelRecord) -> String {
    let output = match record.detector_output {
        Some(DetectorOutput::Detr) => "detector_output = \"detr\"\n",
        _ => "",
    };
    let resample = match record.resample {
        Some(Resample::Pillow) => "resample = \"pillow\"\n",
        None => "",
    };
    let labels: Vec<String> = record
        .labels
        .iter()
        .map(|label| format!("{label:?}"))
        .collect();
    format!(
        "[[models]]\nid = {:?}\nversion = \"1.0.0\"\ncontent_hash = {:?}\nsource_url = {:?}\ntask = {:?}\nformat = {:?}\nlabels = [{}]\ninput_channels = {}\ninput_height = {}\ninput_width = {}\nsample_rate = {}\n{output}{resample}",
        record.id,
        record.content_hash,
        record.source_url,
        record.task,
        record.format,
        labels.join(","),
        record.input_channels,
        record.input_height,
        record.input_width,
        record.sample_rate,
    )
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut lines = self.0.lock().expect("lines");
        lines.extend(String::from_utf8_lossy(buf).lines().map(str::to_owned));
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Lines {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Run `work` with a debug-level JSON subscriber installed on this thread only
/// and return its result with every event it logged.
pub(crate) fn capture<R>(work: impl FnOnce() -> R) -> (R, Vec<serde_json::Value>) {
    // With one dispatcher alive, a test on another thread that reaches a callsite
    // first caches it as never wanted; a second dispatcher prevents that.
    static SECOND: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
    SECOND.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
    let lines = Lines::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(lines.clone())
        .finish();
    let result = tracing::subscriber::with_default(subscriber, work);
    std::io::Write::flush(&mut lines.clone()).expect("flush");
    let events = lines
        .0
        .lock()
        .expect("lines")
        .iter()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    (result, events)
}
