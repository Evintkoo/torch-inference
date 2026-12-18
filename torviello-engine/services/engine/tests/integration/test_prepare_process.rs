// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-PREP-6, T-PREP-7, T-PREP-8 (M4, M5, M6) and F1: the prepare stage against
//! the real engine process, the real classifier and the real clock, read from
//! `/metrics` and `ps` (ticket 0065, L8, FR-8.1). The margins are generous on
//! purpose: the failing case is a wrong order of magnitude, not 5 percent
//! noise. The 5 percent claims belong to the interleaved campaign.
#[path = "../support/engine_classify.rs"]
mod engine_classify;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/fixtures_flat.rs"]
mod fixtures_flat;
#[path = "../support/process.rs"]
mod process;

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::json;

/// The timing tests share the CPU, so they take turns.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const SECRET: &str = "prepare-test-secret-0123456789-abcdefghij";
const MIB: u64 = 1024 * 1024;

/// A smooth gradient PNG: small on the wire, real decode work.
fn gradient_png(side: u32) -> Vec<u8> {
    let image = RgbImage::from_fn(side, side, |x, y| {
        image::Rgb([
            u8::try_from(x * 255 / side).unwrap_or(255),
            u8::try_from(y * 255 / side).unwrap_or(255),
            u8::try_from((x + y) % 256).unwrap_or(0),
        ])
    });
    fixtures_encode::encode(&DynamicImage::ImageRgb8(image), ImageFormat::Png)
}

struct Engine {
    child: Child,
    port: u16,
    root: PathBuf,
    client: reqwest::Client,
}

