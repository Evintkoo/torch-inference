// Copyright (c) 2026 Torviello.
//! `GET /system` against the real engine process with real bearer tokens:
//! the role boundary (401, 403, 200) and redaction of secrets and host paths.
#[path = "../support/process.rs"]
mod process;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

const SECRET: &str = "system-test-secret-0123456789-abcdefghij";

struct Engine {
    child: Child,
    port: u16,
    root: PathBuf,
}

impl Drop for Engine {
    fn drop(&mut self) {
        process::stop(&mut self.child);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn token(roles: &[&str]) -> String {
    let claims = json!({"sub": "system-test", "roles": roles, "exp": 4_102_444_800_u64});
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token")
}

fn models_root() -> PathBuf {
    std::fs::canonicalize(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models"))
        .expect("model root")
}

fn registry() -> PathBuf {
    std::fs::canonicalize(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/model-registry.toml"),
    )
    .expect("registry")
}

async fn start() -> Engine {
    let port = TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    let root = std::env::temp_dir().join(format!("torviello-system-{port}"));
    std::fs::create_dir_all(&root).expect("dir");
    let child = Command::new(env!("CARGO_BIN_EXE_torviello-engine"))
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", models_root())
        .env("TORCH_MODEL_REGISTRY", registry())
        .env("INFERENCE_MAX_QUEUE_DEPTH", "17")
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", root.display()),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let engine = Engine { child, port, root };
    for _ in 0..100 {
        if reqwest::get(format!("http://127.0.0.1:{port}/health/live"))
            .await
            .is_ok()
        {
            return engine;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine did not start");
}

async fn system(engine: &Engine, roles: Option<&[&str]>) -> (u16, String) {
    let mut request =
        reqwest::Client::new().get(format!("http://127.0.0.1:{}/system", engine.port));
    if let Some(roles) = roles {
        request = request.bearer_auth(token(roles));
    }
    let response = request.send().await.expect("response");
    let status = response.status().as_u16();
    (status, response.text().await.expect("body"))
}

#[tokio::test]
async fn system_enforces_the_admin_boundary() {
    let engine = start().await;
    let (status, body) = system(&engine, None).await;
    assert_eq!(status, 401);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("problem")["code"],
        "unauthorized"
    );
    let (status, body) = system(&engine, Some(&["inference", "operator"])).await;
    assert_eq!(status, 403);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("problem")["code"],
        "forbidden"
    );
    let (status, body) = system(&engine, Some(&["admin"])).await;
    assert_eq!(status, 200);
    let info: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(info["limits"]["max_queue_depth"], 17);
}

#[tokio::test]
async fn system_redacts_secrets_and_host_paths_in_a_real_process() {
    let engine = start().await;
    let (status, body) = system(&engine, Some(&["admin"])).await;
    assert_eq!(status, 200);
    for forbidden in [
        SECRET,
        models_root().to_str().expect("utf8"),
        registry().to_str().expect("utf8"),
        engine.root.to_str().expect("utf8"),
        "e.db",
        "/Users",
        "/home",
        "/tmp",
        "/var",
    ] {
        assert!(!body.contains(forbidden), "response leaks {forbidden}");
    }
}
