// Copyright (c) 2026 Torviello.
//! Checks and logs for the asset variant a load serves (ticket 0065, C1).
//! Off (`model_variant = plain`) nothing here logs, so today's records are unchanged.
use super::{AppError, AppResult};
use crate::asset::variant::PLAIN;

/// Characters of the digest hex that identify a file in a log record.
const DIGEST_PREFIX: usize = 12;

/// Compare the digest of the file about to run with the one its manifest
/// registers. A mismatch of a requested variant logs `asset_digest_mismatch`
/// and refuses; a match logs `asset_variant_selected` once.
pub(super) fn verify(
    model_id: &str,
    requested: &str,
    served: &str,
    actual: &str,
    expected: &str,
) -> AppResult<()> {
    if actual != expected {
        if requested != PLAIN {
            tracing::warn!(
                event = "asset_digest_mismatch",
                model_id,
                variant = served,
                "asset digest differs from its manifest; load refused"
            );
        }
        return Err(AppError::DigestMismatch);
    }
    if requested != PLAIN {
        let hex = actual.strip_prefix("sha256:").unwrap_or(actual);
        tracing::info!(
            event = "asset_variant_selected",
            model_id,
            variant = served,
            requested,
            digest = &hex[..hex.len().min(DIGEST_PREFIX)],
            "asset variant selected"
        );
    }
    Ok(())
}
