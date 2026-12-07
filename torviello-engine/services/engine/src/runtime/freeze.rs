// Copyright (c) 2026 Torviello.
//! `freeze_at_load` (ticket 0065, C5): turn the verified plain `TorchScript` asset into
//! a frozen copy once, beside the asset (or in the temp dir when that is read-only),
//! and hand the loader that path. The copy is named after the source digest, so a
//! changed asset never reuses a stale freeze. No FFI here: the native call
//! lives in the `torviello-freeze-shim` crate.
use std::path::{Path, PathBuf};

use super::{AppError, AppResult};

/// Characters of the digest hex that name a cache file and identify it in a log record.
const DIGEST_PREFIX: usize = 12;

/// Path of the frozen copy of `source`, creating it when it does not exist yet.
pub(super) fn frozen_copy(model_id: &str, source: &Path, digest: &str) -> AppResult<PathBuf> {
    let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
    let tag = &hex[..hex.len().min(DIGEST_PREFIX)];
    let name = format!("asset.freeze-{tag}.pt");
    let places = [
        source.parent().map(Path::to_path_buf),
        Some(std::env::temp_dir()),
    ];
    for (index, place) in places.into_iter().flatten().enumerate() {
        let target = place.join(format!("{model_id}.{name}"));
        // Only a file in the model directory is trusted as a ready cache; the shared
        // temp dir is refrozen so another user's planted file is never loaded.
        if (index == 0 && target.is_file()) || write_copy(source, &target) {
            tracing::info!(
                event = "asset_variant_selected",
                model_id,
                variant = "freeze_at_load",
                requested = "freeze_at_load",
                digest = tag,
                "asset variant selected"
            );
            return Ok(target);
        }
    }
    tracing::warn!(
        event = "freeze_failed",
        model_id,
        "asset could not be frozen; load refused"
    );
    Err(AppError::BackendUnavailable)
}

/// Freeze into a private temp name, then rename: a half-written file is never served.
fn write_copy(source: &Path, target: &Path) -> bool {
    let partial = target.with_extension(format!("tmp{}", std::process::id()));
    let done = freeze(source, &partial) && std::fs::rename(&partial, target).is_ok();
    if !done {
        let _ = std::fs::remove_file(&partial);
    }
    done
}

#[cfg(feature = "freeze-shim")]
fn freeze(source: &Path, target: &Path) -> bool {
    torviello_freeze_shim::freeze_to(source, target, true).is_ok()
}

/// Unreachable in practice: configuration refuses the flag without the shim.
#[cfg(not(feature = "freeze-shim"))]
fn freeze(_source: &Path, _target: &Path) -> bool {
    false
}
