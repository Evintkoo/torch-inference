// Copyright (c) 2026 Torviello.
//! `CoreML` on two tiny convolution classifiers with one graph and different weights,
//! run by the real provider on macOS; elsewhere the provider is absent and refuses.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::Request;
use crate::config::OnnxSessions;
use crate::error::{AppError, AppResult};
use crate::runtime::onnx::load_on;
use crate::runtime::test_support::{capture, record};
use crate::runtime::{ModelRecord, ONNX_FORMAT, Runtime};

const THREADS: (usize, OnnxSessions) = (1, OnnxSessions { cpu: 1, coreml: 2 });

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("torviello-coreml-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        Self(dir)
    }

    fn model(&self, name: &str) -> PathBuf {
        let path = self.0.join("model.onnx");
        std::fs::copy(fixture(name), &path).expect("copy");
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.onnx"))
}

fn spec() -> ModelRecord {
    let mut model = record("tiny", ONNX_FORMAT, "classification", &["a", "b", "c"]);
    (model.input_height, model.input_width) = (16, 16);
    model
}

fn load(path: &Path, digest: &str, required: bool) -> AppResult<Arc<dyn Runtime>> {
    let request = Request::new(path, digest, required);
    load_on(&spec(), path, 1 << 20, THREADS, Some(&request))
}

#[test]
fn a_model_coreml_cannot_take_follows_the_fallback_policy() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-a");
    // The cache path is a file, so the cache cannot be written.
    std::fs::write(dir.0.join(".coreml-x"), b"in the way").expect("blocker");
    let (loaded, events) = capture(|| load(&path, "sha256:x", false));
    assert_eq!(loaded.expect("cpu fallback").backend(), "cpu");
    let fields = events
        .iter()
        .map(|event| &event["fields"])
        .find(|fields| fields["event"] == "coreml_session_failed")
        .expect("the fallback is logged");
    assert_eq!(fields["reason"], "cache_unwritable");
    assert_eq!(fields["fallback"], "cpu");
    assert!(
        !fields.to_string().contains("torviello-coreml-"),
        "no paths"
    );
    assert!(matches!(
        load(&path, "sha256:x", true),
        Err(AppError::BackendUnavailable)
    ));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_target_without_the_provider_says_it_was_rejected() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-a");
    let (loaded, events) = capture(|| load(&path, "sha256:a", false));
    assert_eq!(loaded.expect("cpu fallback").backend(), "cpu");
    assert!(
        events
            .iter()
            .any(|event| event["fields"]["reason"] == "provider_rejected")
    );
}

/// The loader turns the startup decision into a `CoreML` request.
#[test]
fn the_loader_asks_for_coreml_only_when_it_was_selected() {
    use crate::config::Accelerators;
    use crate::runtime::device::{DeviceSupport, FallbackPolicy, decide};
    use crate::runtime::layout::InputLayout;
    let dir = Dir::new();
    let path = dir.model("tiny-conv-a");
    let cpu = decide(
        &Accelerators::default(),
        DeviceSupport::default(),
        FallbackPolicy::Cpu,
    )
    .expect("cpu");
    let mut coreml = cpu.clone();
    coreml.selected = "coreml";
    let backend = |decision| {
        crate::runtime::loader::load_runtime(
            &spec(),
            &path,
            1 << 20,
            decision,
            (THREADS, InputLayout::Nchw),
            "sha256:a",
        )
        .expect("load")
        .backend()
    };
    assert_eq!(backend(&cpu), "cpu");
    let expected = if cfg!(target_os = "macos") {
        "coreml"
    } else {
        "cpu"
    };
    assert_eq!(backend(&coreml), expected);
}

#[cfg(target_os = "macos")]
mod on_a_mac {
    use super::*;
    use crate::runtime::TensorInput;

    fn images(count: usize) -> Vec<f32> {
        (0..count * 3 * 16 * 16)
            .map(|i| f32::from(u8::try_from((i * 37 + i / 768 * 91) % 256).expect("byte")) / 255.0)
            .collect()
    }

    fn scores(runtime: &Arc<dyn Runtime>, data: &[f32]) -> Vec<f32> {
        let rows = i64::try_from(data.len() / 768).expect("rows");
        let output = runtime
            .infer(TensorInput::new(data, &[rows, 3, 16, 16]))
            .expect("infer");
        assert_eq!(output.shape, [rows, 3]);
        output.data
    }

    fn close(a: &[f32], b: &[f32], limit: f32) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(x, y)| (x.ln() - y.ln()).abs() <= limit)
    }

    #[test]
    fn the_probe_runs_an_op_on_coreml() {
        let info = super::super::probe().expect("probe");
        assert_eq!((info.backend, info.precision), ("coreml", "fp16"));
        assert_eq!(info.driver_class, "onnxruntime_coreml");
    }

    #[test]
    fn scores_match_the_cpu_path_and_several_images_equal_single_requests() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-a");
        let coreml = load(&path, "sha256:a", true).expect("coreml");
        assert_eq!((coreml.backend(), coreml.device()), ("coreml", "coreml"));
        let cpu = load_on(&spec(), &path, 1 << 20, THREADS, None).expect("cpu");
        assert_eq!(cpu.backend(), "cpu");
        let data = images(8);
        let batch = scores(&coreml, &data);
        assert!(close(&batch, &scores(&cpu, &data), 1e-2));
        let singles: Vec<f32> = data
            .chunks(768)
            .flat_map(|one| scores(&coreml, one))
            .collect();
        assert_eq!(batch, singles);
    }

    #[test]
    fn new_weights_use_a_new_cache_and_a_reload_reuses_it() {
        let dir = Dir::new();
        let data = images(1);
        let path = dir.model("tiny-conv-a");
        let (first, events) = capture(|| load(&path, "sha256:a", true).expect("a"));
        let ready = |events: &[serde_json::Value]| {
            events
                .iter()
                .find(|event| event["fields"]["event"] == "coreml_session_ready")
                .expect("ready event")["fields"]
                .clone()
        };
        assert_eq!(ready(&events)["cache_hit"], false);
        assert_eq!(ready(&events)["precision"], "fp16");
        let (again, events) = capture(|| load(&path, "sha256:a", true).expect("a again"));
        assert_eq!(ready(&events)["cache_hit"], true);
        assert_eq!(scores(&first, &data), scores(&again, &data));
        // Same model id and path, new weights: the old compiled model must not answer.
        let path = dir.model("tiny-conv-b");
        let second = load(&path, "sha256:b", true).expect("b");
        let cpu = load_on(&spec(), &path, 1 << 20, THREADS, None).expect("cpu b");
        assert!(close(&scores(&second, &data), &scores(&cpu, &data), 1e-2));
        assert!(!close(
            &scores(&first, &data),
            &scores(&second, &data),
            1e-2
        ));
    }
}
