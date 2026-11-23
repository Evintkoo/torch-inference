// Copyright (c) 2026 Torviello.
//! Model slot lifecycle for ENG-006 with a CPU reference adapter.
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;

use crate::asset::{AssetStore, digest_file};
use crate::config::Config;

use crate::error::{AppError, AppResult};
use crate::model::{ModelRecord, ModelRegistry};
use device::DeviceDecision;
use reference::LinearClassifier;

pub mod device;
pub mod probe;
mod reference;
#[cfg(feature = "torchscript")]
mod torchscript;

/// Reference adapter format. It is a small linear classifier, not `TorchScript`.
pub const REFERENCE_FORMAT: &str = "torviello-tensor-v1";
/// `TorchScript` format executed through libtorch on CPU.
pub const TORCHSCRIPT_FORMAT: &str = "torchscript";
/// Task names the adapters serve.
pub const TASK_CLASSIFICATION: &str = "classification";
pub const TASK_DETECTION: &str = "detection";
pub const TASK_TRANSCRIPTION: &str = "stt";
pub const TASK_TENSOR: &str = "tensor";
pub const TASK_SYNTHESIS: &str = "tts";
const MAX_INPUT_DIM: usize = 4_096;
const MAX_CLASSES: usize = 1_024;
const DRAIN_POLL_MS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadState {
    Unloaded,
    Queued,
    Loading,
    Ready,
    Draining,
    Failed,
}

impl LoadState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unloaded => "unloaded",
            Self::Queued => "queued",
            Self::Loading => "loading",
            Self::Ready => "ready",
            Self::Draining => "draining",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelSlot {
    pub model_id: String,
    pub state: LoadState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precision: Option<String>,
    pub references: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loaded_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSpec {
    pub channels: u32,
    pub height: u32,
    pub width: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct TensorInput<'a> {
    pub data: &'a [f32],
    pub shape: &'a [i64],
}

#[derive(Debug, Clone)]
pub struct TensorOutput {
    pub data: Vec<f32>,
    pub shape: Vec<i64>,
}

pub trait Runtime: Send + Sync {
    fn backend(&self) -> &'static str {
        "cpu"
    }

    fn device(&self) -> &'static str {
        "cpu"
    }

    fn format(&self) -> &'static str;

    /// Task the loaded model serves; routes refuse models of another task.
    fn task(&self) -> &'static str {
        "classification"
    }

    fn labels(&self) -> &[String];

    fn image_spec(&self) -> Option<ImageSpec> {
        None
    }

    /// Sample rate in Hz for audio models.
    fn sample_rate(&self) -> Option<u32> {
        None
    }

    /// Language an audio model transcribes.
    fn language(&self) -> Option<&str> {
        None
    }

    fn infer(&self, input: TensorInput<'_>) -> AppResult<TensorOutput>;
}

fn load_runtime(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    decision: &DeviceDecision,
) -> AppResult<Arc<dyn Runtime>> {
    match record.format.as_str() {
        REFERENCE_FORMAT => Ok(Arc::new(LinearClassifier::load(path, max_bytes)?)),
        TORCHSCRIPT_FORMAT => load_torchscript(record, path, max_bytes, decision),
        _ => Err(AppError::BackendUnavailable),
    }
}

#[cfg(feature = "torchscript")]
fn load_torchscript(
    record: &ModelRecord,
    path: &Path,
    max_bytes: u64,
    decision: &DeviceDecision,
) -> AppResult<Arc<dyn Runtime>> {
    torchscript::load(record, path, max_bytes, decision)
}

#[cfg(not(feature = "torchscript"))]
fn load_torchscript(
    _record: &ModelRecord,
    _path: &Path,
    _max_bytes: u64,
    _decision: &DeviceDecision,
) -> AppResult<Arc<dyn Runtime>> {
    Err(AppError::BackendUnavailable)
}

struct SlotInner {
    state: LoadState,
    runtime: Option<Arc<dyn Runtime>>,
    references: usize,
    loaded_at: Option<String>,
    error_code: Option<&'static str>,
}

struct Slot {
    model_id: String,
    inner: Mutex<SlotInner>,
    load_lock: tokio::sync::Mutex<()>,
}

