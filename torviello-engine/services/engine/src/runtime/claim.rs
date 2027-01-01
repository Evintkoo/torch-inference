// Copyright (c) 2026 Torviello.
//! Slots of models added and deleted while the engine runs.
use std::sync::Arc;

use tokio::sync::OwnedMutexGuard;

use super::{LoadState, ModelManager, Slot};
use crate::error::{AppError, AppResult};

/// A slot no load or unload can use until the claim is dropped.
pub struct SlotClaim {
    slot: Arc<Slot>,
    deleted: OwnedMutexGuard<bool>,
}

impl SlotClaim {
    /// The model's files changed and its entry stays: a slot as at start.
    pub fn reset(&self) {
        let mut inner = self.slot.lock();
        inner.state = LoadState::Unloaded;
        inner.error_code = None;
    }
}

impl ModelManager {
    /// Give a newly registered model its slot.
    pub(crate) fn add(&self, model_id: &str) {
        self.slots()
            .insert(model_id.to_owned(), Arc::new(Slot::new(model_id)));
    }

    /// Take a slot that is not loaded and not being loaded or unloaded.
    ///
    /// # Errors
    /// `ModelNotFound`, or `ModelBusy` when the model is in use.
    pub(crate) fn claim(&self, model_id: &str) -> AppResult<SlotClaim> {
        let slot = self.slot(model_id)?;
        // A load that already waits for the lock is next in line, so this fails.
        let deleted = Arc::clone(&slot.load_lock)
            .try_lock_owned()
            .map_err(|_| AppError::ModelBusy)?;
        if matches!(slot.state(), LoadState::Ready | LoadState::Draining) {
            return Err(AppError::ModelBusy);
        }
        Ok(SlotClaim { slot, deleted })
    }

    /// Remove a claimed slot; a load that still holds it finds no model.
    pub(crate) fn retire(&self, mut claim: SlotClaim) {
        *claim.deleted = true;
        self.slots().remove(&claim.slot.model_id);
    }
}
