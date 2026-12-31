// Copyright (c) 2026 Torviello.
//! What the real engine does with the registry Serve writes from a catalog: it
//! takes every address and the hosts a download is sent on to, and it installs
//! nothing that does not have the catalog's sha256.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use torviello_serve::application::engine_process::{EngineProcess, Phase, Settings, Upstream};
use torviello_serve::domain::catalog::Catalog;
use torviello_serve::domain::health::HealthRule;
use torviello_serve::domain::history::History;
use torviello_serve::infrastructure::log::Log;

#[cfg(unix)]
use crate::fixtures::dead_end;
use crate::fixtures::passed_catalog;
use crate::support::{PATIENCE, TINY, TINY_SHA256, engine_program, folder, kept};

struct Running {
    engine: EngineProcess,
    upstream: Upstream,
    client: reqwest::Client,
}

impl Running {
    async fn start(data: &Path, program: PathBuf, registry: String) -> Self {
        std::fs::create_dir_all(data).unwrap();
        let engine = EngineProcess::start(Settings {
            program,
            data: data.to_path_buf(),
            kept: kept(data),
            debug: false,
            start_limit: PATIENCE,
            health: HealthRule::default(),
            registry,
            log: Arc::new(Log::open(data, 1_000_000, false).unwrap()),
            history: Arc::new(History::default()),
        })
        .unwrap();
        let asked = Instant::now();
        while engine.status().state != Phase::Running {
            assert!(asked.elapsed() < PATIENCE, "{:?}", engine.status());
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let upstream = engine.upstream().unwrap();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        Self {
            engine,
            upstream,
            client,
        }
    }

    /// Asks the engine to download `id` and gives its answer's status.
    async fn download(&self, id: &str, body: String) -> u16 {
        let url = format!(
            "http://127.0.0.1:{}/models/{id}/download",
            self.upstream.port
        );
        let asked = self
            .client
            .post(url)
            .bearer_auth(&self.upstream.token)
            .header("content-type", "application/json")
            .body(body);
        asked.send().await.unwrap().status().as_u16()
    }

    /// The job, once it has ended.
    async fn ended(&self, id: &str) -> Value {
        let asked = Instant::now();
        loop {
            let job = self.engine.ask(&format!("/models/{id}/status")).await;
            let job = job.map_or(Value::Null, |job| job["data"].clone());
            if job["state"] == "ready" || job["state"] == "failed" {
                return job;
            }
            assert!(asked.elapsed() < PATIENCE, "{job}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

/// The engine with its way out shut, so that no test downloads anything.
#[cfg(unix)]
#[tokio::test]
async fn the_engine_takes_every_address_of_the_catalog() {
    let (root, data) = folder();
    let (way_out, heard) = dead_end();
    let script = format!(
        "unset NO_PROXY no_proxy ALL_PROXY all_proxy\n\
         HTTPS_PROXY=http://127.0.0.1:{way_out} exec '{}' \"$@\"",
        engine_program().display()
    );
    let program = crate::support::program(root.path(), &script);
    let (_, text) = passed_catalog(root.path());
    let catalog = Catalog::parse(&text).unwrap();
    let running = Running::start(&data, program, catalog.engine_registry()).await;
    for entry in &catalog.models {
        let body = catalog.download(&entry.id).unwrap();
        assert_eq!(running.download(&entry.id, body).await, 202, "{}", entry.id);
        running.ended(&entry.id).await;
    }
    let id = &catalog.models[0].id;
    let from = |host: &str| {
        json!({"source": {"scheme": "https", "url": format!("https://{host}/a")}}).to_string()
    };
    // Where huggingface.co sends a download on to.
    for host in [
        "cdn-lfs.huggingface.co",
        "cas-bridge.xethub.hf.co",
        "us.aws.cdn.hf.co",
    ] {
        assert_eq!(running.download(id, from(host)).await, 202, "{host}");
        running.ended(id).await;
    }
    let status = running.download(id, from("example.com")).await;
    assert!((400..500).contains(&status), "{status}");
    running.engine.stop().await;
    let heard = heard.lock().unwrap();
    assert!(!heard.is_empty());
    assert!(
        !heard.iter().any(|line| line.contains("example.com")),
        "{heard:?}"
    );
}

/// F4 as far as it goes without the network: the file comes from the model
/// folder, the engine's other source, and the registry is Serve's.
#[tokio::test]
async fn a_file_with_another_sha256_is_not_installed() {
    let (root, data) = folder();
    let (_, text) = passed_catalog(root.path());
    let catalog = Catalog::parse(&text).unwrap();
    let (right, wrong) = (&catalog.models[0], &catalog.models[1]);
    let changed = format!("0{}", &TINY_SHA256[1..]);
    let text = text
        .replace(&right.files[0].sha256, TINY_SHA256)
        .replace(&wrong.files[0].sha256, &changed);
    let registry = Catalog::parse(&text).unwrap().engine_registry();
    std::fs::create_dir_all(data.join("models")).unwrap();
    std::fs::write(data.join("models/incoming.onnx"), TINY).unwrap();
    let running = Running::start(&data, engine_program(), registry).await;
    let local = || json!({"source": {"scheme": "local", "path": "incoming.onnx"}}).to_string();
    for (id, state, installed) in [(&wrong.id, "failed", false), (&right.id, "ready", true)] {
        assert_eq!(running.download(id, local()).await, 202);
        let job = running.ended(id).await;
        assert_eq!(job["state"], state, "{job}");
        let file = data.join("models").join(id).join("asset.bin");
        assert_eq!(file.is_file(), installed, "{id}");
        if !installed {
            assert_eq!(job["error_code"], "model.digest_mismatch", "{job}");
        }
    }
    running.engine.stop().await;
}
