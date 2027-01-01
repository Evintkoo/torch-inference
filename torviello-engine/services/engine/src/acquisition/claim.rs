// Copyright (c) 2026 Torviello.
//! No download may run or start while a model's files are added or deleted.
use std::collections::HashMap;

use tokio::sync::MutexGuard;

use super::{Acquisition, JobRef};
use crate::error::{AppError, AppResult};

/// While held, no download starts, for any model.
pub struct JobClaim<'a> {
    jobs: MutexGuard<'a, HashMap<String, JobRef>>,
}

impl Acquisition {
    /// # Errors
    /// `DownloadInProgress` while `model_id` has an unfinished job.
    pub(crate) async fn claim(&self, model_id: &str) -> AppResult<JobClaim<'_>> {
        let jobs = self.jobs.lock().await;
        if let Some(job) = jobs.get(model_id)
            && !job.read().await.state.is_terminal()
        {
            return Err(AppError::DownloadInProgress);
        }
        Ok(JobClaim { jobs })
    }

    /// Drop the finished job and its history: they describe files that are gone.
    pub(crate) async fn forget(&self, claim: &mut JobClaim<'_>, model_id: &str) {
        claim.jobs.remove(model_id);
        self.tasks().remove(model_id);
        self.history().forget(model_id).await;
    }
}

#[cfg(test)]
impl Acquisition {
    /// A gate: while this is held, no queued job starts to run.
    pub(crate) async fn hold_jobs(&self, all: u32) -> tokio::sync::OwnedSemaphorePermit {
        let permits = std::sync::Arc::clone(&self.permits);
        permits.acquire_many_owned(all).await.expect("open")
    }
}
