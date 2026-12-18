// Copyright (c) 2026 Torviello.
//! Restart recovery against the real engine process (no mocks): state written
//! by one process is read by the next, in-flight work is failed honestly, and a
//! broken database stops startup.
#![cfg(feature = "persistence")]

#[path = "../support/process.rs"]
mod process;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};
use torviello_engine::model::sha256_hex;
use torviello_engine::persistence::{AuditStore, JobRecord};

const SECRET: &str = "restart-test-secret-0123456789-abcdefghij";
const MODEL_ID: &str = "restart-demo";
const BODY: &[u8] = br#"{"kind":"linear-classifier","input_dim":2,"classes":["a","b"],"weights":[[1.0,0.0],[0.0,1.0]],"bias":[0.0,0.0]}"#;

struct Workspace {
    root: PathBuf,
    port: u16,
}

struct Engine(Child);

impl Drop for Engine {
    fn drop(&mut self) {
        process::stop(&mut self.0);
    }
}

impl Workspace {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("torviello-restart-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("models/source")).expect("dirs");
        std::fs::write(root.join("models/source/demo.bin"), BODY).expect("source");
        std::fs::write(
            root.join("registry.toml"),
            format!(
                "[[models]]\nid = \"{MODEL_ID}\"\nversion = \"1.0.0\"\ncontent_hash = \"{}\"\n\
                 source_url = \"https://models.example/demo.bin\"\nformat = \"torviello-tensor-v1\"\n\
                 task = \"classification\"\nsize_bytes = {}\n",
                sha256_hex(BODY),
                BODY.len()
            ),
        )
        .expect("registry");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
        let port = listener.local_addr().expect("addr").port();
        Self { root, port }
    }

    fn database_url(&self) -> String {
        format!("sqlite://{}/engine.db", self.root.display())
    }

    fn spawn(&self) -> Engine {
        self.spawn_with(&[], Stdio::null())
    }

    fn spawn_with(&self, extra_env: &[(&str, &str)], stdout: Stdio) -> Engine {
        let child = Command::new(env!("CARGO_BIN_EXE_torviello-engine"))
            .envs(extra_env.iter().copied())
            .env("TORCH_PORT", self.port.to_string())
            .env("TORCH_AUTH_JWT_SECRET", SECRET)
            .env("TORCH_MODEL_ROOT", self.root.join("models"))
            .env("TORCH_MODEL_REGISTRY", self.root.join("registry.toml"))
            .env("TORCH_DATABASE_URL", self.database_url())
            .stdout(stdout)
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn engine");
        Engine(child)
    }

