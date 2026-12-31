// Copyright (c) 2026 Torviello.
//! Cancel a running download: stop its task first, then say how it ended.
use std::collections::HashMap;
use std::sync::{Arc, MutexGuard, PoisonError};

use tokio::task::JoinHandle;

use super::{Acquisition, DownloadJob, DownloadState, now_rfc3339};
use crate::error::{AppError, AppResult};

impl Acquisition {
    pub(super) fn tasks(&self) -> MutexGuard<'_, HashMap<String, JoinHandle<()>>> {
        self.tasks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stop the download of `model_id`. On return its partial file is gone,
    /// its place is free and nothing of it gets installed.
    ///
    /// Run it in a task of its own: a caller that goes away half way would
    /// leave the job unfinished for good.
    ///
    /// # Errors
    /// `ModelNotFound`; `NoDownloadRunning` when none runs, which includes one
    /// that installed the model before it could be stopped.
    pub async fn cancel(&self, model_id: &str) -> AppResult<DownloadJob> {
        let (job, task) = {
            let jobs = self.jobs.lock().await;
            if self.registry.snapshot().find(model_id).is_none() {
                return Err(AppError::ModelNotFound);
            }
            let job = jobs.get(model_id).ok_or(AppError::NoDownloadRunning)?;
            if job.read().await.state.is_terminal() {
                return Err(AppError::NoDownloadRunning);
            }
            // Missing when another cancel has it and is still waiting.
            let task = self.tasks().remove(model_id);
            let task = task.ok_or(AppError::NoDownloadRunning)?;
            task.abort();
            (Arc::clone(job), task)
        };
        // Ended or aborted: nothing else writes the job from here on.
        let _ = task.await;
        let mut current = job.write().await;
        if current.state == DownloadState::Ready {
            // The task may have been stopped before it saved this.
            self.history().save(&current).await;
            return Err(AppError::NoDownloadRunning);
        }
        current.state = DownloadState::Cancelled;
        current.error_code = None;
        current.safe_message = None;
        current.finished_at = Some(now_rfc3339());
        self.history().save(&current).await;
        Ok(current.clone())
    }
}

#[cfg(test)]
impl Acquisition {
    pub(super) fn replace_task(&self, model_id: &str, task: JoinHandle<()>) {
        if let Some(old) = self.tasks().insert(model_id.to_owned(), task) {
            old.abort();
        }
    }
}
