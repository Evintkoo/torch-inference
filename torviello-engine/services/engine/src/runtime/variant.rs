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

#[cfg(test)]
mod tests {
    use super::verify;
    use crate::error::AppError;
    use crate::runtime::test_support::capture;

    const DIGEST: &str = "sha256:0123456789abcdef0123456789abcdef";

    #[test]
    fn a_matching_variant_logs_its_digest_prefix_once() {
        let (result, events) = capture(|| verify("m", "frozen", "frozen", DIGEST, DIGEST));
        assert!(result.is_ok());
        assert_eq!(events.len(), 1, "exactly one event, got {events:?}");
        let event = &events[0];
        assert_eq!(event["fields"]["event"], "asset_variant_selected");
        assert_eq!(event["fields"]["digest"], "0123456789ab");
        assert_eq!(event["fields"]["requested"], "frozen");
    }

    #[test]
    fn a_short_digest_is_logged_whole() {
        let (_, events) = capture(|| verify("m", "frozen", "frozen", "sha256:abc", "sha256:abc"));
        assert_eq!(events[0]["fields"]["digest"], "abc");
    }

    #[test]
    fn a_mismatch_of_a_requested_variant_is_logged_and_refused() {
        let (result, events) = capture(|| verify("m", "frozen", "frozen", DIGEST, "sha256:other"));
        assert!(matches!(result, Err(AppError::DigestMismatch)));
        assert_eq!(events[0]["fields"]["event"], "asset_digest_mismatch");
    }

    #[test]
    fn plain_logs_nothing_even_on_a_mismatch() {
        let (result, events) = capture(|| verify("m", "plain", "plain", DIGEST, "sha256:other"));
        assert!(matches!(result, Err(AppError::DigestMismatch)));
        assert_eq!(events, [] as [serde_json::Value; 0]);
    }
}
