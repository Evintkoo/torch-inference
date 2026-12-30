// Copyright (c) 2026 Torviello.
//! Files that enter and leave the store when a model is added or deleted.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use super::guard::reject_symlink_components;
use super::{ASSET_FILE, AssetStore, MANIFEST_FILE, Manifest, digest_asset};
use crate::error::{AppError, AppResult};

/// Where a user's files are put to be registered.
pub const IMPORT_DIR: &str = "import";

/// A file in the import folder that has the size and digest it must have.
pub struct Import {
    source: PathBuf,
    digest: String,
    size_bytes: u64,
}

fn refused(reason: &str) -> AppError {
    AppError::Refused(reason.to_owned())
}

impl AssetStore {
    /// Create the import folder.
    ///
    /// # Errors
    /// `Unavailable` when it cannot be created.
    pub fn prepare_import_dir(&self) -> AppResult<()> {
        fs::create_dir_all(self.root().join(IMPORT_DIR)).map_err(|_| AppError::Unavailable)
    }

    /// Check `import/<name>` against the size limit and `expected`. Changes nothing.
    ///
    /// # Errors
    /// `Refused` for a name that is not a plain file name, a missing file or a
    /// wrong digest; `PathOutsideRoot` for a symbolic link; `ModelTooLarge`.
    pub fn check_import(&self, name: &str, model_id: &str, expected: &str) -> AppResult<Import> {
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', '\0']) {
            return Err(refused(
                "import_file must be a plain file name in the import folder",
            ));
        }
        let relative = Path::new(IMPORT_DIR).join(name);
        reject_symlink_components(self.root(), &relative)?;
        let source = self.root().join(relative);
        let metadata = fs::metadata(&source)
            .ok()
            .filter(fs::Metadata::is_file)
            .ok_or_else(|| refused("import_file is not a file in the import folder"))?;
        if metadata.len() > self.max_bytes() {
            return Err(AppError::ModelTooLarge);
        }
        let (digest, size_bytes) = digest_asset(&source, model_id, "commit")?;
        if digest != expected {
            return Err(refused("import_file does not match asset_digest"));
        }
        Ok(Import {
            source,
            digest,
            size_bytes,
        })
    }

    /// Move a checked import to where a download would put it, with its manifest.
    ///
    /// # Errors
    /// `Internal` when the files cannot be written; the import file is put back.
    pub fn activate_import(&self, import: &Import, model_id: &str) -> AppResult<Manifest> {
        self.activate(
            &import.source,
            model_id,
            import.digest.clone(),
            import.size_bytes,
        )
        .inspect_err(|_| self.undo_import(import, model_id))
    }

    /// Put an activated file back into the import folder.
    pub fn undo_import(&self, import: &Import, model_id: &str) {
        let Ok(directory) = self.model_dir(model_id) else {
            return;
        };
        for name in [ASSET_FILE, "asset.bin.tmp"] {
            let _ = fs::rename(directory.join(name), &import.source);
        }
        let _ = self.disown(model_id);
        // Only an empty folder goes: whatever else is there was not put there now.
        let _ = fs::remove_dir(directory);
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
