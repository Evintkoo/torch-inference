// Copyright (c) 2026 Torviello.
//! Sibling asset files of one model, registered in its manifest (ticket 0065,
//! C1): the same network exported as `frozen`, `channels_last` or `fused`
//! `TorchScript`. Resolution is path and metadata only; the loader checks the
//! digest of the file it is about to run.
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{AssetStore, Manifest, is_symlink, valid_digest};
use crate::error::{AppError, AppResult};

/// The variant that means "the model's own `asset.bin`".
pub const PLAIN: &str = "plain";

/// Which sibling asset file to serve. `Copy`, so the configuration that holds
/// it still clones without allocating (the 0060 request budgets count that).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelVariant {
    #[default]
    Plain,
    Frozen,
    ChannelsLast,
    Fused,
}

impl ModelVariant {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => PLAIN,
            Self::Frozen => "frozen",
            Self::ChannelsLast => "channels_last",
            Self::Fused => "fused",
        }
    }
}

impl std::str::FromStr for ModelVariant {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, ()> {
        [Self::Plain, Self::Frozen, Self::ChannelsLast, Self::Fused]
            .into_iter()
            .find(|variant| variant.as_str() == value)
            .ok_or(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VariantAsset {
    /// File name next to `asset.bin`, for example `asset.frozen.bin`.
    pub file: String,
    pub digest: String,
    pub size_bytes: u64,
}

impl AssetStore {
    /// The asset to run for `requested`, with the manifest digest it must have
    /// and the variant actually served. A model that registers no such variant
    /// serves `plain`, and the returned name says so.
    ///
    /// # Errors
    /// `ModelNotReady` without a usable plain asset or when the registered file
    /// is missing or of another size; `PathOutsideRoot` for a file name that is
    /// not a plain name, or a symlink.
    pub fn ready_variant(
        &self,
        model_id: &str,
        requested: &str,
    ) -> AppResult<(PathBuf, Manifest, String)> {
        let (path, manifest) = self.ready_asset(model_id)?;
        let Some(entry) = manifest
            .variants
            .get(requested)
            .filter(|_| requested != PLAIN)
        else {
            return Ok((path, manifest, PLAIN.to_owned()));
        };
        let name = Path::new(&entry.file);
        if name.file_name() != Some(name.as_os_str()) || !valid_digest(&entry.digest) {
            return Err(AppError::PathOutsideRoot);
        }
        let file = self.model_dir(model_id)?.join(name);
        if is_symlink(&file)? {
            return Err(AppError::PathOutsideRoot);
        }
        let metadata = fs::metadata(&file).map_err(|_| AppError::ModelNotReady)?;
        if !metadata.is_file() || metadata.len() != entry.size_bytes {
            return Err(AppError::ModelNotReady);
        }
        let digest = entry.digest.clone();
        let size_bytes = entry.size_bytes;
        Ok((
            fs::canonicalize(&file).map_err(|_| AppError::ModelNotReady)?,
            Manifest {
                digest,
                size_bytes,
                ..manifest
            },
            requested.to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests;
