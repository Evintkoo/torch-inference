// Copyright (c) 2026 Torviello.
//! Fetch a remote source into the staging folder, within the size limit.
use std::fs::File;
use std::io::Write;
use std::time::Duration;

use super::JobRef;
use crate::asset::{AssetStore, write_failed};
use crate::error::{AppError, AppResult};

pub(super) async fn download_to_staging(
    client: &reqwest::Client,
    store: &AssetStore,
    url: &str,
    task_id: &str,
    job: &JobRef,
    timeout: Duration,
) -> AppResult<std::path::PathBuf> {
    let staging = store.staging_path(task_id)?;
    let response = client
        .get(url)
        .timeout(timeout)
        .send()
        .await
        // A redirect the allowlist refuses is an answer; the rest is none.
        .map_err(|error| {
            if error.is_redirect() || error.is_builder() {
                AppError::SourceUnavailable
            } else {
                AppError::SourceUnreachable
            }
        })?;
    if !response.status().is_success() {
        return Err(AppError::SourceUnavailable);
    }
    if response
        .content_length()
        .is_some_and(|length| length > store.max_bytes())
    {
        return Err(AppError::ModelTooLarge);
    }
    let total = response.content_length().unwrap_or(0);
    job.write().await.bytes_total = total;
    let mut file = File::create(&staging).map_err(|error| write_failed(&error))?;
    let mut response = response;
    let mut written: u64 = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AppError::SourceUnreachable)?
    {
        written = written.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        if written > store.max_bytes() {
            let _ = std::fs::remove_file(&staging);
            return Err(AppError::ModelTooLarge);
        }
        file.write_all(&chunk)
            .map_err(|error| write_failed(&error))?;
        let mut current = job.write().await;
        current.bytes_transferred = written;
        if total > 0 {
            #[allow(clippy::cast_precision_loss)]
            let percent = written as f64 * 100.0 / total as f64;
            current.percent = percent.min(100.0);
        }
    }
    file.flush().map_err(|error| write_failed(&error))?;
    Ok(staging)
}