impl Slot {
    fn new(model_id: &str) -> Self {
        Self {
            model_id: model_id.to_owned(),
            inner: Mutex::new(SlotInner {
                state: LoadState::Unloaded,
                runtime: None,
                references: 0,
                loaded_at: None,
                error_code: None,
            }),
            load_lock: tokio::sync::Mutex::new(()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, SlotInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn snapshot(&self) -> ModelSlot {
        let inner = self.lock();
        let backend = inner
            .runtime
            .as_ref()
            .map(|runtime| runtime.backend().to_owned());
        let device = inner
            .runtime
            .as_ref()
            .map(|runtime| runtime.device().to_owned());
        ModelSlot {
            model_id: self.model_id.clone(),
            state: inner.state,
            backend,
            device,
            precision: inner.runtime.as_ref().map(|_| "f32".to_owned()),
            references: inner.references,
            loaded_at: inner.loaded_at.clone(),
            error_code: inner.error_code,
        }
    }

    fn state(&self) -> LoadState {
        self.lock().state
    }

    fn fail(&self, code: &'static str) {
        let mut inner = self.lock();
        inner.state = LoadState::Failed;
        inner.runtime = None;
        inner.error_code = Some(code);
        inner.loaded_at = None;
    }
}

pub struct ModelGuard {
    slot: Arc<Slot>,
    runtime: Arc<dyn Runtime>,
}

impl ModelGuard {
    #[must_use]
    pub fn slot(&self) -> ModelSlot {
        self.slot.snapshot()
    }

    #[must_use]
    pub fn labels(&self) -> &[String] {
        self.runtime.labels()
    }

    #[must_use]
    pub fn task(&self) -> &'static str {
        self.runtime.task()
    }

    /// Refuse the request when the loaded model serves another task.
    pub fn require_task(&self, task: &str) -> AppResult<()> {
        if self.runtime.task() == task {
            Ok(())
        } else {
            Err(AppError::TaskMismatch)
        }
    }

    #[must_use]
    pub fn image_spec(&self) -> Option<ImageSpec> {
        self.runtime.image_spec()
    }

    #[must_use]
    pub fn sample_rate(&self) -> Option<u32> {
        self.runtime.sample_rate()
    }

    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.runtime.language()
    }

    pub fn infer(&self, input: TensorInput<'_>) -> AppResult<TensorOutput> {
        self.runtime.infer(input)
    }
}

impl Drop for ModelGuard {
    fn drop(&mut self) {
        let mut inner = self.slot.lock();
        inner.references = inner.references.saturating_sub(1);
    }
}

/// Probe the host and choose the device under the configured fallback policy.
/// Pure of logging so startup can pre-check it before any state is built.
///
/// # Errors
/// A [`device::Refusal`] when the policy is `fail` and the request cannot be met.
pub fn plan_device(config: &Config) -> Result<DeviceDecision, device::Refusal> {
    device::decide(
        &config.accelerators,
        probe::probe(),
        config.fallback_policy(),
    )
}

/// Log the refusal that aborts startup. Fields are codes, never paths or raw errors.
pub fn log_refusal(refusal: device::Refusal) {
    tracing::error!(
        event = "accelerator_refused",
        requested = refusal.requested,
        reason_code = refusal.reason,
        "Requested accelerator unavailable and accelerator_fallback is fail; refusing to start"
    );
}

fn log_decision(decision: &DeviceDecision) {
    if decision.selected != "cpu" {
        tracing::info!(
            event = "accelerator_probe",
            backend = decision.selected,
            device_class = decision.device_name_class,
            driver_ver_class = decision.driver_class,
            "accelerator executed the probe op"
        );
    }
    tracing::info!(
        event = "accelerator_selected",
        requested = decision.requested,
        selected = decision.selected,
        compiled = decision.compiled.join(","),
        "Device selected"
    );
    if let Some(reason_code) = decision.fallback_reason {
        tracing::warn!(
            event = "accelerator_fallback",
            requested = decision.requested,
            selected = decision.selected,
            reason_code,
            "Requested accelerator unavailable; using the fallback device"
        );
    }
}

pub struct ModelManager {
    slots: Mutex<HashMap<String, Arc<Slot>>>,
    assets: Arc<AssetStore>,
    registry: Arc<ModelRegistry>,
    max_loaded: usize,
    drain_timeout: Duration,
    decision: DeviceDecision,
}

impl ModelManager {
    /// Plan the device, log the outcome once, and refuse when the policy says so.
    ///
    /// # Errors
    /// `BackendUnavailable` when `accelerator_fallback = fail` and the requested
    /// accelerator cannot be used (logged as `accelerator_refused`).
    pub fn new(
        config: &Config,
        assets: Arc<AssetStore>,
        registry: Arc<ModelRegistry>,
    ) -> AppResult<Self> {
        tracing::debug!(step = "plan.decide", "planning the accelerator");
        let decision = match plan_device(config) {
            Ok(decision) => decision,
            Err(refusal) => {
                log_refusal(refusal);
                return Err(AppError::BackendUnavailable);
            }
        };
        log_decision(&decision);
        let slots = registry
            .all()
            .iter()
            .map(|record| (record.id.clone(), Arc::new(Slot::new(&record.id))))
            .collect();
        Ok(Self {
            slots: Mutex::new(slots),
            assets,
            registry,
            max_loaded: config.max_loaded_models,
            drain_timeout: Duration::from_millis(config.download_timeout_ms),
            decision,
        })
    }

