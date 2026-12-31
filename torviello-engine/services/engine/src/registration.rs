// Copyright (c) 2026 Torviello.
//! The registry of a running engine: the shipped file plus the models added over
//! the API, which are kept in `<model_root>/user-models.toml`.
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use serde::Serialize;

use crate::asset::create_anew;
use crate::error::{AppError, AppResult};
use crate::model::{ModelRecord, ModelRegistry, Origin, refusal};

pub const USER_FILE: &str = "user-models.toml";

/// What [`SharedRegistry::register`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registered {
    Added,
    /// The same descriptor was already there.
    Unchanged,
}

#[derive(Default)]
pub struct SharedRegistry {
    current: RwLock<Arc<ModelRegistry>>,
    /// The entries of the user file; its lock serialises the writes.
    user: Mutex<Vec<ModelRecord>>,
    shipped: Arc<ModelRegistry>,
    path: Option<PathBuf>,
    /// Held by a whole registration or deletion, file work included.
    changes: tokio::sync::Mutex<()>,
}

/// A registry that is only read: without a user file every change is refused.
impl From<ModelRegistry> for SharedRegistry {
    fn from(shipped: ModelRegistry) -> Self {
        let shipped = Arc::new(shipped);
        Self {
            current: RwLock::new(Arc::clone(&shipped)),
            shipped,
            ..Self::default()
        }
    }
}

#[derive(Serialize)]
struct UserFile<'a> {
    models: &'a [ModelRecord],
}

impl SharedRegistry {
    /// Read the shipped file and, when there is one, the user file in `model_root`.
    ///
    /// # Errors
    /// `InvalidInput` when either file cannot be read or holds a refused entry:
    /// the user's models are never dropped silently.
    pub fn open(shipped: &Path, model_root: &Path) -> AppResult<Self> {
        let shipped = ModelRegistry::from_path(shipped)?;
        let path = model_root.join(USER_FILE);
        let user = match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            _ => ModelRegistry::read(&path, Origin::User)?.all().to_vec(),
        };
        for record in &user {
            // A later release may ship an id the user had taken: the shipped
            // entry is served, the user's stays in their file.
            if shipped.find(&record.id).is_some() {
                tracing::warn!(
                    event = "registry_entry_shadowed",
                    model_id = %record.id,
                    "a user model has the id of a shipped model and is not served"
                );
            }
        }
        let current = merged(&shipped, &user);
        Ok(Self {
            current: RwLock::new(current),
            user: Mutex::new(user),
            shipped: Arc::new(shipped),
            path: Some(path),
            changes: tokio::sync::Mutex::new(()),
        })
    }

    /// The registry as it is now. A request takes one and keeps it.
    #[must_use]
    pub fn snapshot(&self) -> Arc<ModelRegistry> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether the shipped file defines `id`; such an entry is never removed.
    #[must_use]
    pub fn is_shipped(&self, id: &str) -> bool {
        self.shipped.find(id).is_some()
    }

    /// Wait for the other registrations and deletions to finish.
    pub(crate) async fn changes(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.changes.lock().await
    }

    /// Whether registering `record` would add it, checked without changing anything.
    ///
    /// # Errors
    /// `Refused` for an entry the rules refuse; `ModelExists` for an id that has
    /// another descriptor, or differs from a registered one only in letter case
    /// (such a pair would share one folder).
    pub fn check(&self, record: &ModelRecord) -> AppResult<Registered> {
        let registry = self.snapshot();
        if let Some(existing) = registry.find(&record.id) {
            // What the API cannot say is not part of the comparison.
            let mut known = existing.clone();
            known.source_url.clone_from(&record.source_url);
            known.description.clone_from(&record.description);
            known.size_bytes = record.size_bytes;
            return if known == *record {
                Ok(Registered::Unchanged)
            } else {
                Err(AppError::ModelExists)
            };
        }
        if let Some(reason) = refusal(record, Origin::User) {
            return Err(AppError::Refused(reason.to_owned()));
        }
        let clash = |known: &ModelRecord| known.id.eq_ignore_ascii_case(&record.id);
        if registry.all().iter().any(clash) {
            return Err(AppError::ModelExists);
        }
        Ok(Registered::Added)
    }

    /// Add `record` to the user file, then to the registry.
    ///
    /// # Errors
    /// As [`Self::check`]; `Internal` when the file cannot be written, and then
    /// nothing has changed.
    pub fn register(&self, record: ModelRecord) -> AppResult<Registered> {
        let mut user = self.user.lock().unwrap_or_else(PoisonError::into_inner);
        if self.check(&record)? == Registered::Unchanged {
            return Ok(Registered::Unchanged);
        }
        let mut next = user.clone();
        next.push(record);
        self.publish(&mut user, next)?;
        Ok(Registered::Added)
    }

    /// Remove a user's entry. A shipped entry stays as it is.
    ///
    /// # Errors
    /// `ModelNotFound` for an unknown id; `Internal` when the file cannot be
    /// written, and then nothing has changed.
    pub fn remove(&self, id: &str) -> AppResult<()> {
        let mut user = self.user.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_shipped(id) {
            return Ok(());
        }
        let mut next = user.clone();
        next.retain(|record| record.id != id);
        if next.len() == user.len() {
            return Err(AppError::ModelNotFound);
        }
        self.publish(&mut user, next)
    }

    fn publish(&self, user: &mut Vec<ModelRecord>, next: Vec<ModelRecord>) -> AppResult<()> {
        let path = self.path.as_deref().ok_or(AppError::Internal)?;
        write(path, &next).map_err(|error| {
            let reason = error.kind();
            tracing::error!(
                event = "user_registry_unwritable",
                %reason,
                "the user models could not be saved"
            );
            AppError::Internal
        })?;
        let current = merged(&self.shipped, &next);
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = current;
        *user = next;
        Ok(())
    }
}

fn merged(shipped: &ModelRegistry, user: &[ModelRecord]) -> Arc<ModelRegistry> {
    let mut all = shipped.all().to_vec();
    all.extend(
        user.iter()
            .filter(|record| shipped.find(&record.id).is_none())
            .cloned(),
    );
    Arc::new(ModelRegistry::from_records(all))
}

/// Write beside the file, sync, then rename over it: a crash keeps one of the two.
fn write(path: &Path, models: &[ModelRecord]) -> std::io::Result<()> {
    let text = toml::to_string(&UserFile { models }).map_err(std::io::Error::other)?;
    let temporary = path.with_extension("toml.tmp");
    let mut file = create_anew(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
#[path = "registration_tests.rs"]
mod tests;
