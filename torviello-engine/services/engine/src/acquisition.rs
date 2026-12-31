// Copyright (c) 2026 Torviello.
//! Bounded model acquisition jobs for ENG-005.
use std::collections::HashMap;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::response::sse::Event;
use tokio::sync::{Mutex, RwLock, Semaphore, mpsc};
use tokio::task::JoinHandle;
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;

use crate::asset::AssetStore;
use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::registration::SharedRegistry;

const PROGRESS_INTERVAL_MS: u64 = 200;
const PROGRESS_CHANNEL_DEPTH: usize = 16;

mod cancel;
mod claim;
mod history;
mod source;
mod transfer;
mod types;
pub use claim::JobClaim;
pub use history::History;
#[cfg(test)]
use source::redirect_target_allowed;
use source::{host_allowed, huggingface_url, redirect_policy};
use transfer::{Limits, download_to_staging};
pub use types::{
    DownloadJob, DownloadProgressEvent, DownloadRequest, DownloadState, SourceRequest,
};
use types::{ExpectedDigest, Source};

type JobRef = Arc<RwLock<DownloadJob>>;

pub struct Acquisition {
    store: Arc<AssetStore>,
    registry: Arc<SharedRegistry>,
    jobs: Mutex<HashMap<String, JobRef>>,
    /// The running task of each job; changed only while `jobs` is locked.
    tasks: std::sync::Mutex<HashMap<String, JoinHandle<()>>>,
    permits: Arc<Semaphore>,
    max_jobs: usize,
    limits: Limits,
    allowlist: Vec<String>,
    client: reqwest::Client,
    history: std::sync::OnceLock<History>,
}

impl Acquisition {
    pub fn new(
        config: &Config,
        store: Arc<AssetStore>,
        registry: Arc<SharedRegistry>,
    ) -> AppResult<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(config.download_timeout_ms))
            .redirect(redirect_policy(config.model_source_allowlist.clone(), true))
            .build()
            .map_err(|_| AppError::Internal)?;
        Ok(Self {
            store,
            registry,
            jobs: Mutex::new(HashMap::new()),
            tasks: std::sync::Mutex::default(),
            permits: Arc::new(Semaphore::new(config.download_concurrency)),
            max_jobs: config.max_queue_depth,
            limits: Limits {
                total: Duration::from_millis(config.download_timeout_ms),
                idle: (config.download_idle_timeout_ms > 0)
                    .then(|| Duration::from_millis(config.download_idle_timeout_ms)),
            },
            allowlist: config.model_source_allowlist.clone(),
            client,
            history: std::sync::OnceLock::new(),
        })
    }

    /// Attach durable history once the store is open; later calls are ignored.
    pub fn attach_history(&self, history: History) {
        let _ = self.history.set(history);
    }

    fn history(&self) -> History {
        self.history.get().cloned().unwrap_or_default()
    }

    pub async fn start(&self, model_id: &str, request: DownloadRequest) -> AppResult<DownloadJob> {
        // Looked up under the jobs lock, which a deletion holds: the entry
        // cannot go away between here and the new job.
        let mut jobs = self.jobs.lock().await;
        let registry = self.registry.snapshot();
        let record = registry.find(model_id).ok_or(AppError::ModelNotFound)?;
        if record.source_url.is_empty() {
            return Err(AppError::InvalidSource);
        }
        let expected = expected_digest(&record.content_hash, request.expected_digest.as_ref())?;
        let source = self.validate_source(&request.source)?;

        if let Some(existing) = jobs.get(model_id) {
            let current = existing.read().await.clone();
            if !current.state.is_terminal() {
                return Err(AppError::DownloadInProgress);
            }
            if current.state == DownloadState::Ready {
                return Ok(current);
            }
        }
        if self.store.is_ready(model_id) {
            return Ok(installed_job(model_id, self.store.size_bytes(model_id)));
        }
        if jobs.len() >= self.max_jobs {
            prune_terminal(&mut jobs);
            if jobs.len() >= self.max_jobs {
                return Err(AppError::TooManyRequests {
                    retry_after_seconds: 60,
                });
            }
        }
        Ok(self.launch(&mut jobs, model_id, source, expected).await)
    }

    /// Record a queued job and start its task, both while `jobs` is locked.
    async fn launch(
        &self,
        jobs: &mut HashMap<String, JobRef>,
        model_id: &str,
        source: Source,
        expected: String,
    ) -> DownloadJob {
        let job = Arc::new(RwLock::new(DownloadJob {
            task_id: uuid::Uuid::new_v4().to_string(),
            model_id: model_id.to_owned(),
            state: DownloadState::Queued,
            bytes_transferred: 0,
            bytes_total: 0,
            percent: 0.0,
            error_code: None,
            safe_message: None,
            started_at: now_rfc3339(),
            finished_at: None,
        }));
        jobs.insert(model_id.to_owned(), Arc::clone(&job));
        self.history().save(&*job.read().await).await;
        let runtime = JobRuntime {
            store: Arc::clone(&self.store),
            permits: Arc::clone(&self.permits),
            client: self.client.clone(),
            limits: self.limits,
            history: self.history(),
        };
        let request = JobRequest {
            model_id: model_id.to_owned(),
            source,
            expected,
        };
        let task = tokio::spawn(run_job(runtime, request, Arc::clone(&job)));
        self.tasks().insert(model_id.to_owned(), task);
        job.read().await.clone()
    }

    pub async fn state(&self, model_id: &str) -> Option<DownloadState> {
        let jobs = self.jobs.lock().await;
        match jobs.get(model_id) {
            Some(job) => Some(job.read().await.state),
            None => None,
        }
    }

    pub async fn status(&self, model_id: &str) -> AppResult<DownloadJob> {
        let jobs = self.jobs.lock().await;
        if let Some(job) = jobs.get(model_id) {
            return Ok(job.read().await.clone());
        }
        drop(jobs);
        if let Some(past) = self.history().latest(model_id).await {
            return Ok(past);
        }
        if self.store.is_ready(model_id) {
            return Ok(installed_job(model_id, self.store.size_bytes(model_id)));
        }
        Err(AppError::ModelNotReady)
    }

    pub async fn progress(
        self: &Arc<Self>,
        model_id: &str,
    ) -> AppResult<impl Stream<Item = Result<Event, Infallible>> + use<>> {
        let job = {
            let jobs = self.jobs.lock().await;
            jobs.get(model_id).cloned()
        };
        let job = job.ok_or(AppError::ModelNotReady)?;
        let (tx, rx) = mpsc::channel(PROGRESS_CHANNEL_DEPTH);
        tokio::spawn(async move {
            let mut last: Option<(DownloadState, u64)> = None;
            loop {
                let snapshot = job.read().await.clone();
                let key = (snapshot.state, snapshot.bytes_transferred);
                if last != Some(key) {
                    let event = progress_event(&snapshot);
                    if tx.send(Ok(event)).await.is_err() {
                        break;
                    }
                    last = Some(key);
                }
                if snapshot.state.is_terminal() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(PROGRESS_INTERVAL_MS)).await;
            }
        });
        Ok(ReceiverStream::new(rx))
    }

    fn validate_source(&self, source: &SourceRequest) -> AppResult<Source> {
        match source {
            SourceRequest::Local { path } => {
                self.store.validate_local_source(path)?;
                Ok(Source::Local(path.clone()))
            }
            SourceRequest::Https { url } => {
                validate_https(url, &self.allowlist)?;
                Ok(Source::Https(url.clone()))
            }
            SourceRequest::Huggingface {
                repository,
                revision,
                file,
            } => {
                let url = huggingface_url(repository, revision, file)?;
                validate_https(&url, &self.allowlist)?;
                Ok(Source::Https(url))
            }
        }
    }
}

