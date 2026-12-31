// Copyright (c) 2026 Torviello.
//! Model slot lifecycle for ENG-006 with a CPU reference adapter.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::api::classify::prep::ImagePrep;
use crate::asset::AssetStore;
use crate::asset::variant::ModelVariant;
use crate::config::{Config, OnnxSessions};
use crate::error::{AppError, AppResult};
use crate::model::ModelRecord;
use crate::registration::SharedRegistry;
use device::DeviceDecision;
use layout::InputLayout;
use plan::log_decision;
pub use plan::{log_refusal, plan_device};

pub mod batch;
mod claim;
#[cfg(feature = "onnx")]
mod coreml;
#[cfg(feature = "onnx")]
mod detr;
pub mod device;
mod freeze;
#[cfg(feature = "onnx")]
mod head;
pub mod layout;
mod loader;
#[cfg(feature = "onnx")]
mod onnx;
pub mod output;
mod plan;
pub mod pool;
pub mod prepare;
pub mod probe;
mod reference;
#[cfg(feature = "onnx")]
mod sessions;
mod state;
#[cfg(feature = "torchscript")]
mod torchscript;
mod types;
mod variant;

pub use claim::SlotClaim;
pub use state::LoadState;
pub use types::{
    DetectorOutput, ImageSpec, ModelSlot, ONNX_FORMAT, REFERENCE_FORMAT, Runtime,
    TASK_CLASSIFICATION, TASK_DETECTION, TASK_SYNTHESIS, TASK_TENSOR, TASK_TRANSCRIPTION,
    TORCHSCRIPT_FORMAT, TensorInput, TensorOutput,
};

const MAX_INPUT_DIM: usize = 4_096;
const MAX_CLASSES: usize = 1_024;
const DRAIN_POLL_MS: u64 = 10;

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
    /// Held by a load, an unload or a deletion; true once the model is deleted.
    load_lock: Arc<tokio::sync::Mutex<bool>>,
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
            load_lock: Arc::default(),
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
            precision: inner.runtime.as_ref().map(|runtime| {
                // CoreML computes in half precision.
                let coreml = runtime.backend() == "coreml";
                if coreml { "f16" } else { "f32" }.to_owned()
            }),
            references: inner.references,
            loaded_at: inner.loaded_at.clone(),
            error_code: inner.error_code,
        }
    }

    fn state(&self) -> LoadState {
        self.lock().state
    }

    /// What the load's task brought back.
    fn settle(
        &self,
        joined: Result<AppResult<Arc<dyn Runtime>>, tokio::task::JoinError>,
    ) -> AppResult<ModelSlot> {
        // A panic in the task is a failure like any other: the slot says so.
        match joined.unwrap_or(Err(AppError::Internal)) {
            Ok(runtime) => {
                let mut inner = self.lock();
                inner.state = LoadState::Ready;
                inner.runtime = Some(runtime);
                inner.loaded_at = Some(now_rfc3339());
                drop(inner);
                Ok(self.snapshot())
            }
            Err(error) => {
                self.fail("open", error.code());
                Err(error)
            }
        }
    }

    fn fail(&self, stage: &'static str, code: &'static str) {
        let mut inner = self.lock();
        // Once per failure: an unload of a failed slot sets the code again.
        if inner.state != LoadState::Failed {
            tracing::warn!(
                event = "model_load_failed",
                model_id = %self.model_id,
                stage,
                error_code = code,
                "the model could not be loaded"
            );
        }
        inner.state = LoadState::Failed;
        inner.runtime = None;
        inner.error_code = Some(code);
        inner.loaded_at = None;
    }
}

pub struct ModelGuard {
    slot: Arc<Slot>,
    runtime: Arc<dyn Runtime>,
    scaled_jpeg: bool,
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
    pub fn image_prep(&self) -> &ImagePrep {
        self.runtime.image_prep()
    }

    #[must_use]
    pub fn suppresses_overlaps(&self) -> bool {
        self.runtime.suppresses_overlaps()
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

    /// The backend this guard's runtime executes on. Read from the runtime
    /// the guard holds, so it takes no slot lock and builds no snapshot.
    #[must_use]
    pub fn backend(&self) -> &'static str {
        self.runtime.backend()
    }

    #[must_use]
    pub fn input_layout(&self) -> InputLayout {
        self.runtime.input_layout()
    }

    /// `inference_scaled_jpeg`: large JPEGs may be opened at a reduced size.
    #[must_use]
    pub const fn scaled_jpeg(&self) -> bool {
        self.scaled_jpeg
    }
}

