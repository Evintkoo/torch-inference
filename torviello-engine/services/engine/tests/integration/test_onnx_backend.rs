// Copyright (c) 2026 Torviello.
#![cfg(all(feature = "onnx", feature = "torchscript"))]
//! T-ONNX-1..3, T-LOG-5, F5: the opt-in ONNX Runtime backend behind the Runtime
//! port (ticket 0065, L2, FR-2.1). Real ResNet-18 assets from the benchmark
//! fixtures (the `.onnx` and the shipped `.pt`), a real `ModelManager`, real
//! digests. Nothing is simulated; the one injected fault is a flipped byte.
#[path = "../support/engine_config.rs"]
mod engine_config;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use torviello_engine::AppError;
use torviello_engine::asset::AssetStore;
use torviello_engine::model::ModelRegistry;
use torviello_engine::runtime::{ModelManager, TensorInput};

/// Relative tolerance of the parity gate (`T_PARITY`).
const T_PARITY: f32 = 5e-5;
const DIM: usize = 224;
const SIDE: i64 = 224;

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

    fn all(&self) -> Vec<String> {
        self.0.lock().expect("lines").clone()
    }

    fn events(&self, name: &str) -> Vec<serde_json::Value> {
        self.all()
            .iter()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|record| record["fields"]["event"] == name)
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

/// The benchmark ResNet-18 pair, or a plain statement of what is missing.
fn bench_asset(file: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../torviello-bench/benchmarks/fixtures/models/resnet18")
        .join(file);
    assert!(
        path.is_file(),
        "T-ONNX precondition: the benchmark asset {} is missing; export it with \
         torviello-bench/benchmarks (resnet18 exporter) before running the onnx tests",
        path.display()
    );
    path
}

fn sha256(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hex = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

struct Fixture {
    manager: ModelManager,
    root: PathBuf,
    /// Ids are unique per fixture: tests run in parallel and share one log.
    onnx_id: String,
    torchscript_id: String,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A model root holding both assets under their registry ids. With `corrupt`,
/// one byte of the `.onnx` asset is flipped AFTER its digest was recorded (F5).
fn fixture(corrupt: bool) -> Fixture {
    let root = std::env::temp_dir().join(format!("torviello-onnx-{}", uuid::Uuid::new_v4()));
    let unique = uuid::Uuid::new_v4().simple().to_string();
    let onnx_id = format!("bench-resnet18-onnx-{unique}");
    let torchscript_id = format!("bench-resnet18-ts-{unique}");
    let labels: Vec<String> = (0..1000).map(|index| format!("\"c{index}\"")).collect();
    let mut registry = String::new();
    for (id, file, format) in [
        (onnx_id.as_str(), "resnet18.onnx", "onnx"),
        (torchscript_id.as_str(), "resnet18.pt", "torchscript"),
    ] {
        let mut bytes = std::fs::read(bench_asset(file)).expect("asset bytes");
        let digest = sha256(&bytes);
        if corrupt && format == "onnx" {
            let middle = bytes.len() / 2;
            bytes[middle] ^= 0x01;
        }
        let directory = root.join(id);
        std::fs::create_dir_all(&directory).expect("model dir");
        std::fs::write(directory.join("asset.bin"), &bytes).expect("asset");
        let manifest = serde_json::json!({
            "model_id": id, "digest": digest, "size_bytes": bytes.len(), "activated_at": 0
        });
        std::fs::write(directory.join("manifest.json"), manifest.to_string()).expect("manifest");
        write!(
            registry,
            "[[models]]\nid = \"{id}\"\nversion = \"1.0.0\"\ntask = \"classification\"\n\
             format = \"{format}\"\ncontent_hash = \"{digest}\"\n\
             source_url = \"https://models.torviello.local/{id}\"\n\
             labels = [{}]\ninput_channels = 3\ninput_height = {DIM}\ninput_width = {DIM}\n\n",
            labels.join(", ")
        )
        .expect("registry text");
    }
    std::fs::create_dir_all(&root).expect("root");
    let registry_path = root.join("registry.toml");
    std::fs::write(&registry_path, registry).expect("registry");
    let mut config = engine_config::config();
    config.model_registry = registry_path.display().to_string();
    config.model_root = root.display().to_string();
    config.inference_intra_threads = 2;
    let assets = Arc::new(AssetStore::new(&root, config.max_model_bytes).expect("asset store"));
    let registry = ModelRegistry::from_path(&registry_path).expect("registry");
    let registry = Arc::new(registry.into());
    let manager = ModelManager::new(&config, assets, registry).expect("manager");
    Fixture {
        manager,
        root,
        onnx_id,
        torchscript_id,
    }
}

/// Deterministic xorshift noise in roughly the normalized range, one row per image.
fn image(seed: u64) -> Vec<f32> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..3 * DIM * DIM)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            #[allow(clippy::cast_precision_loss)]
            let unit = (state >> 40) as f32 / (1_u64 << 24) as f32;
            (unit - 0.5) * 4.0
        })
        .collect()
}

