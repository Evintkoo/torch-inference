// Copyright (c) 2026 Torviello.
//! Files that enter and leave the store when a model is added or deleted.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::guard::reject_symlink_components;
use super::{ASSET_FILE, AssetStore, MANIFEST_FILE, Manifest, STAGING_DIR, digest_asset};
use crate::error::{AppError, AppResult};

/// Where a user's files are put to be registered.
pub const IMPORT_DIR: &str = "import";

/// A file taken from the import folder. The engine holds it under a name of its
/// own, and dropping this puts it back unless [`Import::keep`] was called. When
/// a newer file has its name by then, the held one is deleted.
pub struct Import {
    store: AssetStore,
    model_id: String,
    /// The name it was offered under.
    source: PathBuf,
    /// Where the file is now; `None` once it is kept.
    held: Option<PathBuf>,
    /// Whether it was moved into the model's folder.
    installed: bool,
    digest: String,
    size_bytes: u64,
}

impl Import {
    /// The file stays where it was put.
    pub fn keep(mut self) {
        self.held = None;
    }
}

impl Drop for Import {
    fn drop(&mut self) {
        let Some(held) = self.held.take() else { return };
        if self.installed {
            // A failure is logged there, and the file still has to go back.
            let _ = self.store.disown(&self.model_id);
        }
        if let Err(error) = put_back(&held, &self.source) {
            tracing::error!(
                event = "import_not_returned",
                model_id = %self.model_id,
                reason = %error.kind(),
                "a refused import stayed in the staging folder"
            );
        }
        if self.installed
            && let Ok(directory) = self.store.model_dir(&self.model_id)
        {
            // Only an empty folder goes: whatever else is there was not put there now.
            let _ = fs::remove_dir(directory);
        }
    }
}

/// Give a refused file its name back. A rename would replace a newer file that
/// took the name meanwhile, so that case drops the refused file instead.
fn put_back(held: &Path, name: &Path) -> io::Result<()> {
    let linked = match fs::hard_link(held, name) {
        Ok(()) => return fs::remove_file(held),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(error),
        // This file system has no hard links.
        Err(_) => copy_to_free_name(held, name),
    };
    match linked {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            tracing::warn!(
                event = "import_dropped",
                "a newer file has the name of the refused import, which is deleted"
            );
            fs::remove_file(held)
        }
        other => other,
    }
}

fn copy_to_free_name(held: &Path, name: &Path) -> io::Result<()> {
    let mut to = fs::File::options()
        .write(true)
        .create_new(true)
        .open(name)?;
    let copied = fs::File::open(held).and_then(|mut from| io::copy(&mut from, &mut to));
    if let Err(error) = copied {
        // Ours: `create_new` made it.
        let _ = fs::remove_file(name);
        return Err(error);
    }
    fs::remove_file(held)
}

/// Locked by every engine that runs on the folder.
const OWNERS_FILE: &str = ".owners";

/// Without the lock nothing was removed, or nothing stops a later start from
/// removing this engine's files.
fn unclaimed(step: &str) {
    tracing::warn!(
        event = "staging_not_claimed",
        step,
        "the staging folder is not locked"
    );
}

fn remove_parts(staging: &Path) {
    let Ok(entries) = fs::read_dir(staging) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path
            .extension()
            .is_some_and(|extension| extension == "part")
        {
            match fs::remove_file(&path) {
                Ok(()) => tracing::info!(event = "staging_leftover_removed"),
                Err(error) => tracing::warn!(
                    event = "staging_leftover_kept",
                    reason = %error.kind(),
                    "a file of an earlier run could not be removed"
                ),
            }
        }
    }
}

fn refused(reason: &str) -> AppError {
    AppError::Refused(reason.to_owned())
}

impl AssetStore {
    /// Take this folder's staging for the life of the store. The first engine on
    /// the folder also removes the files that earlier runs left there; while
    /// another one is running, they may be its own and stay.
    pub fn claim_staging(&self) {
        let staging = self.root().join(STAGING_DIR);
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(staging.join(OWNERS_FILE));
        let Ok(lock) = lock else {
            return unclaimed("open");
        };
        if lock.try_lock().is_ok() {
            remove_parts(&staging);
            // Nothing of ours is in staging yet, so the gap before the shared
            // lock costs nothing.
            if lock.unlock().is_err() {
                return unclaimed("unlock");
            }
        }
        if lock.lock_shared().is_err() {
            return unclaimed("lock");
        }
        let _ = self.owner.set(Arc::new(lock));
    }

    /// Create the import folder.
    ///
    /// # Errors
    /// `Unavailable` when it cannot be created.
    pub fn prepare_import_dir(&self) -> AppResult<()> {
        fs::create_dir_all(self.root().join(IMPORT_DIR)).map_err(|_| AppError::Unavailable)
    }

