// Copyright (c) 2026 Torviello.
//! Adding and deleting models in a running engine (ENG-025).
//!
//! Lock order: the registry's change lock, then the model's slot (never waited
//! for), then the download jobs. A load holds only its slot and a download only
//! the jobs, so neither can deadlock with this.
use std::sync::Arc;

use crate::acquisition::Acquisition;
use crate::asset::{AssetStore, Import};
use crate::error::{AppError, AppResult};
use crate::model::{ModelRecord, validate_model_id};
use crate::registration::{Registered, SharedRegistry};
use crate::runtime::ModelManager;

/// The parts of a running engine that know a model by its id.
pub struct Parts {
    pub registry: Arc<SharedRegistry>,
    pub assets: Arc<AssetStore>,
    pub acquisition: Arc<Acquisition>,
    pub models: Arc<ModelManager>,
}

/// Register `record`, importing `import_file` when the model has no files yet;
/// for a model that has them it is ignored and the file stays where it is.
/// The files are written first and the user file last.
///
/// # Errors
/// As [`SharedRegistry::check`] and [`AssetStore::check_import`]; `ModelBusy` or
/// `DownloadInProgress` when files would be added to a model in use.
pub async fn register(
    parts: &Parts,
    record: ModelRecord,
    import_file: Option<String>,
) -> AppResult<Registered> {
    let _changes = parts.registry.changes().await;
    let known = parts.registry.check(&record)?;
    let mut import = match import_file {
        Some(name) if known == Registered::Added || !parts.assets.is_ready(&record.id) => {
            Some(check_import(parts, name, &record).await?)
        }
        _ => None,
    };
    if known == Registered::Unchanged {
        if let Some(mut import) = import {
            let slot = parts.models.claim(&record.id)?;
            let mut jobs = parts.acquisition.claim(&record.id).await?;
            parts.assets.activate_import(&mut import, &record.id)?;
            import.keep();
            // A load or a download that failed before is no longer the answer.
            slot.reset();
            parts.acquisition.forget(&mut jobs, &record.id).await;
        }
        return Ok(known);
    }
    // Leftovers of an earlier model of this id must not pass for this one's.
    parts.assets.disown(&record.id)?;
    if let Some(import) = &mut import {
        parts.assets.activate_import(import, &record.id)?;
    }
    let id = record.id.clone();
    // A failed save drops the import, which puts the file back.
    let added = parts.registry.register(record)?;
    if let Some(import) = import {
        import.keep();
    }
    parts.models.add(&id);
    Ok(added)
}

/// Hashing a large file belongs off the request threads.
async fn check_import(parts: &Parts, name: String, record: &ModelRecord) -> AppResult<Import> {
    let assets = Arc::clone(&parts.assets);
    let (id, digest) = (record.id.clone(), record.content_hash.clone());
    tokio::task::spawn_blocking(move || assets.check_import(&name, &id, &digest))
        .await
        .map_err(|_| AppError::Internal)?
}

/// Delete a user's model, or the files of a shipped one. The user file is
/// rewritten first and the files are removed last.
///
/// # Errors
/// `ModelNotFound`; `ModelBusy` while loaded, loading or unloading;
/// `DownloadInProgress` while downloading.
pub async fn delete(parts: &Parts, id: &str) -> AppResult<()> {
    validate_model_id(id)?;
    let _changes = parts.registry.changes().await;
    if parts.registry.snapshot().find(id).is_none() {
        return Err(AppError::ModelNotFound);
    }
    let slot = parts.models.claim(id)?;
    let mut jobs = parts.acquisition.claim(id).await?;
    parts.registry.remove(id)?;
    if parts.registry.is_shipped(id) {
        parts.acquisition.forget(&mut jobs, id).await;
        parts.assets.remove_model(id)?;
        slot.reset();
        Ok(())
    } else {
        parts.models.retire(slot);
        parts.acquisition.forget(&mut jobs, id).await;
        parts.assets.remove_model(id)
    }
}

#[cfg(test)]
mod race_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
