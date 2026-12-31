// Copyright (c) 2026 Torviello.
//! `CoreML` on two tiny convolution classifiers with one graph and different weights,
//! run by the real provider on macOS; elsewhere the provider is absent and refuses.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::Request;
use super::check::LIMIT;
use crate::config::OnnxSessions;
use crate::error::{AppError, AppResult};
use crate::runtime::onnx::load_on;
use crate::runtime::test_support::{capture, manager, record};
use crate::runtime::{ModelRecord, ONNX_FORMAT, Runtime};

const THREADS: (usize, OnnxSessions) = (1, OnnxSessions { cpu: 1, coreml: 2 });

pub(super) struct Dir(pub(super) PathBuf);

impl Dir {
    pub(super) fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("torviello-coreml-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        Self(dir)
    }

    pub(super) fn model(&self, name: &str) -> PathBuf {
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

pub(super) fn spec() -> ModelRecord {
    let mut model = record("tiny", ONNX_FORMAT, "classification", &["a", "b", "c"]);
    (model.input_height, model.input_width) = (16, 16);
    model
}

pub(super) fn load(path: &Path, digest: &str, required: bool) -> AppResult<Arc<dyn Runtime>> {
    load_with(path, &Request::new(path, digest, required))
}

pub(super) fn load_with(path: &Path, request: &Request) -> AppResult<Arc<dyn Runtime>> {
    load_on(&spec(), path, 1 << 20, THREADS, Some(request))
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
pub(super) mod on_a_mac {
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
    fn a_model_on_coreml_says_it_computes_in_half_precision() {
        let bytes = std::fs::read(fixture("tiny-conv-a")).expect("fixture");
        let (manager, _store) = manager(vec![(spec(), bytes)], |config| {
            config.accelerators.coreml = true;
        });
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime");
        runtime.block_on(manager.load("tiny")).expect("load");
        let slot = manager.slot_state("tiny").expect("slot");
        assert_eq!(
            (slot.backend.as_deref(), slot.precision.as_deref()),
            (Some("coreml"), Some("f16"))
        );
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

    /// Height and width open and not named `batch`, as the public exports have them.
    #[test]
    fn open_image_axes_do_not_change_the_answers() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-open");
        let coreml = load(&path, "sha256:open", true).expect("coreml");
        assert_right(&coreml, &path, &images(3));
    }

    #[test]
    fn an_open_axis_without_a_name_is_not_run_on_coreml() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-unnamed");
        let (loaded, events) =
            capture(|| load(&path, "sha256:unnamed", false).expect("cpu fallback"));
        assert_eq!(loaded.backend(), "cpu");
        // Refused before anything is compiled, not found out by comparing.
        assert_eq!(
            fields(&events, "coreml_session_failed")[0]["reason"],
            "input_shape_open"
        );
        assert!(fields(&events, "coreml_answers_checked").is_empty());
        assert!(matches!(
            load(&path, "sha256:unnamed", true),
            Err(AppError::BackendUnavailable)
        ));
    }

    fn assert_right(runtime: &Arc<dyn Runtime>, path: &Path, data: &[f32]) {
        let cpu = load_on(&spec(), path, 1 << 20, THREADS, None).expect("cpu");
        let (ours, theirs) = (scores(runtime, data), scores(&cpu, data));
        assert!(close(&ours, &theirs, 1e-2), "{ours:?} against {theirs:?}");
    }

    pub(in crate::runtime::coreml) fn fields<'a>(
        events: &'a [serde_json::Value],
        name: &str,
    ) -> Vec<&'a serde_json::Value> {
        events
            .iter()
            .map(|event| &event["fields"])
            .filter(|fields| fields["event"] == name)
            .collect()
    }

