// Copyright (c) 2026 Torviello.
//! Bounded model acquisition jobs for ENG-005.
use std::collections::HashMap;
use std::convert::Infallible;
use std::fs::File;
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use axum::response::sse::Event;
use tokio::sync::{Mutex, RwLock, Semaphore, mpsc};
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;

use crate::asset::AssetStore;
use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::registration::SharedRegistry;

const PROGRESS_INTERVAL_MS: u64 = 200;
const PROGRESS_CHANNEL_DEPTH: usize = 16;

mod claim;
mod history;
mod source;
mod types;
pub use claim::JobClaim;
pub use history::History;
#[cfg(test)]
use source::redirect_target_allowed;
use source::{host_allowed, huggingface_url, redirect_policy};
pub use types::{
    DownloadJob, DownloadProgressEvent, DownloadRequest, DownloadState, SourceRequest,
};
use types::{ExpectedDigest, Source};

type JobRef = Arc<RwLock<DownloadJob>>;

pub struct Acquisition {
    store: Arc<AssetStore>,
    registry: Arc<SharedRegistry>,
    jobs: Mutex<HashMap<String, JobRef>>,
    permits: Arc<Semaphore>,
    max_jobs: usize,
    timeout: Duration,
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
            permits: Arc::new(Semaphore::new(config.download_concurrency)),
            max_jobs: config.max_queue_depth,
            timeout: Duration::from_millis(config.download_timeout_ms),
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
        drop(jobs);
        self.history().save(&*job.read().await).await;

        let runtime = JobRuntime {
            store: Arc::clone(&self.store),
            permits: Arc::clone(&self.permits),
            client: self.client.clone(),
            timeout: self.timeout,
            history: self.history(),
        };
        let request = JobRequest {
            model_id: model_id.to_owned(),
            source,
            expected,
        };
        let snapshot = Arc::clone(&job);
        tokio::spawn(async move {
            run_job(runtime, request, job).await;
        });
        Ok(snapshot.read().await.clone())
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
    timeout: Duration,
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
    let staged = match request.source {
        Source::Local(path) => runtime.store.copy_local_to_staging(&path, &task_id),
        Source::Https(url) => {
            download_to_staging(
                &runtime.client,
                &runtime.store,
                &url,
                &task_id,
                job,
                runtime.timeout,
            )
            .await
        }
    };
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
    match runtime
        .store
        .commit(&staged, &request.model_id, &request.expected)
    {
        Ok(manifest) => {
            let mut current = job.write().await;
            current.state = DownloadState::Ready;
            current.bytes_transferred = manifest.size_bytes;
            current.bytes_total = manifest.size_bytes;
            current.percent = 100.0;
            current.finished_at = Some(now_rfc3339());
            history.save(&current).await;
        }
        Err(error) => fail(job, &history, error.code()).await,
    }
}

async fn download_to_staging(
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
        .map_err(|_| AppError::SourceUnavailable)?;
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
    let mut file = File::create(&staging).map_err(|_| AppError::Internal)?;
    let mut response = response;
    let mut written: u64 = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AppError::SourceUnavailable)?
    {
        written = written.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        if written > store.max_bytes() {
            let _ = std::fs::remove_file(&staging);
            return Err(AppError::ModelTooLarge);
        }
        file.write_all(&chunk).map_err(|_| AppError::Internal)?;
        let mut current = job.write().await;
        current.bytes_transferred = written;
        if total > 0 {
            #[allow(clippy::cast_precision_loss)]
            let percent = written as f64 * 100.0 / total as f64;
            current.percent = percent.min(100.0);
        }
    }
    file.flush().map_err(|_| AppError::Internal)?;
    Ok(staging)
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

async fn fail(job: &JobRef, history: &History, code: &'static str) {
    let mut current = job.write().await;
    current.state = DownloadState::Failed;
    current.error_code = Some(code);
    current.safe_message = Some("model acquisition failed");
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
