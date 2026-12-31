// Copyright (c) 2026 Torviello.
//! Durable acquisition history. Without the `persistence` feature this is a
//! no-op, so the job runner has one code path.
use super::DownloadJob;

#[derive(Clone, Default)]
pub struct History {
    #[cfg(feature = "persistence")]
    store: Option<crate::persistence::AuditStore>,
}

#[cfg(feature = "persistence")]
mod durable {
    use super::{DownloadJob, History};
    use crate::acquisition::DownloadState;
    use crate::persistence::{AuditStore, INTERRUPTED_CODE, JobRecord};

    impl History {
        #[must_use]
        pub fn durable(store: AuditStore) -> Self {
            Self { store: Some(store) }
        }

        /// Persist a snapshot. A failing store must not fail the download.
        pub async fn save(&self, job: &DownloadJob) {
            let Some(store) = &self.store else { return };
            if let Err(error) = store.save_job(&to_record(job)).await {
                tracing::warn!(%error, event = "job_history_failed", "job history not saved");
            }
        }

        /// Drop every job of a model. A failing store must not stop a deletion.
        pub async fn forget(&self, model_id: &str) {
            let Some(store) = &self.store else { return };
            if let Err(error) = store.delete_jobs(model_id).await {
                tracing::warn!(%error, event = "job_history_failed", "job history not removed");
            }
        }

        /// Last known job for a model, from before this process started.
        pub async fn latest(&self, model_id: &str) -> Option<DownloadJob> {
            let store = self.store.as_ref()?;
            store
                .latest_job(model_id)
                .await
                .ok()
                .flatten()
                .and_then(from_record)
        }
    }

    fn to_record(job: &DownloadJob) -> JobRecord {
        JobRecord {
            task_id: job.task_id.clone(),
            model_id: job.model_id.clone(),
            state: job.state.as_str().to_owned(),
            bytes_transferred: i64::try_from(job.bytes_transferred).unwrap_or(i64::MAX),
            bytes_total: i64::try_from(job.bytes_total).unwrap_or(i64::MAX),
            error_code: job.error_code.map(str::to_owned),
            started_at: job.started_at.clone(),
            finished_at: job.finished_at.clone(),
        }
    }

    const KNOWN_CODES: [&str; 12] = [
        INTERRUPTED_CODE,
        "model.digest_mismatch",
        "model.source_unavailable",
        "model.source_unreachable",
        "model.source_timeout",
        "timeout",
        "model.too_large",
        "model.storage_full",
        "model.invalid_source",
        "model.path_outside_root",
        "model.not_found",
        "internal",
    ];

    fn from_record(record: JobRecord) -> Option<DownloadJob> {
        let state = DownloadState::parse(&record.state)?;
        let total = u64::try_from(record.bytes_total).unwrap_or(0);
        let transferred = u64::try_from(record.bytes_transferred).unwrap_or(0);
        let error_code = record.error_code.as_deref().map(|code| {
            *KNOWN_CODES
                .iter()
                .find(|known| **known == code)
                .unwrap_or(&"internal")
        });
        #[allow(clippy::cast_precision_loss)]
        let percent = if state == DownloadState::Ready {
            100.0
        } else if total > 0 {
            (transferred as f64 * 100.0 / total as f64).min(100.0)
        } else {
            0.0
        };
        Some(DownloadJob {
            task_id: record.task_id,
            model_id: record.model_id,
            state,
            bytes_transferred: transferred,
            bytes_total: total,
            percent,
            error_code,
            safe_message: error_code.map(crate::acquisition::types::safe_message),
            started_at: record.started_at,
            finished_at: record.finished_at,
        })
    }
}

#[cfg(not(feature = "persistence"))]
impl History {
    #[cfg_attr(not(feature = "persistence"), allow(clippy::unused_async))]
    pub async fn save(&self, _job: &DownloadJob) {}

    #[cfg_attr(not(feature = "persistence"), allow(clippy::unused_async))]
    pub async fn forget(&self, _model_id: &str) {}

    #[cfg_attr(not(feature = "persistence"), allow(clippy::unused_async))]
    pub async fn latest(&self, _model_id: &str) -> Option<DownloadJob> {
        None
    }
}

#[cfg(all(test, feature = "persistence"))]
#[path = "history_unit.rs"]
mod unit;