    /// The fault this engine shipped with, put back by leaving the sizes open:
    /// the comparison at load has to see it on its own.
    /// The same fault in a model whose scores hardly move whatever it sees.
    #[test]
    fn wrong_answers_behind_flat_scores_are_found_too() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-flat");
        let mut request = Request::new(&path, "sha256:flat", false);
        request.unpinned = true;
        let (loaded, events) = capture(|| load_with(&path, &request));
        assert_eq!(loaded.expect("cpu fallback").backend(), "cpu");
        let checked = fields(&events, "coreml_answers_checked");
        assert!(checked[0]["difference"].as_f64().expect("number") <= f64::from(LIMIT));
        assert_eq!(checked[0]["agrees"], false);
        let healthy = load(&path, "sha256:flat2", true).expect("coreml");
        assert_eq!(healthy.backend(), "coreml");
    }

    #[test]
    fn wrong_answers_are_found_at_load_and_the_processor_answers() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-open");
        let mut request = Request::new(&path, "sha256:open", false);
        request.unpinned = true;
        let asked = || load_on(&spec(), &path, 1 << 20, THREADS, Some(&request));
        let (loaded, events) = capture(|| asked().expect("cpu fallback"));
        assert_eq!((loaded.backend(), loaded.device()), ("cpu", "cpu"));
        assert_right(&loaded, &path, &images(2));
        let refused = fields(&events, "coreml_session_failed");
        assert_eq!(refused.len(), 1, "{events:?}");
        assert_eq!(refused[0]["reason"], "answers_differ");
        assert_eq!(refused[0]["fallback"], "cpu");
        let checked = fields(&events, "coreml_answers_checked");
        assert!(checked[0]["difference"].as_f64().expect("number") > f64::from(LIMIT));

        // The result is kept: nothing is compiled or compared again.
        let (loaded, events) = capture(|| asked().expect("cpu fallback"));
        assert_eq!(loaded.backend(), "cpu");
        assert!(fields(&events, "coreml_answers_checked").is_empty());
        assert_eq!(
            fields(&events, "coreml_session_failed")[0]["reason"],
            "answers_differ"
        );
        let mut required = Request::new(&path, "sha256:open", true);
        required.unpinned = true;
        assert!(matches!(
            load_on(&spec(), &path, 1 << 20, THREADS, Some(&required)),
            Err(AppError::BackendUnavailable)
        ));
    }

    /// Height and width under one name can only be pinned to one size.
    #[test]
    fn one_name_for_two_sizes_is_not_run_on_coreml() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-square");
        let mut tall = spec();
        tall.input_width = 8;
        let request = Request::new(&path, "sha256:square", false);
        let (loaded, events) = capture(|| load_on(&tall, &path, 1 << 20, THREADS, Some(&request)));
        assert_eq!(loaded.expect("cpu fallback").backend(), "cpu");
        assert_eq!(
            fields(&events, "coreml_session_failed")[0]["reason"],
            "input_shape_open"
        );
        let square = load(&path, "sha256:square2", true).expect("one size for both");
        assert_eq!(square.backend(), "coreml");
    }

    /// Nothing is concluded from a comparison that could not be made.
    #[test]
    fn a_comparison_that_cannot_run_keeps_no_verdict() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-nan");
        for _ in 0..2 {
            let (loaded, events) =
                capture(|| load(&path, "sha256:nan", false).expect("cpu fallback"));
            assert_eq!(loaded.backend(), "cpu");
            assert_eq!(
                fields(&events, "coreml_session_failed")[0]["reason"],
                "check_failed"
            );
        }
        let folder = dir.0.join(".coreml-nan/static-3x16x16");
        assert!(folder.is_dir());
        assert!(!std::fs::read_dir(folder).expect("list").any(|entry| {
            let name = entry.expect("entry").file_name();
            name.to_string_lossy().starts_with("answers")
        }));
    }

    #[test]
    fn a_model_is_compared_once_for_all_its_sessions() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-open");
        let asked = || load(&path, "sha256:open", true).expect("coreml");
        let (loaded, events) = capture(asked);
        let checked = fields(&events, "coreml_answers_checked");
        assert_eq!(checked.len(), 1, "{events:?}");
        assert!(checked[0]["difference"].as_f64().expect("number") <= f64::from(LIMIT));
        assert!(checked[0]["logit_difference"].is_number());
        assert_eq!(fields(&events, "coreml_session_ready").len(), 2);
        let (_, events) = capture(asked);
        assert!(fields(&events, "coreml_answers_checked").is_empty());
        // Both sessions, at work together.
        let data = images(1);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    for _ in 0..20 {
                        assert_right(&loaded, &path, &data);
                    }
                });
            }
        });
    }

    /// An older version compiled straight into the cache folder, with open sizes.
    #[test]
    fn what_an_older_version_compiled_is_removed_and_not_used() {
        let dir = Dir::new();
        let path = dir.model("tiny-conv-open");
        let cache = dir.0.join(".coreml-open");
        std::fs::create_dir_all(cache.join("13804402092009355494/0_dynamic_nn")).expect("old");
        std::fs::create_dir_all(cache.join("kept")).expect("other");
        let (_, events) = capture(|| load(&path, "sha256:open", true).expect("coreml"));
        assert_eq!(
            fields(&events, "coreml_session_ready")[0]["cache_hit"],
            false
        );
        assert_eq!(fields(&events, "coreml_old_cache_removed")[0]["entries"], 1);
        assert!(!cache.join("13804402092009355494").exists());
        assert!(cache.join("kept").is_dir() && cache.join("static-3x16x16").is_dir());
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