    /// Device chosen at startup, with the reason when it is not the one asked for.
    #[must_use]
    pub fn device_decision(&self) -> &DeviceDecision {
        &self.decision
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<String, Arc<Slot>>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn slot(&self, model_id: &str) -> AppResult<Arc<Slot>> {
        crate::model::validate_model_id(model_id)?;
        self.slots()
            .get(model_id)
            .cloned()
            .ok_or(AppError::ModelNotFound)
    }

    pub fn slot_state(&self, model_id: &str) -> AppResult<ModelSlot> {
        Ok(self.slot(model_id)?.snapshot())
    }

    pub fn loaded_models(&self) -> usize {
        self.slots()
            .values()
            .filter(|slot| slot.state() == LoadState::Ready)
            .count()
    }

    /// Backend reported by an actually loaded runtime, not the configured
    /// preference. `None` means no model is serving traffic.
    #[must_use]
    pub fn loaded_backend(&self) -> Option<String> {
        self.slots()
            .values()
            .find(|slot| slot.state() == LoadState::Ready)
            .and_then(|slot| {
                slot.lock()
                    .runtime
                    .as_ref()
                    .map(|runtime| runtime.backend().to_owned())
            })
    }

    pub async fn load(&self, model_id: &str) -> AppResult<ModelSlot> {
        let slot = self.slot(model_id)?;
        {
            let mut inner = slot.lock();
            if inner.state == LoadState::Unloaded {
                inner.state = LoadState::Queued;
            }
        }
        let _load = slot.load_lock.lock().await;
        if slot.state() == LoadState::Ready {
            return Ok(slot.snapshot());
        }
        if self.max_loaded > 0 && self.loaded_models() >= self.max_loaded {
            slot.fail("model.capacity_exceeded");
            return Err(AppError::CapacityExceeded);
        }
        let (path, manifest) = match self.assets.ready_asset(model_id) {
            Ok(asset) => asset,
            Err(error) => {
                slot.fail(error.code());
                return Err(error);
            }
        };
        let record = self
            .registry
            .find(model_id)
            .ok_or(AppError::ModelNotFound)?
            .clone();
        {
            let mut inner = slot.lock();
            inner.state = LoadState::Loading;
            inner.error_code = None;
        }
        let max_bytes = self.assets.max_bytes();
        let decision = self.decision.clone();
        let loaded = tokio::task::spawn_blocking(move || -> AppResult<Arc<dyn Runtime>> {
            let (digest, _) = digest_file(&path)?;
            if digest != manifest.digest {
                return Err(AppError::DigestMismatch);
            }
            load_runtime(&record, &path, max_bytes, &decision)
        })
        .await
        .map_err(|_| AppError::Internal)?;
        match loaded {
            Ok(runtime) => {
                let mut inner = slot.lock();
                inner.state = LoadState::Ready;
                inner.runtime = Some(runtime);
                inner.loaded_at = Some(now_rfc3339());
                drop(inner);
                Ok(slot.snapshot())
            }
            Err(error) => {
                slot.fail(error.code());
                Err(error)
            }
        }
    }

    pub async fn unload(&self, model_id: &str) -> AppResult<ModelSlot> {
        let slot = self.slot(model_id)?;
        let _load = slot.load_lock.lock().await;
        match slot.state() {
            LoadState::Unloaded => return Ok(slot.snapshot()),
            LoadState::Ready => {}
            LoadState::Failed => {
                slot.fail(slot.snapshot().error_code.unwrap_or("model.not_ready"));
                return Ok(slot.snapshot());
            }
            LoadState::Queued | LoadState::Loading | LoadState::Draining => {
                return Err(AppError::ModelBusy);
            }
        }
        slot.lock().state = LoadState::Draining;
        let deadline = tokio::time::Instant::now() + self.drain_timeout;
        loop {
            if slot.lock().references == 0 {
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                slot.lock().state = LoadState::Ready;
                return Err(AppError::ModelBusy);
            }
            tokio::time::sleep(Duration::from_millis(DRAIN_POLL_MS)).await;
        }
        let mut inner = slot.lock();
        inner.runtime = None;
        inner.state = LoadState::Unloaded;
        inner.loaded_at = None;
        drop(inner);
        Ok(slot.snapshot())
    }

    pub fn acquire(&self, model_id: &str) -> AppResult<ModelGuard> {
        let slot = self.slot(model_id)?;
        let mut inner = slot.lock();
        if inner.state != LoadState::Ready {
            return Err(AppError::ModelNotReady);
        }
        let runtime = inner.runtime.clone().ok_or(AppError::ModelNotReady)?;
        inner.references = inner.references.saturating_add(1);
        drop(inner);
        Ok(ModelGuard { slot, runtime })
    }
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

#[cfg(test)]
mod tests;