    fn token() -> String {
        let claims = json!({"sub": "restart-test", "roles": ["operator", "inference"], "exp": 4_102_444_800_u64});
        jsonwebtoken::encode(
            &jsonwebtoken::Header::default(),
            &claims,
            &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
        )
        .expect("token")
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    async fn wait_alive(&self) {
        for _ in 0..100 {
            if reqwest::get(self.url("/health/live")).await.is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("engine did not start");
    }

    async fn status(&self) -> Value {
        let text = reqwest::Client::new()
            .get(self.url(&format!("/models/{MODEL_ID}/status")))
            .bearer_auth(Self::token())
            .send()
            .await
            .expect("status")
            .text()
            .await
            .expect("body");
        serde_json::from_str(&text).expect("json")
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(Path::new(&self.root));
    }
}

#[tokio::test]
async fn a_finished_download_is_still_reported_after_the_process_is_killed() {
    let work = Workspace::new("finished");
    let mut engine = work.spawn();
    work.wait_alive().await;
    let reply = reqwest::Client::new()
        .post(work.url(&format!("/models/{MODEL_ID}/download")))
        .header("content-type", "application/json")
        .bearer_auth(Workspace::token())
        .body(json!({"source": {"scheme": "local", "path": "source/demo.bin"}}).to_string())
        .send()
        .await
        .expect("download")
        .text()
        .await
        .expect("body");
    let started: Value = serde_json::from_str(&reply).expect("json");
    let task_id = started["data"]["task_id"]
        .as_str()
        .expect("task id")
        .to_owned();
    let mut state = Value::Null;
    for _ in 0..100 {
        state = work.status().await;
        if state["data"]["state"] == "ready" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(state["data"]["state"], "ready", "{state}");

    engine.0.kill().expect("kill -9");
    engine.0.wait().expect("reaped");
    let _second = work.spawn();
    work.wait_alive().await;
    let after = work.status().await;
    assert_eq!(after["data"]["state"], "ready", "{after}");
    assert_eq!(
        after["data"]["task_id"], task_id,
        "the persisted job, not a synthetic installed record"
    );
}

#[tokio::test]
async fn a_job_in_flight_at_the_crash_is_reported_failed_as_interrupted() {
    let work = Workspace::new("inflight");
    let store = AuditStore::new(work.database_url(), 7);
    store.initialize().await.expect("seed store");
    store
        .save_job(&JobRecord {
            task_id: "crashed-task".to_owned(),
            model_id: MODEL_ID.to_owned(),
            state: "downloading".to_owned(),
            bytes_transferred: 5,
            bytes_total: 100,
            error_code: None,
            started_at: "2026-11-13T00:00:00Z".to_owned(),
            finished_at: None,
        })
        .await
        .expect("seed job");
    drop(store);
    let _engine = work.spawn();
    work.wait_alive().await;
    let state = work.status().await;
    assert_eq!(state["data"]["state"], "failed", "{state}");
    assert_eq!(state["data"]["error_code"], "model.interrupted");
    assert_eq!(state["data"]["task_id"], "crashed-task");
}

#[tokio::test]
async fn a_corrupt_database_stops_startup_instead_of_serving() {
    let work = Workspace::new("corrupt");
    std::fs::write(work.root.join("engine.db"), b"definitely not sqlite").expect("corrupt");
    let mut engine = work.spawn();
    let mut exit = None;
    for _ in 0..100 {
        if let Some(status) = engine.0.try_wait().expect("wait") {
            exit = Some(status);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let exit = exit.expect("engine must exit on a corrupt database");
    assert!(!exit.success());
    assert!(reqwest::get(work.url("/health/live")).await.is_err());
}

/// Run the engine until it exits on its own; its exit status and stdout log.
async fn exits_with(
    work: &Workspace,
    extra_env: &[(&str, &str)],
) -> (std::process::ExitStatus, String) {
    let mut engine = work.spawn_with(extra_env, Stdio::piped());
    for _ in 0..600 {
        if let Some(status) = engine.0.try_wait().expect("wait") {
            let mut log = String::new();
            std::io::Read::read_to_string(&mut engine.0.stdout.take().expect("stdout"), &mut log)
                .expect("log");
            return (status, log);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine did not exit for {extra_env:?}");
}

#[tokio::test]
async fn a_configuration_the_engine_refuses_exits_2_and_logs_config_rejected() {
    let work = Workspace::new("rejected");
    let missing = work.root.join("absent.toml");
    let missing = missing.to_str().expect("utf8");
    for env in [
        ("TORCH_AUTH_ENABLED", "false"),
        ("TORCH_AUTH_ENABLED", "maybe"),
        ("TORCH_MODEL_SOURCE_ALLOWLIST", " , "),
        ("TORCH_CONFIG", missing),
    ] {
        let (status, log) = exits_with(&work, &[env]).await;
        assert_eq!(status.code(), Some(2), "{env:?}");
        assert!(log.contains("config_rejected"), "{env:?}: {log}");
    }
    assert!(reqwest::get(work.url("/health/live")).await.is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn sigint_stops_the_engine_gracefully_with_a_zero_exit() {
    let work = Workspace::new("sigint");
    let mut engine = work.spawn_with(
        &[("TORCH_MODEL_SOURCE_ALLOWLIST", "models.example")],
        Stdio::null(),
    );
    work.wait_alive().await;
    let sent = Command::new("kill")
        .args(["-INT", &engine.0.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
    for _ in 0..200 {
        if let Some(status) = engine.0.try_wait().expect("wait") {
            assert!(status.success(), "SIGINT must be a clean stop: {status:?}");
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine ignored SIGINT");
}