impl Drop for ModelGuard {
    fn drop(&mut self) {
        let mut inner = self.slot.lock();
        inner.references = inner.references.saturating_sub(1);
    }
}

pub struct ModelManager {
    slots: Mutex<HashMap<String, Arc<Slot>>>,
    assets: Arc<AssetStore>,
    registry: Arc<SharedRegistry>,
    max_loaded: usize,
    drain_timeout: Duration,
    decision: DeviceDecision,
    /// ONNX Runtime threads per session, and sessions per model.
    onnx_threads: (usize, OnnxSessions),
    variant: ModelVariant,
    layout: InputLayout,
    freeze_at_load: bool,
    digest_cache: bool,
    scaled_jpeg: bool,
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
        registry: Arc<SharedRegistry>,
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
            .snapshot()
            .all()
            .iter()
            .map(|record| (record.id.clone(), Arc::new(Slot::new(&record.id))))
            .collect();
        Ok(Self {
            slots: Mutex::new(slots),
            assets,
            registry,
            max_loaded: config.max_loaded_models,
            // What unload waits for are requests in flight, which end by this limit.
            drain_timeout: Duration::from_millis(config.timeout_ms),
            decision,
            onnx_threads: (config.inference_intra_threads, config.onnx_sessions()),
            variant: config.model_variant,
            layout: config.inference_input_layout,
            freeze_at_load: config.freeze_at_load,
            digest_cache: config.digest_cache,
            scaled_jpeg: config.inference_scaled_jpeg,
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
        let deleted = slot.load_lock.lock().await;
        if *deleted {
            return Err(AppError::ModelNotFound);
        }
        if slot.state() == LoadState::Ready {
            return Ok(slot.snapshot());
        }
        if self.max_loaded > 0 && self.loaded_models() >= self.max_loaded {
            slot.fail("capacity", "model.capacity_exceeded");
            return Err(AppError::CapacityExceeded);
        }
        let (path, manifest, served) =
            match self.assets.ready_variant(model_id, self.variant.as_str()) {
                Ok(asset) => asset,
                Err(error) => {
                    slot.fail("asset", error.code());
                    return Err(error);
                }
            };
        let record = self
            .registry
            .snapshot()
            .find(model_id)
            .ok_or(AppError::ModelNotFound)?
            .clone();
        if record.resample.is_some() && !cfg!(feature = "turbojpeg") {
            let reason = "resample = \"pillow\" needs a build with the turbojpeg feature";
            tracing::error!(
                event = "resample_unavailable",
                model_id = %record.id,
                reason,
                "this build cannot prepare pictures as the model asks"
            );
            let error = AppError::BackendRefused(reason);
            slot.fail("options", error.code());
            return Err(error);
        }
        {
            let mut inner = slot.lock();
            inner.state = LoadState::Loading;
            inner.error_code = None;
        }
        let max_bytes = self.assets.max_bytes();
        let decision = self.decision.clone();
        let (threads, layout, variant) = (self.onnx_threads, self.layout, self.variant.as_str());
        let freeze = self.freeze_at_load && record.format == TORCHSCRIPT_FORMAT;
        let (assets, reuse) = (Arc::clone(&self.assets), self.digest_cache);
        let loaded = tokio::task::spawn_blocking(move || -> AppResult<Arc<dyn Runtime>> {
            let (digest, _) = assets.digest_for_load(&path, &record.id, reuse)?;
            variant::verify(&record.id, variant, &served, &digest, &manifest.digest)?;
            let path = if freeze {
                freeze::frozen_copy(&record.id, &path, &digest)?
            } else {
                path
            };
            loader::load_runtime(
                &record,
                &path,
                max_bytes,
                &decision,
                (threads, layout),
                &digest,
            )
        })
        .await;
        slot.settle(loaded)
    }

    pub async fn unload(&self, model_id: &str) -> AppResult<ModelSlot> {
        let slot = self.slot(model_id)?;
        let deleted = slot.load_lock.lock().await;
        if *deleted {
            return Err(AppError::ModelNotFound);
        }
        match slot.state() {
            LoadState::Unloaded => return Ok(slot.snapshot()),
            LoadState::Ready => {}
            LoadState::Failed => {
                // Sets the code again; a failed slot writes no second line.
                let code = slot.snapshot().error_code.unwrap_or("model.not_ready");
                slot.fail("unload", code);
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
        Ok(ModelGuard {
            slot,
            runtime,
            scaled_jpeg: self.scaled_jpeg,
        })
    }
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

#[cfg(test)]
#[path = "runtime/claim_tests.rs"]
mod claim_tests;
#[cfg(test)]
#[path = "runtime/manager_tests.rs"]
mod manager_tests;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
