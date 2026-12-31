// Copyright (c) 2026 Torviello.
//! `CoreML` sessions for ONNX classifiers (ticket 0087). The provider ships inside
//! the ONNX Runtime library macOS builds already link. The `NeuralNetwork` format
//! lets the Neural Engine run the graph in fp16, so scores differ slightly from
//! the CPU path: it is opt-in through `accelerators.coreml`. CPU fallback inside
//! a session is disabled, so a model reported as `coreml` runs there completely.
//! The image sizes are pinned, and what was compiled is compared with the
//! processor ([`check`]) whenever it is new ([`cache`]).
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ort::environment::Environment;
use ort::ep::ExecutionProviderDispatch;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::ValueType;

use super::ImageSpec;

#[cfg(target_os = "macos")]
use super::probe::{ProbeError, ProbeInfo};

#[path = "coreml_cache.rs"]
mod cache;
#[path = "coreml_check.rs"]
mod check;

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
    /// Leaves the sizes open, as the released 1.3.0 did: the known fault, for
    /// the test that the comparison at load finds it.
    #[cfg(test)]
    pub(super) unpinned: bool,
}

impl Request {
    pub(super) fn new(asset: &Path, digest: &str, required: bool) -> Self {
        let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
        Self {
            cache_dir: asset.with_file_name(format!(".coreml-{hex}")),
            required,
            #[cfg(test)]
            unpinned: false,
        }
    }
}

/// Build the session, or say why not (a code, never a raw error or a path).
pub(super) fn session(
    environment: &Environment,
    model_id: &str,
    asset: &Path,
    request: &Request,
    image: ImageSpec,
) -> Result<Session, &'static str> {
    let compile = |dir: &Path| {
        let ImageSpec {
            channels,
            height,
            width,
        } = image;
        let pins = pins(environment, asset, [1, channels, height, width]);
        #[cfg(test)]
        let pins = if request.unpinned {
            Some(Vec::new())
        } else {
            pins
        };
        let pins = pins.ok_or("input_shape_open")?;
        build(environment, Some(dir), &pins, |mut builder| {
            builder.commit_from_file(asset)
        })
        .ok_or("provider_rejected")
    };
    obtain(environment, model_id, asset, request, image, &compile)
}

/// All but the compiling, which only macOS can do: what is kept, what was
/// judged, and the comparison with the processor.
fn obtain(
    environment: &Environment,
    model_id: &str,
    asset: &Path,
    request: &Request,
    image: ImageSpec,
    compile: &impl Fn(&Path) -> Result<Session, &'static str>,
) -> Result<Session, &'static str> {
    let started = Instant::now();
    remove_old_entries(model_id, &request.cache_dir);
    cache::sweep(&request.cache_dir);
    // The compiled graph holds these sizes, and ONNX Runtime's cache key does not.
    let cache_dir = request.cache_dir.join(format!(
        "static-{}x{}x{}",
        image.channels, image.height, image.width
    ));
    let graphs = cache::entries(&cache_dir);
    let known = cache::verdict(&cache_dir);
    let mut cache_hit = false;
    let built = match known {
        Some(cache::Verdict::Differs) => Err("answers_differ"),
        // What was judged is used; a graph that appeared with it was not.
        Some(cache::Verdict::Agrees) => compile(&cache_dir).and_then(|session| {
            cache_hit = cache::entries(&cache_dir) == graphs;
            if cache_hit {
                Ok(session)
            } else {
                anew(environment, model_id, asset, image, &cache_dir, compile)
            }
        }),
        None => anew(environment, model_id, asset, image, &cache_dir, compile),
    };
    let load_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let fallback = if request.required { "none" } else { "cpu" };
    match &built {
        Ok(_) => tracing::info!(
            event = "coreml_session_ready",
            model_id,
            cache_hit,
            load_ms,
            precision = PRECISION,
            "CoreML session ready"
        ),
        Err(reason) => tracing::warn!(
            event = "coreml_session_failed",
            model_id,
            reason,
            fallback,
            "CoreML cannot run this model"
        ),
    }
    built
}

