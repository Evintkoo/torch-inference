// Copyright (c) 2026 Torviello.
//! Path, symlink and bounded-copy guards for the asset store (split out of asset.rs for the CQ-02 500-line bound).

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path};

use super::COPY_BUFFER_BYTES;
use crate::error::{AppError, AppResult};

pub(super) fn relative_path(relative: &str) -> AppResult<&Path> {
    let path = Path::new(relative);
    if path.is_absolute()
        || path.as_os_str().is_empty()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(AppError::PathOutsideRoot);
    }
    Ok(path)
}

/// Defence in depth for [`AssetStore::model_dir`]: `directory` must be a
/// direct, non-symlink child of `root`. A validated model id always passes;
/// this still refuses if that validation is ever weakened.
pub(super) fn ensure_child(root: &Path, directory: &Path) -> AppResult<()> {
    if directory.parent() != Some(root) || is_symlink(directory)? {
        return Err(AppError::PathOutsideRoot);
    }
    Ok(())
}

/// Defence in depth for [`AssetStore::ready_asset`]: the resolved asset must
/// lie under `root` and the asset path itself must not be a symlink (one can
/// appear between the manifest check and this one).
pub(super) fn ensure_contained(root: &Path, canonical: &Path, asset: &Path) -> AppResult<()> {
    if !canonical.starts_with(root) || is_symlink(asset)? {
        return Err(AppError::PathOutsideRoot);
    }
    Ok(())
}

pub(super) fn is_symlink(path: &Path) -> AppResult<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.file_type().is_symlink()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(AppError::PathOutsideRoot),
    }
}

pub(super) fn reject_symlink_components(root: &Path, relative: &Path) -> AppResult<()> {
    let mut current = root.to_path_buf();
    for part in relative.components() {
        let Component::Normal(segment) = part else {
            return Err(AppError::PathOutsideRoot);
        };
        current.push(segment);
        if is_symlink(&current)? {
            return Err(AppError::PathOutsideRoot);
        }
    }
    Ok(())
}

/// A disk that takes no more, or a quota that is used up.
pub(crate) fn is_full(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull};
    matches!(error.kind(), StorageFull | QuotaExceeded)
}

/// What a failed write means: a full disk is named, so the user can act on it.
pub(crate) fn write_failed(error: &std::io::Error) -> AppError {
    if is_full(error) {
        AppError::StorageFull
    } else {
        AppError::Internal
    }
}

/// A new file at a name that is known in advance. What stands there is removed
/// first, so that a link planted in a shared folder is never written through.
pub(crate) fn create_anew(path: &Path) -> std::io::Result<File> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => File::create_new(path),
    }
}

pub(crate) fn write_bounded(
    reader: &mut File,
    destination: &Path,
    max_bytes: u64,
) -> AppResult<()> {
    let mut writer = File::create(destination).map_err(|error| write_failed(&error))?;
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut written: u64 = 0;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|_| AppError::InvalidSource)?;
        if read == 0 {
            break;
        }
        written = written.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        if written > max_bytes {
            let _ = fs::remove_file(destination);
            return Err(AppError::ModelTooLarge);
        }
        writer
            .write_all(&buffer[..read])
            .map_err(|error| write_failed(&error))?;
    }
    writer.flush().map_err(|error| write_failed(&error))?;
    Ok(())
}
