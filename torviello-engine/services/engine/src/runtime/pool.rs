// Copyright (c) 2026 Torviello.
//! Bounded inference admission for ENG-022 (AC-ENG-28) and PERF-02.01/.05.
//!
//! Every inference route runs its CPU-bound work through one pool: a permit is
//! taken without waiting (an over-limit request is shed, never queued) and the
//! work runs on a blocking thread, never on a reactor thread. The permit moves
//! into the blocking closure together with whatever the closure owns (the
//! `ModelGuard`), because tokio cannot abort a `spawn_blocking` closure that
//! has started: the permit must outlive a disconnected client for the bound on
//! real threads, and the model reference must outlive it for unload to drain.
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::error::{AppError, AppResult};

/// Blocking threads tokio may start (its default); the permits bound real use.
pub const BLOCKING_MAX: usize = 512;

/// Seconds a shed client is told to wait before retrying.
const RETRY_AFTER_SECONDS: u64 = 1;
/// At most one `inference_shed` log record per this interval.
const SHED_LOG_INTERVAL: Duration = Duration::from_secs(1);

pub struct InferencePool {
    permits: Arc<Semaphore>,
    limit: usize,
    last_shed_log: Mutex<Option<Instant>>,
}

/// A permit to run one inference. Dropping it unused returns the permit.
pub struct Admission {
    permit: OwnedSemaphorePermit,
    route: &'static str,
    admitted: Instant,
}

impl InferencePool {
    /// # Errors
    /// `InvalidInput` when `limit` is zero (a pool that admits nothing).
    pub fn new(limit: usize) -> AppResult<Self> {
        if limit == 0 || limit > Semaphore::MAX_PERMITS {
            return Err(AppError::InvalidInput);
        }
        Ok(Self {
            permits: Arc::new(Semaphore::new(limit)),
            limit,
            last_shed_log: Mutex::new(None),
        })
    }

    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Inferences currently holding a permit.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.limit - self.permits.available_permits()
    }

    /// Take a permit without waiting.
    ///
    /// # Errors
    /// `TooManyRequests` (429, `rate_limited`, `Retry-After`) when every permit
    /// is busy; the shed is counted and logged (at most once a second).
    pub fn admit(&self, route: &'static str) -> AppResult<Admission> {
        if let Ok(permit) = Arc::clone(&self.permits).try_acquire_owned() {
            return Ok(Admission {
                permit,
                route,
                admitted: Instant::now(),
            });
        }
        crate::observability::inference_shed(route);
        self.log_shed(route);
        Err(AppError::TooManyRequests {
            retry_after_seconds: RETRY_AFTER_SECONDS,
        })
    }

    /// Admit and run `work` on a blocking thread.
    ///
    /// # Errors
    /// `TooManyRequests` when shed, `Internal` when `work` panicked, otherwise
    /// whatever `work` returns.
    pub async fn run<T, F>(&self, route: &'static str, work: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: FnOnce() -> AppResult<T> + Send + 'static,
    {
        self.admit(route)?.run(work).await
    }

    fn log_shed(&self, route: &'static str) {
        let now = Instant::now();
        let mut last = self
            .last_shed_log
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|at| now.duration_since(at) < SHED_LOG_INTERVAL) {
            return;
        }
        *last = Some(now);
        drop(last);
        tracing::warn!(
            event = "inference_shed",
            route,
            queue_depth = self.in_flight(),
            limit = self.limit,
            "inference shed: every permit is busy"
        );
    }

    /// Log the pool settings once at startup.
    pub fn log_config(permits: usize, intra_threads: usize, blocking_max: usize) {
        tracing::info!(
            event = "pool_config",
            permits,
            intra_threads,
            blocking_max,
            "inference pool configured"
        );
    }
}

/// Apply `inference_intra_threads` to libtorch once at startup. 0 keeps
/// libtorch's own default (outputs stay bit-identical to before); a positive
/// value sets the intra-op thread count every inference thread then uses.
/// Without the `torchscript` feature there is no libtorch and nothing to set.
pub fn apply_intra_threads(threads: usize) {
    #[cfg(feature = "torchscript")]
    if threads > 0 {
        // Config validation bounds the value at 1024, so it always fits.
        tch::set_num_threads(i32::try_from(threads).unwrap_or(i32::MAX));
    }
    #[cfg(not(feature = "torchscript"))]
    let _ = threads;
}

impl Admission {
    /// Run `work` on a blocking thread and hand the permit back for a later
    /// step of the same request. The permit stays inside the closure while it
    /// runs, so a client that disconnects mid-step cannot release it early.
    ///
    /// # Errors
    /// `Internal` when `work` panicked (the permit is then released), otherwise
    /// whatever `work` returns.
    pub async fn step<T, F>(self, work: F) -> AppResult<(Self, T)>
    where
        T: Send + 'static,
        F: FnOnce() -> AppResult<T> + Send + 'static,
    {
        tokio::task::spawn_blocking(move || work().map(|value| (self, value)))
            .await
            .map_err(|_| AppError::Internal)?
    }

    /// Run `work` on a blocking thread; the permit is released when it ends.
    ///
    /// # Errors
    /// `Internal` when `work` panicked, otherwise whatever `work` returns.
    pub async fn run<T, F>(self, work: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: FnOnce() -> AppResult<T> + Send + 'static,
    {
        let Self {
            permit,
            route,
            admitted,
        } = self;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let started = Instant::now();
            let result = work();
            tracing::debug!(
                event = "inference_timing",
                route,
                wait_us =
                    u64::try_from(started.duration_since(admitted).as_micros()).unwrap_or(u64::MAX),
                run_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX),
                "inference finished"
            );
            result
        })
        .await
        .map_err(|_| AppError::Internal)?
    }
}
