// Copyright (c) 2026 Torviello.
//! OTLP export against a real loopback receiver and the real engine process.
#![cfg(feature = "telemetry")]

#[path = "../support/process.rs"]
mod process;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TRACE_ID: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
const PARENT_SPAN: &str = "00f067aa0ba902b7";
const SECRET: &str = "telemetry-test-secret-0123456789-abcdefgh";

struct Engine(Child);

impl Drop for Engine {
    fn drop(&mut self) {
        process::stop(&mut self.0);
    }
}

/// Minimal OTLP/HTTP receiver: stores every request as (path, body).
struct Receiver {
    port: u16,
    seen: Arc<Mutex<Vec<(String, String)>>>,
}

impl Receiver {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let store = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let store = Arc::clone(&store);
                std::thread::spawn(move || handle(stream, &store));
            }
        });
        Self { port, seen }
    }

    fn wait_for(&self, path: &str, needle: &str) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            let found = self
                .seen
                .lock()
                .expect("lock")
                .iter()
                .find(|(seen_path, body)| seen_path == path && body.contains(needle))
                .map(|(_, body)| body.clone());
            if found.is_some() {
                return found;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        None
    }
}

fn handle(mut stream: TcpStream, store: &Mutex<Vec<(String, String)>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut data = Vec::new();
    let mut buffer = [0_u8; 8192];
    let (head_end, length) = loop {
        let Ok(read) = stream.read(&mut buffer) else {
            return;
        };
        if read == 0 {
            return;
        }
        data.extend_from_slice(&buffer[..read]);
        if let Some(position) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&data[..position]).to_lowercase();
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            break (position + 4, length);
        }
    };
    while data.len() < head_end + length {
        let Ok(read) = stream.read(&mut buffer) else {
            return;
        };
        if read == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..read]);
    }
    let head = String::from_utf8_lossy(&data[..head_end]).to_string();
    let path = head
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let body = String::from_utf8_lossy(&data[head_end..]).to_string();
    store.lock().expect("lock").push((path, body));
    let _ = stream.write_all(
        b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
    );
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("bind")
        .local_addr()
        .expect("addr")
        .port()
}

fn spawn(port: u16, endpoint: Option<&str>, root: &std::path::Path) -> Engine {
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-engine"));
    command
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", root.join("models"))
        .env("TORCH_MODEL_REGISTRY", root.join("registry.toml"))
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", root.display()),
        )
        .env("OTEL_BSP_SCHEDULE_DELAY", "200")
        .env("OTEL_METRIC_EXPORT_INTERVAL", "500")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(endpoint) = endpoint {
        command.env("TORCH_OTLP_ENDPOINT", endpoint);
    }
    Engine(command.spawn().expect("spawn"))
}

fn workspace(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("torviello-otel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("models")).expect("dirs");
    std::fs::write(
        root.join("registry.toml"),
        format!(
            "[[models]]\nid = \"demo\"\nversion = \"1\"\ncontent_hash = \"sha256:{}\"\nsource_url = \"https://models.example/demo\"\n",
            "a".repeat(64)
        ),
    )
    .expect("registry");
    root
}

/// Poll until the engine answers. The budget is generous (60 s) because an
/// instrumented coverage build on a loaded host can take over 10 s to start;
/// a healthy start still returns on the first successful poll.
async fn wait_alive(port: u16) {
    for _ in 0..600 {
        if reqwest::get(format!("http://127.0.0.1:{port}/health/live"))
            .await
            .is_ok()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine did not start");
}

#[tokio::test]
async fn a_request_becomes_a_span_in_the_callers_trace_with_the_correlation_id_and_no_content() {
    let receiver = Receiver::start();
    let root = workspace("export");
    let port = free_port();
    let _engine = spawn(
        port,
        Some(&format!("http://127.0.0.1:{}", receiver.port)),
        &root,
    );
    wait_alive(port).await;

    let response = reqwest::Client::new()
        .get(format!(
            "http://127.0.0.1:{port}/health/live?secret=do-not-export"
        ))
        .header("traceparent", format!("00-{TRACE_ID}-{PARENT_SPAN}-01"))
        .header("authorization", "Bearer do-not-export-token")
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 200);
    let correlation = response
        .headers()
        .get("x-request-id")
        .expect("x-request-id")
        .to_str()
        .expect("ascii")
        .to_owned();

    let body = receiver
        .wait_for("/v1/traces", TRACE_ID)
        .expect("a span in the caller's trace");
    assert!(
        body.contains(PARENT_SPAN),
        "the span is parented on the caller's span"
    );
    assert!(
        body.contains(&correlation),
        "correlation id is a span attribute"
    );
    assert!(body.contains("/health/live"), "route is exported");
    for forbidden in ["do-not-export", "secret=", "Bearer", "authorization"] {
        assert!(
            !body.contains(forbidden),
            "{forbidden} leaked into the export"
        );
    }
    let metrics = receiver
        .wait_for("/v1/metrics", "http.server.request.duration")
        .expect("metrics exported");
    assert!(!metrics.contains("do-not-export"));
}

#[tokio::test]
async fn a_malformed_traceparent_is_ignored_and_the_request_is_still_served() {
    let receiver = Receiver::start();
    let root = workspace("malformed");
    let port = free_port();
    let _engine = spawn(
        port,
        Some(&format!("http://127.0.0.1:{}", receiver.port)),
        &root,
    );
    wait_alive(port).await;
    let response = reqwest::Client::new()
        .get(format!("http://127.0.0.1:{port}/health/live"))
        .header("traceparent", "not-a-traceparent")
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 200);
    let correlation = response.headers()["x-request-id"]
        .to_str()
        .expect("ascii")
        .to_owned();
    assert!(
        receiver.wait_for("/v1/traces", &correlation).is_some(),
        "a root span is exported"
    );
}

#[tokio::test]
async fn a_dead_exporter_endpoint_never_fails_or_stalls_requests() {
    let root = workspace("dead");
    let port = free_port();
    let dead = free_port();
    let _engine = spawn(port, Some(&format!("http://127.0.0.1:{dead}")), &root);
    wait_alive(port).await;
    let client = reqwest::Client::new();
    let started = Instant::now();
    for _ in 0..20 {
        let response = client
            .get(format!("http://127.0.0.1:{port}/health/live"))
            .send()
            .await
            .expect("request");
        assert_eq!(response.status(), 200);
    }
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "requests were not delayed by the exporter"
    );
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let after = client
        .get(format!("http://127.0.0.1:{port}/health/live"))
        .send()
        .await
        .expect("request after failed exports");
    assert_eq!(after.status(), 200);
}

#[tokio::test]
async fn telemetry_is_off_by_default_and_a_bad_endpoint_stops_startup() {
    let root = workspace("off");
    let port = free_port();
    let _plain = spawn(port, None, &root);
    wait_alive(port).await;

    let bad_port = free_port();
    let mut bad = spawn(bad_port, Some("file:///etc/passwd"), &root);
    let mut exited = None;
    for _ in 0..100 {
        if let Some(status) = bad.0.try_wait().expect("wait") {
            exited = Some(status);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        !exited
            .expect("a malformed endpoint must stop startup")
            .success()
    );
}

#[tokio::test]
async fn a_blank_endpoint_means_telemetry_off_not_a_startup_failure() {
    let root = workspace("blank");
    let port = free_port();
    let mut engine = spawn(port, Some("   "), &root);
    wait_alive(port).await;
    assert!(
        engine.0.try_wait().expect("wait").is_none(),
        "a blank endpoint must not stop the engine"
    );
}