struct JobRuntime {
    store: Arc<AssetStore>,
    permits: Arc<Semaphore>,
    client: reqwest::Client,
    limits: Limits,
    history: History,
}

struct JobRequest {
    model_id: String,
    source: Source,
    expected: String,
}

/// Run one acquisition to its final state.
///
/// A final state is written to the durable history while the job is still
/// locked, so no reader can see `ready` or `failed` before it would survive a
/// kill: a restart then reports the same state the caller already saw.
async fn run_job(runtime: JobRuntime, request: JobRequest, job: JobRef) {
    let job = &job;
    let history = runtime.history.clone();
    let Ok(_permit) = runtime.permits.acquire_owned().await else {
        fail(job, &history, "model.source_unavailable").await;
        return;
    };
    set_state(job, DownloadState::Downloading).await;
    history.save(&*job.read().await).await;
    let task_id = job.read().await.task_id.clone();
    // Removes the file on every way out, also when a cancel ends this task.
    let _partial = runtime.store.staging_path(&task_id).map(Partial);
    let staged = match request.source {
        Source::Local(path) => runtime.store.copy_local_to_staging(&path, &task_id),
        Source::Https(url) => {
            download_to_staging(
                &runtime.client,
                &runtime.store,
                &url,
                &task_id,
                job,
                runtime.limits,
            )
            .await
        }
    };
    // A cancel that arrived during blocking work takes effect here and below.
    tokio::task::yield_now().await;
    let staged = match staged {
        Ok(path) => path,
        Err(error) => {
            fail(job, &history, error.code()).await;
            return;
        }
    };
    let size = std::fs::metadata(&staged).map_or(0, |metadata| metadata.len());
    {
        let mut current = job.write().await;
        current.state = DownloadState::Verifying;
        current.bytes_total = size;
    }
    history.save(&*job.read().await).await;
    let checked = runtime
        .store
        .verify(&staged, &request.model_id, &request.expected);
    tokio::task::yield_now().await;
    // Held from the move into place until `ready`, with no wait between: a
    // cancel finds the model installed and the job ready, or neither.
    let mut current = job.write().await;
    let installed =
        checked.and_then(|checked| runtime.store.install(&staged, &request.model_id, checked));
    match installed {
        Ok(manifest) => {
            current.state = DownloadState::Ready;
            current.bytes_transferred = manifest.size_bytes;
            current.bytes_total = manifest.size_bytes;
            current.percent = 100.0;
            current.finished_at = Some(now_rfc3339());
            history.save(&current).await;
        }
        Err(error) => {
            drop(current);
            fail(job, &history, error.code()).await;
        }
    }
}

