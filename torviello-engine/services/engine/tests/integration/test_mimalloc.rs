// Copyright (c) 2026 Torviello.
#![cfg(feature = "mimalloc")]
//! T-ALLOC-1 (ticket 0065, L5, FR-5.1): the optional `mimalloc` feature.
//!
//! What the 0060 budgets measure with the feature on: `allocation-counter`
//! installs its own `#[global_allocator]` (wrapping `System`) in each test
//! crate, and the engine library declares none; the mimalloc static lives only
//! in the binary crate root (`src/main.rs`). So the budgets in
//! `tests/unit/request_path.rs` and `alloc_baseline.rs` are always counted by
//! the test crate's own counter and cannot see mimalloc, which is why they
//! hold unchanged with the feature on. What the feature changes is only the
//! shipped binary, so this file checks (a) the counter is still its own and
//! exact, (b) the library declares no allocator, and (c) the binary built with
//! the feature starts and serves. Local experiment only: ticket 0061 stays
//! blocked until runner evidence exists.
#[path = "../support/process.rs"]
mod process;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::Duration;

use allocation_counter::measure;

#[test]
fn the_budget_counter_is_the_test_crates_own_and_stays_exact() {
    let some = measure(|| {
        std::hint::black_box(Vec::<u8>::with_capacity(1024));
    });
    assert_eq!(some.count_total, 1);
    assert_eq!(some.bytes_total, 1024);
}

#[test]
fn only_the_binary_declares_the_allocator_and_only_behind_the_feature() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![src.clone()];
    let mut hits = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if fs::read_to_string(&path).is_ok_and(|text| text.contains("global_allocator"))
            {
                hits.push(path.strip_prefix(&src).expect("under src").to_owned());
            }
        }
    }
    assert_eq!(hits, [std::path::PathBuf::from("main.rs")]);
    let main = fs::read_to_string(src.join("main.rs")).expect("main.rs");
    assert!(main.contains("#[cfg(feature = \"mimalloc\")]\n#[global_allocator]"));
}

struct Engine {
    child: std::process::Child,
    port: u16,
    dir: std::path::PathBuf,
}

impl Drop for Engine {
    fn drop(&mut self) {
        process::stop(&mut self.child);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn manifest(path: &str) -> std::path::PathBuf {
    fs::canonicalize(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("path")
}

fn start() -> Engine {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    let dir = std::env::temp_dir().join(format!("torviello-mimalloc-{port}"));
    fs::create_dir_all(&dir).expect("scratch");
    let child = Command::new(env!("CARGO_BIN_EXE_torviello-engine"))
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_HOST", "127.0.0.1")
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", manifest("../../models"))
        .env(
            "TORCH_MODEL_REGISTRY",
            manifest("../../config/model-registry.toml"),
        )
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", dir.display()),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("engine starts");
    Engine { child, port, dir }
}

const SECRET: &str = "0123456789abcdef0123456789abcdef";

/// One HTTP/1.0 exchange; returns the status code, or None while unreachable.
fn http(port: u16, request_head: &str, body: &[u8]) -> Option<u16> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .ok()?;
    stream.write_all(request_head.as_bytes()).ok()?;
    stream.write_all(body).ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    line.split_whitespace().nth(1)?.parse().ok()
}

fn wait_live(engine: &Engine) {
    for _ in 0..200 {
        let head = "GET /health/live HTTP/1.0\r\n\r\n";
        if http(engine.port, head, b"") == Some(200) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("engine did not serve /health/live");
}

#[test]
fn the_binary_with_the_feature_serves_health_live() {
    wait_live(&start());
}

/// The classifier needs the `TorchScript` runtime, so this part runs only when
/// both features are on (`--all-features`).
#[cfg(feature = "torchscript")]
#[test]
fn the_binary_with_the_feature_serves_classify() {
    #[path = "../support/engine_classify.rs"]
    mod engine_classify;
    #[path = "../support/fixtures_encode.rs"]
    mod fixtures_encode;

    let engine = start();
    wait_live(&engine);
    let claims = serde_json::json!({"sub": "t", "roles": ["admin", "operator", "inference"], "exp": 4_102_444_800_u64});
    let token = jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token");
    let load = format!(
        "POST /models/{}/load HTTP/1.0\r\nAuthorization: Bearer {token}\r\n\r\n",
        engine_classify::CLASSIFIER
    );
    assert_eq!(http(engine.port, &load, b""), Some(202));
    let png = fixtures_encode::encode(
        &image::DynamicImage::ImageRgb8(image::RgbImage::new(32, 32)),
        image::ImageFormat::Png,
    );
    let body = engine_classify::classify_body(&[png]);
    let head = format!(
        "POST /classify HTTP/1.0\r\nAuthorization: Bearer {token}\r\nContent-Type: multipart/form-data; boundary={}\r\nContent-Length: {}\r\n\r\n",
        engine_classify::BOUNDARY,
        body.len()
    );
    // The load is asynchronous: retry until the model is ready.
    let mut status = None;
    for _ in 0..300 {
        status = http(engine.port, &head, &body);
        if status == Some(200) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(status, Some(200));
}
