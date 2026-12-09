// Copyright (c) 2026 Torviello.
//! `freeze_at_load` (ticket 0065, C5): turn the verified plain `TorchScript` asset into
//! a frozen copy once, beside the asset, and hand the loader that path. The copy is
//! named after the source digest, so a changed asset never reuses a stale freeze, and
//! a `.sha256` sidecar is checked before every reuse so a swapped cache file is never
//! loaded. There is no fallback directory: a model directory that cannot be written
//! refuses the load. No FFI here: the native call lives in the `torviello-freeze-shim`
//! crate.
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use super::{AppError, AppResult};
use crate::asset::digest_file;

/// Characters of the digest hex that name a cache file and identify it in a log record.
const DIGEST_PREFIX: usize = 12;

/// Path of the frozen copy of `source`, creating it when it is missing or untrusted.
pub(super) fn frozen_copy(model_id: &str, source: &Path, digest: &str) -> AppResult<PathBuf> {
    let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
    let tag = &hex[..hex.len().min(DIGEST_PREFIX)];
    let target = source
        .parent()
        .map(|dir| dir.join(format!("{model_id}.asset.freeze-{tag}.pt")));
    let ready = target.filter(|target| cached_ok(source, target) || write_copy(source, target));
    let Some(target) = ready else {
        tracing::warn!(
            event = "freeze_failed",
            model_id,
            "asset could not be frozen; load refused"
        );
        return Err(AppError::BackendUnavailable);
    };
    tracing::info!(
        event = "asset_variant_selected",
        model_id,
        variant = "freeze_at_load",
        requested = "freeze_at_load",
        digest = tag,
        "asset variant selected"
    );
    Ok(target)
}

fn sidecar(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".sha256");
    PathBuf::from(name)
}

/// A regular file (never a symlink) owned like the source asset the operator installed.
fn trusted_file(source: &Path, path: &Path) -> bool {
    let (Ok(meta), Ok(owner)) = (fs::symlink_metadata(path), fs::symlink_metadata(source)) else {
        return false;
    };
    meta.is_file() && same_owner(&meta, &owner)
}

#[cfg(unix)]
fn same_owner(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.uid() == b.uid()
}

#[cfg(not(unix))]
fn same_owner(_a: &fs::Metadata, _b: &fs::Metadata) -> bool {
    true
}

/// The cached file is reused only when its digest equals the one its sidecar recorded.
fn cached_ok(source: &Path, target: &Path) -> bool {
    let side = sidecar(target);
    trusted_file(source, target)
        && trusted_file(source, &side)
        && match (digest_file(target), fs::read_to_string(&side)) {
            (Ok((actual, _)), Ok(recorded)) => actual == recorded.trim(),
            _ => false,
        }
}

/// A new file that must not exist yet (`O_EXCL`: an existing file or symlink fails),
/// with an unpredictable suffix, in the model directory.
fn create_partial(target: &Path) -> Option<(PathBuf, File)> {
    let name = target.file_name()?.to_string_lossy().into_owned();
    let path = target.with_file_name(format!(".{name}.{}.part", uuid::Uuid::new_v4().simple()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .ok()?;
    Some((path, file))
}

/// Freeze into a private partial, record its digest in a sidecar, then rename both:
/// a half-written or foreign file is never served.
fn write_copy(source: &Path, target: &Path) -> bool {
    let side = sidecar(target);
    let Some((partial, reserved)) = create_partial(target) else {
        return false;
    };
    drop(reserved);
    let Some((side_partial, mut side_file)) = create_partial(&side) else {
        let _ = fs::remove_file(&partial);
        return false;
    };
    let done = freeze(source, &partial)
        && trusted_file(source, &partial)
        && digest_file(&partial)
            .is_ok_and(|(digest, _)| side_file.write_all(digest.as_bytes()).is_ok())
        && side_file.sync_all().is_ok()
        && replaceable(source, target)
        && replaceable(source, &side)
        && fs::rename(&partial, target).is_ok()
        && fs::rename(&side_partial, &side).is_ok();
    if !done {
        let _ = fs::remove_file(&partial);
        let _ = fs::remove_file(&side_partial);
    }
    done
}

/// Absent, or a regular file we may replace; a symlink or foreign file is refused.
fn replaceable(source: &Path, path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        Ok(_) => trusted_file(source, path),
    }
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

#[cfg(test)]
#[path = "freeze_tests.rs"]
mod tests;