fn corpus() -> Vec<Vec<f32>> {
    let mut images: Vec<Vec<f32>> = (1..=5).map(image).collect();
    images.push(vec![0.0; 3 * DIM * DIM]);
    images.push(vec![1.0; 3 * DIM * DIM]);
    images
}

fn relative(left: f32, right: f32) -> f32 {
    (left - right).abs() / left.abs().max(right.abs()).max(f32::MIN_POSITIVE)
}

fn worst_relative(left: &[f32], right: &[f32]) -> f32 {
    assert_eq!(left.len(), right.len(), "same output length");
    left.iter()
        .zip(right)
        .map(|(a, b)| relative(*a, *b))
        .fold(0.0, f32::max)
}

/// T-ONNX-1 (H4 parity gate): the ONNX backend answers within `T_PARITY` of
/// `TorchScript` on 7 single images and a batch of two, same shape contract.
#[tokio::test]
async fn t_onnx_1_outputs_match_torchscript_within_the_parity_gate() {
    Lines::install();
    let fixture = fixture(false);
    fixture
        .manager
        .load(&fixture.torchscript_id)
        .await
        .expect("ts load");
    fixture
        .manager
        .load(&fixture.onnx_id)
        .await
        .expect("onnx load");
    let torchscript = fixture
        .manager
        .acquire(&fixture.torchscript_id)
        .expect("ts guard");
    let onnx = fixture
        .manager
        .acquire(&fixture.onnx_id)
        .expect("onnx guard");
    let mut worst = 0.0_f32;
    let mut cases: Vec<(Vec<f32>, Vec<i64>)> = corpus()
        .into_iter()
        .map(|data| (data, vec![1, 3, SIDE, SIDE]))
        .collect();
    cases.push(([image(1), image(2)].concat(), vec![2, 3, SIDE, SIDE]));
    for (data, shape) in &cases {
        let input = TensorInput::new(data, shape);
        let expected = torchscript.infer(input).expect("ts infer");
        let observed = onnx.infer(input).expect("onnx infer");
        assert_eq!(observed.shape, expected.shape, "same output shape");
        let rows = usize::try_from(observed.shape[0]).expect("rows");
        for row in observed.data.chunks(observed.data.len() / rows) {
            assert!((row.iter().sum::<f32>() - 1.0).abs() < 1e-4, "softmax rows");
        }
        worst = worst.max(worst_relative(&observed.data, &expected.data));
    }
    assert!(
        worst <= T_PARITY,
        "relative error {worst:e} above {T_PARITY:e}"
    );
    let wrong = TensorInput::new(&[0.0; 4], &[1, 2, 2]);
    assert!(matches!(onnx.infer(wrong), Err(AppError::InvalidInput)));
}

/// T-ONNX-2 / F5: one flipped byte in the `.onnx` asset fails the load with
/// `model.digest_mismatch`, serves nothing, logs no `backend_selected`, and the
/// log carries neither digests nor the asset path.
#[tokio::test]
async fn t_onnx_2_a_corrupted_asset_is_refused_at_load() {
    let lines = Lines::install();
    let fixture = fixture(true);
    let refused = fixture
        .manager
        .load(&fixture.onnx_id)
        .await
        .expect_err("must refuse");
    assert!(matches!(refused, AppError::DigestMismatch), "{refused:?}");
    let slot = fixture.manager.slot_state(&fixture.onnx_id).expect("slot");
    assert_eq!(slot.error_code, Some("model.digest_mismatch"));
    assert!(fixture.manager.acquire(&fixture.onnx_id).is_err());
    assert!(
        lines
            .events("backend_selected")
            .iter()
            .all(|event| event["fields"]["model_id"] != fixture.onnx_id.as_str())
    );
    let log = lines.all().join("\n");
    assert!(
        !log.contains("sha256:") && !log.contains("asset.bin"),
        "{log}"
    );
}

/// T-ONNX-3 / T-LOG-5: a successful load logs one `backend_selected` at info
/// with the model id and the backend, for `onnx` and for `torchscript`.
#[tokio::test]
async fn t_onnx_3_backend_selected_names_the_backend_once_per_load() {
    let lines = Lines::install();
    let fixture = fixture(false);
    for (id, backend) in [
        (fixture.onnx_id.as_str(), "onnx"),
        (fixture.torchscript_id.as_str(), "torchscript"),
    ] {
        fixture.manager.load(id).await.expect("load");
        let events: Vec<_> = lines
            .events("backend_selected")
            .into_iter()
            .filter(|event| event["fields"]["model_id"] == id)
            .collect();
        assert_eq!(events.len(), 1, "{id}: one event per load");
        assert_eq!(events[0]["fields"]["backend"], backend);
        assert_eq!(events[0]["level"], "INFO");
    }
}