    /// Take `import/<name>` and check it against the size limit and `expected`.
    /// The file is moved first, so what is checked is what gets installed. A
    /// refusal puts it back.
    ///
    /// # Errors
    /// `Refused` for a name that is not a plain file name, a missing file or a
    /// wrong digest; `PathOutsideRoot` for a symbolic link; `ModelTooLarge`;
    /// `Internal` when the file cannot be moved.
    pub fn check_import(&self, name: &str, model_id: &str, expected: &str) -> AppResult<Import> {
        self.check_import_between(name, model_id, expected, |_| {})
    }

    /// [`Self::check_import`] with a step run on the taken file just before it
    /// is hashed, so a test can act at that moment.
    fn check_import_between(
        &self,
        name: &str,
        model_id: &str,
        expected: &str,
        between: impl FnOnce(&Path),
    ) -> AppResult<Import> {
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', '\0']) {
            return Err(refused(
                "import_file must be a plain file name in the import folder",
            ));
        }
        let relative = Path::new(IMPORT_DIR).join(name);
        reject_symlink_components(self.root(), &relative)?;
        let source = self.root().join(relative);
        let not_a_file = || refused("import_file is not a file in the import folder");
        let offered = fs::symlink_metadata(&source)
            .ok()
            .filter(fs::Metadata::is_file)
            .ok_or_else(not_a_file)?;
        // Refused without moving it; the size that counts is the hashed one.
        if offered.len() > self.max_bytes() {
            return Err(AppError::ModelTooLarge);
        }
        let held = self.staging_path(&format!("import-{}", uuid::Uuid::new_v4().simple()))?;
        fs::rename(&source, &held).map_err(|_| AppError::Internal)?;
        // From here on every return drops `import`, which puts the file back.
        let mut import = Import {
            store: self.clone(),
            model_id: model_id.to_owned(),
            source,
            held: Some(held.clone()),
            installed: false,
            digest: String::new(),
            size_bytes: 0,
        };
        // A link may have taken the name between the look and the move.
        if !fs::symlink_metadata(&held).is_ok_and(|taken| taken.is_file()) {
            return Err(not_a_file());
        }
        between(&held);
        let (digest, size_bytes) = digest_asset(&held, model_id, "commit")?;
        if size_bytes > self.max_bytes() {
            return Err(AppError::ModelTooLarge);
        }
        if digest != expected {
            return Err(refused("import_file does not match asset_digest"));
        }
        import.digest = digest;
        import.size_bytes = size_bytes;
        Ok(import)
    }

    /// Move a checked import to where a download would put it, with its manifest.
    ///
    /// # Errors
    /// `Internal` when the files cannot be written; `PathOutsideRoot` when a
    /// link stands where the file goes.
    pub fn activate_import(&self, import: &mut Import, model_id: &str) -> AppResult<Manifest> {
        let from = import.held.clone().ok_or(AppError::Internal)?;
        let directory = self.model_dir(model_id)?;
        let result = self.activate(&from, model_id, import.digest.clone(), import.size_bytes);
        // A failure can leave it where it was, in the temporary file or in place.
        if fs::symlink_metadata(&from).is_err() {
            let temporary = directory.join("asset.bin.tmp");
            import.held = Some(if fs::symlink_metadata(&temporary).is_ok() {
                temporary
            } else {
                directory.join(ASSET_FILE)
            });
            import.installed = true;
        }
        result
    }

    /// Remove a model's manifest, so files left in its folder are not taken for
    /// a ready model.
    ///
    /// # Errors
    /// `Internal` when the manifest is there and cannot be removed.
    pub fn disown(&self, model_id: &str) -> AppResult<()> {
        let removed = fs::remove_file(self.model_dir(model_id)?.join(MANIFEST_FILE));
        self.removals.fetch_add(1, Ordering::SeqCst);
        self.forget(model_id);
        Self::reported(model_id, removed)
    }

    /// Delete a model's folder, manifest first so it stops being ready at once,
    /// and forget what was remembered about it.
    ///
    /// # Errors
    /// `PathOutsideRoot` for a folder that is a symbolic link; `Internal` when a
    /// file cannot be removed.
    pub fn remove_model(&self, model_id: &str) -> AppResult<()> {
        let directory = self.model_dir(model_id)?;
        self.disown(model_id)?;
        let removed = fs::remove_dir_all(&directory);
        if let Ok(mut digests) = self.digests.write() {
            digests.retain(|path, _| !path.starts_with(&directory));
        }
        Self::reported(model_id, removed)
    }

    /// A file that was never there is already removed.
    fn reported(model_id: &str, removed: std::io::Result<()>) -> AppResult<()> {
        match removed {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                tracing::error!(
                    event = "model_files_not_removed",
                    model_id,
                    reason = %error.kind(),
                    "model files could not be removed"
                );
                Err(AppError::Internal)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod tests;