/// A staging file that is gone when this is dropped; once installed it has
/// already moved away.
struct Partial(PathBuf);

impl Drop for Partial {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn installed_job(model_id: &str, size: u64) -> DownloadJob {
    let now = now_rfc3339();
    DownloadJob {
        task_id: "installed".to_owned(),
        model_id: model_id.to_owned(),
        state: DownloadState::Ready,
        bytes_transferred: size,
        bytes_total: size,
        percent: 100.0,
        error_code: None,
        safe_message: None,
        started_at: now.clone(),
        finished_at: Some(now),
    }
}

/// The word in the log for why a download failed. No address: it may carry a
/// token.
fn reason(code: &str) -> &'static str {
    match code {
        "model.source_unreachable" => "network",
        "model.source_timeout" | "timeout" => "timeout",
        "model.source_unavailable" => "status",
        "model.digest_mismatch" => "digest",
        "model.storage_full" => "disk",
        "model.too_large" => "size",
        _ => "other",
    }
}

async fn fail(job: &JobRef, history: &History, code: &'static str) {
    let mut current = job.write().await;
    let reason = reason(code);
    tracing::warn!(
        event = "download_failed",
        model_id = %current.model_id,
        reason,
        "the download failed"
    );
    current.state = DownloadState::Failed;
    current.error_code = Some(code);
    current.safe_message = Some(types::safe_message(code));
    current.finished_at = Some(now_rfc3339());
    history.save(&current).await;
}

async fn set_state(job: &JobRef, state: DownloadState) {
    job.write().await.state = state;
}

fn expected_digest(declared: &str, requested: Option<&ExpectedDigest>) -> AppResult<String> {
    let Some(requested) = requested else {
        return Ok(declared.to_owned());
    };
    if requested.algorithm != "sha256" || requested.value.len() != 64 {
        return Err(AppError::InvalidSource);
    }
    let candidate = format!("sha256:{}", requested.value.to_ascii_lowercase());
    if candidate == declared {
        return Ok(candidate);
    }
    Err(AppError::DigestMismatch)
}

fn validate_https(url: &str, allowlist: &[String]) -> AppResult<()> {
    let parsed = reqwest::Url::parse(url).map_err(|_| AppError::InvalidSource)?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port_or_known_default() != Some(443)
    {
        return Err(AppError::InvalidSource);
    }
    let host = parsed.host_str().ok_or(AppError::InvalidSource)?;
    if !host_allowed(host, allowlist) {
        return Err(AppError::InvalidSource);
    }
    Ok(())
}

fn prune_terminal(jobs: &mut HashMap<String, JobRef>) {
    let terminal: Vec<String> = jobs
        .iter()
        .filter(|(_, job)| {
            job.try_read()
                .is_ok_and(|current| current.state.is_terminal())
        })
        .map(|(id, _)| id.clone())
        .collect();
    if let Some(id) = terminal.first() {
        jobs.remove(id);
    }
}

fn progress_event(job: &DownloadJob) -> Event {
    let event_type = match job.state {
        DownloadState::Verifying | DownloadState::Extracting => "model.download_verified",
        DownloadState::Ready => "model.activated",
        DownloadState::Failed | DownloadState::Cancelled => "model.download_failed",
        DownloadState::Queued | DownloadState::Downloading => "model.download_progress",
    };
    let payload = DownloadProgressEvent {
        event_type,
        event_id: uuid::Uuid::new_v4().to_string(),
        occurred_at: now_rfc3339(),
        task_id: job.task_id.clone(),
        model_id: job.model_id.clone(),
        state: job.state,
        bytes_transferred: job.bytes_transferred,
        bytes_total: job.bytes_total,
        error_code: job.error_code,
    };
    // Only strings, integers and a unit enum: serialising cannot fail.
    let data = serde_json::to_string(&payload).unwrap_or_default();
    Event::default().event(event_type).data(data)
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

// Not named `tests/`: cargo-llvm-cov ignores any `tests/` directory, which
// would count this module differently from auth/tests.rs and config/tests.rs.
#[cfg(test)]
#[path = "acquisition/unit_tests/mod.rs"]
mod tests;
