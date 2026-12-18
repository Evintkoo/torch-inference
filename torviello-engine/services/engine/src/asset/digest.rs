// Copyright (c) 2026 Torviello.
//! SHA-256 digests of asset files (split out of asset.rs for the CQ-02 500-line bound).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::COPY_BUFFER_BYTES;
use crate::error::{AppError, AppResult};

/// [`digest_file`] plus one `asset_digest` debug event: the model, the bytes
/// hashed, how long it took and in which phase (`load` or `commit`). No path.
pub fn digest_asset(path: &Path, model_id: &str, phase: &'static str) -> AppResult<(String, u64)> {
    let started = std::time::Instant::now();
    let result = digest_file(path);
    if let Ok((_, bytes)) = &result {
        tracing::debug!(
            event = "asset_digest",
            model_id,
            bytes,
            micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX),
            phase
        );
    }
    result
}

/// `sha256:` plus lowercase hex. sha2 0.11 returns a `hybrid_array::Array`,
/// which has no `LowerHex`; the string is the same as 0.10 produced (T-HASH-02).
pub(crate) fn hex_digest(digest: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hex = String::with_capacity(7 + 2 * digest.len());
    hex.push_str("sha256:");
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// The SHA-256 backend sha2 picks on this CPU: `hardware` when the SHA
/// instructions are present (aarch64 `sha2`, x86 SHA-NI with SSE4.1),
/// otherwise `software`. It mirrors sha2's private `cpufeatures` check and
/// would misreport only under `--cfg sha2_backend="soft"`, which this build
/// never sets.
#[must_use]
pub fn digest_backend() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("sha2") {
            return "hardware";
        }
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1") {
            return "hardware";
        }
    }
    "software"
}

/// T-LOG-01: one info event at startup naming the asset hash backend, so a
/// slow model load on a host without SHA instructions is explained by the log.
pub fn announce_digest() {
    tracing::info!(
        event = "digest_impl",
        algorithm = "sha256",
        backend = digest_backend()
    );
}

pub fn digest_file(path: &Path) -> AppResult<(String, u64)> {
    let mut file = File::open(path).map_err(|_| AppError::InvalidSource)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut size: u64 = 0;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| AppError::InvalidSource)?;
        if read == 0 {
            break;
        }
        size = size.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        hasher.update(&buffer[..read]);
    }
    Ok((hex_digest(&hasher.finalize()), size))
}
