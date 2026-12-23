// Copyright (c) 2026 Torviello.
//! `CoreML` sessions for ONNX classifiers (ticket 0087). The provider ships inside
//! the ONNX Runtime library macOS builds already link. The `NeuralNetwork` format
//! lets the Neural Engine run the graph in fp16, so scores differ slightly from
//! the CPU path: it is opt-in through `accelerators.coreml`. CPU fallback inside
//! a session is disabled, so a model reported as `coreml` runs there completely.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ort::environment::Environment;
use ort::ep::ExecutionProviderDispatch;
use ort::session::Session;

#[cfg(target_os = "macos")]
use super::probe::{ProbeError, ProbeInfo};

pub(super) const PRECISION: &str = "fp16";
/// `x + x` on a 1x1x2x2 float tensor.
#[cfg(target_os = "macos")]
const PROBE_MODEL: &[u8] = include_bytes!("coreml_probe.onnx");

/// How a load should use `CoreML`.
pub(super) struct Request {
    /// Compiled models live here. The name carries the asset digest, because
    /// ONNX Runtime does not notice when only the weights change.
    cache_dir: PathBuf,
    /// Refuse the load instead of running on the CPU.
    pub(super) required: bool,
}

impl Request {
    pub(super) fn new(asset: &Path, digest: &str, required: bool) -> Self {
        let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
        Self {
            cache_dir: asset.with_file_name(format!(".coreml-{hex}")),
            required,
        }
    }
}

/// Build the session, or say why not (a code, never a raw error or a path).
pub(super) fn session(
    environment: &Environment,
    model_id: &str,
    asset: &Path,
    request: &Request,
) -> Result<Session, &'static str> {
    let started = Instant::now();
    let cache_hit = fs::read_dir(&request.cache_dir).is_ok_and(|mut dir| dir.next().is_some());
    let built = writable(&request.cache_dir)
        .ok_or("cache_unwritable")
        .and_then(|()| {
            build(environment, Some(&request.cache_dir), |mut builder| {
                builder.commit_from_file(asset)
            })
            .ok_or("provider_rejected")
        });
    match &built {
        Ok(_) => tracing::info!(
            event = "coreml_session_ready",
            model_id,
            cache_hit,
            load_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            precision = PRECISION,
            "CoreML session ready"
        ),
        Err(reason) => tracing::warn!(
            event = "coreml_session_failed",
            model_id,
            reason,
            fallback = if request.required { "none" } else { "cpu" },
            "CoreML cannot run this model"
        ),
    }
    built
}

fn writable(dir: &Path) -> Option<()> {
    fs::create_dir_all(dir).ok()?;
    let marker = dir.join(format!(".write-{}", uuid::Uuid::new_v4().simple()));
    fs::write(&marker, []).ok()?;
    fs::remove_file(&marker).ok()
}

#[cfg(target_os = "macos")]
fn provider(cache_dir: Option<&Path>) -> Option<ExecutionProviderDispatch> {
    use ort::ep::CoreML;
    use ort::ep::coreml::{ComputeUnits, ModelFormat};
    let mut provider = CoreML::default()
        .with_model_format(ModelFormat::NeuralNetwork)
        .with_compute_units(ComputeUnits::CPUAndNeuralEngine);
    if let Some(dir) = cache_dir {
        provider = provider.with_model_cache_dir(dir.to_str()?);
    }
    Some(provider.build().error_on_failure())
}

#[cfg(not(target_os = "macos"))]
fn provider(_cache_dir: Option<&Path>) -> Option<ExecutionProviderDispatch> {
    None
}

fn build(
    environment: &Environment,
    cache_dir: Option<&Path>,
    commit: impl FnOnce(ort::session::builder::SessionBuilder) -> ort::Result<Session>,
) -> Option<Session> {
    let builder = Session::builder(environment)
        .ok()?
        // shortcut: only a dynamic axis named `batch` (the exporters' name) is pinned to
        // one image; pin by position if a model with another name needs CoreML.
        .with_dimension_override("batch", 1)
        .ok()?
        .with_disable_cpu_fallback()
        .ok()?
        .with_execution_providers([provider(cache_dir)?])
        .ok()?;
    commit(builder).ok()
}

/// Run `ones + ones` through `CoreML` and require exactly two everywhere.
#[cfg(target_os = "macos")]
pub(super) fn probe() -> Result<ProbeInfo, ProbeError> {
    let environment = super::onnx::environment().map_err(|_| ProbeError::ExecutionFailed)?;
    let mut session = build(&environment, None, |mut builder| {
        builder.commit_from_memory(PROBE_MODEL)
    })
    .ok_or(ProbeError::ExecutionFailed)?;
    let ones = [1.0_f32; 4];
    let run = || -> ort::Result<bool> {
        let input = ort::value::TensorRef::from_array_view(([1_i64, 1, 2, 2], ones.as_slice()))?;
        let outputs = session.run(ort::inputs!["x" => input])?;
        let (_, sums) = outputs[0].try_extract_tensor::<f32>()?;
        Ok(sums.len() == 4 && sums.iter().all(|sum| (sum - 2.0).abs() < f32::EPSILON))
    };
    match { run }() {
        Ok(true) => Ok(ProbeInfo {
            backend: "coreml",
            // ONNX Runtime ships no macOS build for any other processor.
            device_name_class: "apple_silicon",
            memory_total_mib: None,
            driver_class: "onnxruntime_coreml",
            precision: PRECISION,
        }),
        _ => Err(ProbeError::ExecutionFailed),
    }
}

#[cfg(test)]
#[path = "coreml_tests.rs"]
mod tests;