impl Drop for Engine {
    fn drop(&mut self) {
        process::stop(&mut self.child);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn token() -> String {
    let claims = json!({"sub": "prepare-test", "roles": ["admin", "operator", "inference"], "exp": 4_102_444_800_u64});
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token")
}

fn manifest(path: &str) -> PathBuf {
    std::fs::canonicalize(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).expect("path")
}

/// Start the real binary with `permits` permits and `slots` prepare slots.
async fn start(permits: usize, slots: usize) -> Engine {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    let root = std::env::temp_dir().join(format!("torviello-prepare-{port}"));
    std::fs::create_dir_all(&root).expect("dir");
    let child = Command::new(env!("CARGO_BIN_EXE_torviello-engine"))
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", manifest("../../models"))
        .env(
            "TORCH_MODEL_REGISTRY",
            manifest("../../config/model-registry.toml"),
        )
        .env("TORCH_INFERENCE_PERMITS", permits.to_string())
        .env("TORCH_PREPARE_SLOTS", slots.to_string())
        .env("TORCH_INFERENCE_QUEUE_WAIT_MS", "10000")
        .env("TORCH_RATE_LIMIT_PER_MINUTE", "1000000")
        .env("INFERENCE_MAX_QUEUE_DEPTH", "64")
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", root.display()),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let engine = Engine {
        child,
        port,
        root,
        client: reqwest::Client::new(),
    };
    for _ in 0..200 {
        if engine.get("/health/live").await.is_some() {
            let loaded = engine
                .client
                .post(engine.url(&format!("/models/{}/load", engine_classify::CLASSIFIER)))
                .bearer_auth(token())
                .send()
                .await
                .expect("load");
            assert_eq!(loaded.status().as_u16(), 202);
            return engine;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine did not start");
}

impl Engine {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    async fn get(&self, path: &str) -> Option<String> {
        let response = self
            .client
            .get(self.url(path))
            .bearer_auth(token())
            .send()
            .await
            .ok()?;
        response.status().is_success().then_some(())?;
        response.text().await.ok()
    }

    async fn classify(&self, images: &[Vec<u8>]) -> u16 {
        self.client
            .post(self.url("/classify"))
            .bearer_auth(token())
            .header(
                "content-type",
                format!(
                    "multipart/form-data; boundary={}",
                    engine_classify::BOUNDARY
                ),
            )
            .body(engine_classify::classify_body(images))
            .send()
            .await
            .expect("response")
            .status()
            .as_u16()
    }

    /// Resident set size of the engine process in bytes, from `ps` (KiB).
    fn rss(&self) -> u64 {
        let out = Command::new("ps")
            .args(["-o", "rss=", "-p", &self.child.id().to_string()])
            .output()
            .expect("ps");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .expect("rss")
            * 1024
    }

    /// `(sum, count)` of a classify histogram series.
    async fn histogram(&self, name: &str) -> (f64, u64) {
        let text = self.get("/metrics").await.expect("metrics");
        let value = |suffix: &str| -> Option<String> {
            let key = format!("{name}_{suffix}{{route=\"classify\"}}");
            text.lines()
                .find_map(|line| line.strip_prefix(&key))
                .map(|rest| rest.trim().to_owned())
        };
        (
            value("sum").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            value("count").and_then(|v| v.parse().ok()).unwrap_or(0),
        )
    }

    /// Smallest bucket bound holding at least 99 percent of the observations.
    async fn p99_bound(&self, name: &str) -> f64 {
        let text = self.get("/metrics").await.expect("metrics");
        let (_, count) = self.histogram(name).await;
        let prefix = format!("{name}_bucket{{route=\"classify\",le=\"");
        let mut buckets: Vec<(f64, u64)> = text
            .lines()
            .filter_map(|line| line.strip_prefix(&prefix))
            .filter_map(|rest| {
                let (bound, value) = rest.split_once("\"} ")?;
                let bound = if bound == "+Inf" {
                    f64::INFINITY
                } else {
                    bound.parse().ok()?
                };
                Some((bound, value.trim().parse().ok()?))
            })
            .collect();
        buckets.sort_by(|a, b| a.0.total_cmp(&b.0));
        buckets
            .into_iter()
            .find(|(_, cumulative)| *cumulative * 100 >= count * 99)
            .map_or(f64::INFINITY, |(bound, _)| bound)
    }

    /// Mean milliseconds a permit was held per classify request over `requests`
    /// sequential requests after a warm-up.
    async fn mean_permit_hold(&self, png: &[u8], requests: usize) -> f64 {
        let images = [png.to_vec()];
        for _ in 0..20 {
            assert_eq!(self.classify(&images).await, 200);
        }
        let (sum_before, count_before) = self.histogram("inference_permit_hold_ms").await;
        for _ in 0..requests {
            assert_eq!(self.classify(&images).await, 200);
        }
        let (sum_after, count_after) = self.histogram("inference_permit_hold_ms").await;
        assert_eq!(
            count_after - count_before,
            requests as u64,
            "one hold per request"
        );
        (sum_after - sum_before) / f64::from(u32::try_from(requests).expect("requests"))
    }
}

/// T-PREP-6 (M4): decode leaves the permit. The mean permit hold with the
/// prepare stage on is at least 0.8 ms below the same engine with it off, over
/// 200 sequential requests of a 640x640 image.
#[tokio::test]
async fn t_prep_6_the_permit_hold_drops_by_the_decode_time() {
    let _turn = TURN.lock().await;
    let png = gradient_png(640);
    let off = start(1, 0).await;
    let hold_off = off.mean_permit_hold(&png, 200).await;
    drop(off);
    let on = start(1, 1).await;
    let hold_on = on.mean_permit_hold(&png, 200).await;
    assert!(
        hold_on <= hold_off - 0.8,
        "M4: permit hold {hold_on:.3} ms with the stage, {hold_off:.3} ms without; wanted at least 0.8 ms less"
    );
}

/// T-PREP-7 (M5): with as many slots as permits and as many clients, requests
/// do not queue for a slot: the 99th percentile of `prepare_wait_ms` is at
/// most 2.0 ms.
#[tokio::test]
async fn t_prep_7_prepare_wait_stays_under_two_milliseconds_at_two_clients() {
    let _turn = TURN.lock().await;
    let engine = Arc::new(start(2, 2).await);
    let png = gradient_png(224);
    for _ in 0..10 {
        assert_eq!(engine.classify(std::slice::from_ref(&png)).await, 200);
    }
    let mut clients = Vec::new();
    for _ in 0..2 {
        let (engine, png) = (Arc::clone(&engine), png.clone());
        clients.push(tokio::spawn(async move {
            for _ in 0..100 {
                assert_eq!(engine.classify(std::slice::from_ref(&png)).await, 200);
            }
        }));
    }
    for client in clients {
        client.await.expect("client");
    }
    let (_, count) = engine.histogram("prepare_wait_ms").await;
    assert_eq!(count, 210, "every request passed the stage once");
    let p99 = engine.p99_bound("prepare_wait_ms").await;
    assert!(
        p99.total_cmp(&2.0).is_le(),
        "M5: p99 prepare wait bound {p99} ms, wanted at most 2.0"
    );
}

/// T-PREP-8 (M6): decode memory is bounded by the slots. With `slots = permits
/// = 2`, eight concurrent 4000x4000 PNGs raise the peak RSS by at most
/// `slots x 256 MiB` over the idle engine, because only two decode at once.
#[tokio::test]
async fn t_prep_8_peak_memory_is_bounded_by_the_slots() {
    let _turn = TURN.lock().await;
    let slots = 2;
    let engine = Arc::new(start(slots, slots).await);
    assert_eq!(engine.classify(&[gradient_png(32)]).await, 200);
    let baseline = engine.rss();
    let png = fixtures_flat::flat_png(4_000, 4_000);
    let mut clients = Vec::new();
    for _ in 0..8 {
        let (engine, png) = (Arc::clone(&engine), png.clone());
        clients.push(tokio::spawn(async move { engine.classify(&[png]).await }));
    }
    let mut peak = baseline;
    let started = Instant::now();
    while clients.iter().any(|client| !client.is_finished()) {
        peak = peak.max(engine.rss());
        assert!(
            started.elapsed() < Duration::from_mins(5),
            "decodes did not finish"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let mut served = 0;
    for client in clients {
        // A debug build may take longer than the wait to decode eight 48 MB
        // images two at a time; a shed (429) is the bound doing its job.
        let status = client.await.expect("client");
        assert!(status == 200 || status == 429, "unexpected status {status}");
        served += usize::from(status == 200);
    }
    assert!(served >= slots, "the stage served {served} of 8");
    let limit = slots as u64 * 256 * MIB;
    assert!(
        peak - baseline <= limit,
        "M6: RSS grew {} MiB over the idle {} MiB, limit {} MiB",
        (peak - baseline) / MIB,
        baseline / MIB,
        limit / MIB
    );
}

/// F1: `inference_prepare_slots` above `inference_permits * 4` is refused at
/// startup with exit status 2 and a `config_rejected` event.
#[test]
fn f1_too_many_prepare_slots_exit_2_with_a_config_rejection() {
    let root = std::env::temp_dir().join(format!("torviello-prepare-f1-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("dir");
    let output = Command::new(env!("CARGO_BIN_EXE_torviello-engine"))
        .env("TORCH_PORT", "0")
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", &root)
        .env(
            "TORCH_MODEL_REGISTRY",
            manifest("../../config/model-registry.toml"),
        )
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", root.display()),
        )
        .env("TORCH_INFERENCE_PERMITS", "2")
        .env("TORCH_PREPARE_SLOTS", "9")
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"event\":\"config_rejected\""), "{stdout}");
}
