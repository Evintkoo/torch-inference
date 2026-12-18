// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-CUST-4, T-LOG-7, T-LOG-8, F2: the engine serves the sibling asset file the
//! model manifest registers for `model_variant` (ticket 0065, C1, Task 1).
//! Real engine state, the bundled classifier copied into a scratch model root
//! under several variant names, real digests; the only fault is a manifest that
//! names the wrong digest. The global log subscriber is shared by every test in
//! this binary, so each test uses a variant name of its own.
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use serde_json::{Value, json};
use torviello_engine::AppError;
use torviello_engine::api::classify::prepared::{infer_prepared, prepare_images};
use torviello_engine::api::{AppState, build_state};
use torviello_engine::asset::variant::ModelVariant;
use torviello_engine::model::sha256_hex;

const MODEL: &str = "engine-demo-torchscript";

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl Lines {
    fn install() -> &'static Self {
        static LINES: std::sync::OnceLock<Lines> = std::sync::OnceLock::new();
        LINES.get_or_init(|| {
            let lines = Lines::default();
            tracing::subscriber::set_global_default(
                tracing_subscriber::fmt()
                    .json()
                    .with_max_level(tracing::Level::DEBUG)
                    .with_writer(lines.clone())
                    .finish(),
            )
            .expect("one global subscriber per test binary");
            lines
        })
    }

    fn events(&self, name: &str, field: &str, value: &str) -> Vec<Value> {
        let lines = self.0.lock().expect("lines");
        lines
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|record| record["fields"]["event"] == name && record["fields"][field] == value)
            .collect()
    }
}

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

/// A scratch model root holding the bundled classifier and one sibling file per
/// `(variant, digest)`; `None` registers the real digest of the file.
fn model_root(tag: &str, variants: &[(&str, Option<&str>)]) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("torviello-variants-{tag}-{}", std::process::id()));
    let directory = root.join(MODEL);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&directory).expect("scratch");
    let source = Path::new("../../models").join(MODEL);
    let asset = std::fs::read(source.join("asset.bin")).expect("asset");
    std::fs::write(directory.join("asset.bin"), &asset).expect("plain");
    let mut manifest: Value =
        serde_json::from_slice(&std::fs::read(source.join("manifest.json")).expect("manifest"))
            .expect("json");
    let mut entries = serde_json::Map::new();
    for (variant, digest) in variants {
        let file = format!("asset.{variant}.bin");
        std::fs::write(directory.join(&file), &asset).expect("variant");
        let digest = digest.map_or_else(|| sha256_hex(&asset), str::to_owned);
        entries.insert(
            (*variant).to_owned(),
            json!({"file": file, "digest": digest, "size_bytes": asset.len()}),
        );
    }
    manifest["variants"] = Value::Object(entries);
    std::fs::write(directory.join("manifest.json"), manifest.to_string()).expect("manifest");
    root
}

async fn load(root: &Path, variant: ModelVariant) -> (AppState, Result<(), AppError>) {
    Lines::install();
    let mut config = engine_config::config();
    config.model_root = root.display().to_string();
    config.model_variant = variant;
    let state = build_state(config).expect("state");
    let loaded = state.models.load(MODEL).await.map(|_| ());
    (state, loaded)
}

fn classify(state: &AppState) -> Vec<Vec<f32>> {
    let guard = state.models.acquire(MODEL).expect("guard");
    assert_eq!(
        fixtures::decoded_corpus().len(),
        5,
        "the shared fixture set"
    );
    let images = vec![
        Bytes::from(fixtures::png(40, 30)),
        Bytes::from(fixtures::jpeg(50, 50)),
        Bytes::from(fixtures::gray_png(20, 20)),
        Bytes::from(fixtures::rgba_png(21, 19)),
    ];
    let prepared = prepare_images(&guard, &images).expect("prepare");
    infer_prepared(&guard, &prepared, 5)
        .expect("infer")
        .into_iter()
        .map(|row| row.predictions.iter().map(|p| p.score).collect())
        .collect()
}

#[tokio::test]
async fn t_log_7_a_selected_variant_is_logged_once_with_model_id_variant_and_digest_prefix() {
    let root = model_root("selected", &[("frozen", None)]);
    let (state, loaded) = load(&root, ModelVariant::Frozen).await;
    loaded.expect("a registered variant loads");
    let (plain_state, plain) = load(&root, ModelVariant::Plain).await;
    plain.expect("plain loads");
    assert_eq!(
        classify(&state),
        classify(&plain_state),
        "same bytes, same outputs"
    );
    let events = Lines::install().events("asset_variant_selected", "variant", "frozen");
    assert_eq!(events.len(), 1, "{events:?}");
    let fields = &events[0]["fields"];
    assert_eq!(events[0]["level"], "INFO");
    assert_eq!(fields["model_id"], MODEL);
    let digest = sha256_hex(&std::fs::read(root.join(MODEL).join("asset.frozen.bin")).expect("f"));
    let hex = digest.strip_prefix("sha256:").expect("prefix");
    assert_eq!(fields["digest"], hex[..12]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn t_cust_4_a_variant_whose_digest_differs_from_the_manifest_is_refused() {
    let root = model_root("mismatch", &[("fused", Some(&sha256_hex(b"another file")))]);
    let (state, loaded) = load(&root, ModelVariant::Fused).await;
    assert!(
        matches!(loaded, Err(AppError::DigestMismatch)),
        "{loaded:?}"
    );
    assert!(state.models.acquire(MODEL).is_err(), "nothing is served");
    let lines = Lines::install();
    let mismatch = lines.events("asset_digest_mismatch", "variant", "fused");
    assert_eq!(mismatch.len(), 1, "{mismatch:?}");
    assert_eq!(mismatch[0]["level"], "WARN");
    assert_eq!(mismatch[0]["fields"]["model_id"], MODEL);
    assert_eq!(
        lines.events("asset_variant_selected", "variant", "fused"),
        [] as [serde_json::Value; 0]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_model_without_the_configured_variant_serves_plain_and_says_so() {
    let root = model_root("fallback", &[("frozen", None)]);
    let (state, loaded) = load(&root, ModelVariant::ChannelsLast).await;
    loaded.expect("plain loads");
    assert_eq!(classify(&state).len(), 4);
    let events = Lines::install().events("asset_variant_selected", "requested", "channels_last");
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["fields"]["variant"], "plain");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_default_variant_logs_no_selection_event() {
    let root = model_root("off", &[("frozen", None)]);
    let (_state, loaded) = load(&root, ModelVariant::Plain).await;
    loaded.expect("plain loads");
    let events = Lines::install().events("asset_variant_selected", "requested", "plain");
    assert!(events.is_empty(), "flag off logs nothing new: {events:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_unknown_variant_exits_2_with_a_config_rejection() {
    let config = std::fs::canonicalize("../../config/default.toml").expect("config");
    let dir = std::env::temp_dir().join(format!("torviello-variant-exit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    let output = Command::new(env!("CARGO_BIN_EXE_torviello-engine"))
        .env("TORCH_CONFIG", config)
        .env("TORCH_MODEL_ROOT", &dir)
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/engine.db", dir.display()),
        )
        .env("TORCH_PORT", "0")
        .env("TORCH_MODEL_VARIANT", "turbo")
        .env("TORCH_AUTH_JWT_SECRET", "0123456789abcdef0123456789abcdef")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"event\":\"config_rejected\""));
}