/// Compile where nothing else is, compare, and only then put the graph in
/// place with its verdict: what is listed there is what was compared.
fn anew(
    environment: &Environment,
    model_id: &str,
    asset: &Path,
    image: ImageSpec,
    cache_dir: &Path,
    compile: &impl Fn(&Path) -> Result<Session, &'static str>,
) -> Result<Session, &'static str> {
    let work = cache::workspace(cache_dir);
    if writable(&work).is_none() {
        let full = cache::disk_full(&work);
        return Err(if full {
            "disk_full"
        } else {
            "cache_unwritable"
        });
    }
    let judged = compile(&work)
        .and_then(|mut session| {
            compare(environment, model_id, asset, &mut session, image, &work)?;
            Ok(session)
        })
        .map_err(|reason| {
            let failed = reason != "answers_differ" && cache::disk_full(&work);
            if failed { "disk_full" } else { reason }
        });
    match &judged {
        Ok(_) | Err("answers_differ") => cache::publish(&work, cache_dir),
        Err(_) => cache::discard(&work),
    }
    judged
}

/// Compare a session just compiled with the processor, and keep the result.
fn compare(
    environment: &Environment,
    model_id: &str,
    asset: &Path,
    session: &mut Session,
    image: ImageSpec,
    cache_dir: &Path,
) -> Result<(), &'static str> {
    let started = Instant::now();
    let difference = check::difference(environment, asset, session, image).ok_or("check_failed")?;
    let agrees = difference.agrees();
    let check_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    tracing::info!(
        event = "coreml_answers_checked",
        model_id,
        difference = difference.score,
        logit_difference = difference.logit,
        top_score = difference.top,
        agrees,
        check_ms,
        "compared CoreML with the processor"
    );
    cache::keep(cache_dir, agrees);
    agrees.then_some(()).ok_or("answers_differ")
}

/// Earlier versions compiled into the cache folder itself, in folders that ONNX
/// Runtime names with digits, with sizes left open. Nothing reads them now.
fn remove_old_entries(model_id: &str, cache_dir: &Path) {
    let Ok(dir) = fs::read_dir(cache_dir) else {
        return;
    };
    let old = dir.flatten().filter(|entry| {
        let name = entry.file_name();
        let digits = name
            .to_str()
            .is_some_and(|name| !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit()));
        digits && entry.file_type().is_ok_and(|kind| kind.is_dir())
    });
    let entries = old
        .filter(|entry| fs::remove_dir_all(entry.path()).is_ok())
        .count();
    if entries > 0 {
        tracing::info!(
            event = "coreml_old_cache_removed",
            model_id,
            entries,
            "removed what an earlier version compiled"
        );
    }
}

/// The names of the input's open axes, each with the size it has for one image.
/// `None` when an axis stays open: with an open height and width `CoreML` pools one
/// pixel instead of all of them, and only an axis with a name can be pinned.
fn pins(environment: &Environment, asset: &Path, sizes: [u32; 4]) -> Option<Vec<(String, i64)>> {
    let session = Session::builder(environment)
        .ok()?
        .with_optimization_level(GraphOptimizationLevel::Disable)
        .ok()?
        .commit_from_file(asset)
        .ok()?;
    let ValueType::Tensor {
        shape,
        dimension_symbols,
        ..
    } = session.inputs().first()?.dtype()
    else {
        return None;
    };
    let mut pins: Vec<(String, i64)> = Vec::new();
    for (axis, dim) in shape.iter().enumerate() {
        if *dim >= 0 {
            continue;
        }
        let name = dimension_symbols
            .get(axis)
            .filter(|name| !name.is_empty())?;
        let size = i64::from(*sizes.get(axis)?);
        if pins
            .iter()
            .any(|(other, pinned)| other == name && *pinned != size)
        {
            return None;
        }
        pins.push((name.clone(), size));
    }
    Some(pins)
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
    pins: &[(String, i64)],
    commit: impl FnOnce(ort::session::builder::SessionBuilder) -> ort::Result<Session>,
) -> Option<Session> {
    let mut builder = Session::builder(environment).ok()?;
    for (name, size) in pins {
        builder = builder.with_dimension_override(name.as_str(), *size).ok()?;
    }
    let builder = builder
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
    let mut session = build(&environment, None, &[], |mut builder| {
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

#[cfg(test)]
#[path = "coreml_flow_tests.rs"]
mod flow_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "coreml_cache_tests.rs"]
mod cache_tests;
