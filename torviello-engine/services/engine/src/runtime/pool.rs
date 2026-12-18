// Copyright (c) 2026 Torviello.
//! Bounded inference admission for ENG-022 (AC-ENG-28) and PERF-02.01/.05.
//!
//! Every inference route runs its CPU-bound work through one pool: a permit is
//! taken without waiting (an over-limit request is shed) or, when
//! `inference_queue_wait_ms` is set, after a short bounded wait, and the
//! work runs on a blocking thread, never on a reactor thread. The permit moves
//! into the blocking closure together with whatever the closure owns (the
//! `ModelGuard`), because tokio cannot abort a `spawn_blocking` closure that
//! has started: the permit must outlive a disconnected client for the bound on
//! real threads, and the model reference must outlive it for unload to drain.
use std::sync::atomic::{AtomicUsize, Ordering};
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
    /// How long a request may wait for a permit before it is shed; zero sheds at once.
    wait: Duration,
    /// Requests allowed to wait at the same time; the rest shed at once.
    max_waiters: usize,
    waiting: Arc<AtomicUsize>,
    last_shed_log: Mutex<Option<Instant>>,
    /// Core budget shared by the requests in flight; zero keeps one fixed thread count.
    adaptive_budget: usize,
}

/// One place in the wait line; dropping it (also when the request is
/// cancelled) frees the place.
struct WaitSlot(Arc<AtomicUsize>);

impl WaitSlot {
    fn take(waiting: &Arc<AtomicUsize>, max: usize) -> Option<Self> {
        if waiting.fetch_add(1, Ordering::AcqRel) >= max {
            waiting.fetch_sub(1, Ordering::AcqRel);
            return None;
        }
        Some(Self(Arc::clone(waiting)))
    }
}

impl Drop for WaitSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// A permit to run one inference. Dropping it unused returns the permit.
pub struct Admission {
    permit: OwnedSemaphorePermit,
    route: &'static str,
    admitted: Instant,
    /// Intra-op threads this request runs with, when the pool adapts them to the load.
    threads: Option<usize>,
}

/// Threads one request gets when `in_flight` requests share `budget` cores: the
/// even share, at least one. A zero budget means adaptation is off and yields zero.
#[must_use]
pub fn adaptive_threads(budget: usize, in_flight: usize) -> usize {
    if budget == 0 {
        return 0;
    }
    (budget / in_flight.max(1)).max(1)
}

impl InferencePool {
    /// # Errors
    /// `InvalidInput` when `limit` is zero (a pool that admits nothing).
    pub fn new(limit: usize) -> AppResult<Self> {
        Self::with_wait(limit, Duration::ZERO, 0)
    }

    /// A pool whose requests may wait up to `wait` for a permit, with at most
    /// `max_waiters` waiting at once.
    ///
    /// # Errors
    /// `InvalidInput` when `limit` is zero (a pool that admits nothing).
    pub fn with_wait(limit: usize, wait: Duration, max_waiters: usize) -> AppResult<Self> {
        if limit == 0 || limit > Semaphore::MAX_PERMITS {
            return Err(AppError::InvalidInput);
        }
        Ok(Self {
            permits: Arc::new(Semaphore::new(limit)),
            limit,
            wait,
            max_waiters,
            waiting: Arc::new(AtomicUsize::new(0)),
            last_shed_log: Mutex::new(None),
            adaptive_budget: 0,
        })
    }

    /// The pool the configuration describes: permits, bounded wait, adaptive threads.
    ///
    /// # Errors
    /// `InvalidInput` when the permit count is zero.
    pub fn from_config(config: &crate::config::Config) -> AppResult<Self> {
        let budget = if config.inference_adaptive_threads {
            config.inference_intra_threads
        } else {
            0
        };
        Ok(Self::with_wait(
            config.inference_permits,
            Duration::from_millis(config.inference_queue_wait_ms),
            config.max_queue_depth,
        )?
        .with_adaptive_threads(budget))
    }

    /// Share `budget` intra-op threads among the requests in flight: a request
    /// admitted alone gets all of them, one admitted beside others gets its even
    /// share (ticket 0067). Zero leaves the thread count fixed.
    #[must_use]
    pub fn with_adaptive_threads(mut self, budget: usize) -> Self {
        self.adaptive_budget = budget;
        self
    }

    fn share(&self) -> Option<usize> {
        (self.adaptive_budget > 0).then(|| adaptive_threads(self.adaptive_budget, self.in_flight()))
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
        self.try_admit(route).ok_or_else(|| self.shed(route))
    }

    /// Like `admit`, but a request that finds every permit busy may wait up
    /// to the configured time (and only while the wait line has a free place)
    /// before it is shed. With no wait configured it behaves exactly as `admit`.
    ///
    /// # Errors
    /// `TooManyRequests` when the wait line is full or the wait expires.
    pub async fn admit_wait(&self, route: &'static str) -> AppResult<Admission> {
        if let Some(admission) = self.try_admit(route) {
            return Ok(admission);
        }
        if self.wait.is_zero() {
            return Err(self.shed(route));
        }
        let Some(_place) = WaitSlot::take(&self.waiting, self.max_waiters) else {
            return Err(self.shed(route));
        };
        let started = Instant::now();
        let waited = tokio::time::timeout(self.wait, Arc::clone(&self.permits).acquire_owned());
        if let Ok(Ok(permit)) = waited.await {
            return Ok(Admission {
                permit,
                route,
                admitted: Instant::now(),
                threads: self.share(),
            });
        }
        self.log_expired(route, started.elapsed());
        Err(self.shed(route))
    }

    fn try_admit(&self, route: &'static str) -> Option<Admission> {
        let permit = Arc::clone(&self.permits).try_acquire_owned().ok()?;
        Some(Admission {
            permit,
            route,
            admitted: Instant::now(),
            threads: self.share(),
        })
    }

    fn shed(&self, route: &'static str) -> AppError {
        crate::observability::inference_shed(route);
        self.log_shed(route);
        AppError::TooManyRequests {
            retry_after_seconds: RETRY_AFTER_SECONDS,
        }
    }

    fn log_expired(&self, route: &'static str, waited: Duration) {
        if self.may_log() {
            tracing::info!(
                event = "inference_wait_expired",
                route,
                waited_ms = u64::try_from(waited.as_millis()).unwrap_or(u64::MAX),
                "inference wait expired: no permit freed in time"
            );
        }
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

    /// True at most once per `SHED_LOG_INTERVAL`, so a flood logs once a second.
    fn may_log(&self) -> bool {
        let now = Instant::now();
        let mut last = self
            .last_shed_log
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|at| now.duration_since(at) < SHED_LOG_INTERVAL) {
            return false;
        }
        *last = Some(now);
        true
    }

    fn log_shed(&self, route: &'static str) {
        if self.may_log() {
            tracing::warn!(
                event = "inference_shed",
                route,
                queue_depth = self.in_flight(),
                limit = self.limit,
                "inference shed: every permit is busy"
            );
        }
    }

    /// Take a permit, waiting as long as it takes and never shedding. Only for a
    /// caller with its own bound on the work waiting (the batcher's queue).
    ///
    /// # Errors
    /// `Internal` when the pool was closed.
    pub async fn admit_patient(&self, route: &'static str) -> AppResult<Admission> {
        let permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal)?;
        Ok(Admission {
            permit,
            route,
            admitted: Instant::now(),
            threads: self.share(),
        })
    }

    /// Apply the thread setting and log the pool and stage settings once at startup.
    pub fn announce(config: &crate::config::Config) {
        apply_intra_threads(config.inference_intra_threads);
        Self::log_config(
            config.inference_permits,
            config.inference_intra_threads,
            BLOCKING_MAX,
        );
        super::batch::log_stage_config(config);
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

/// Set this blocking thread's intra-op thread count for the request it is about to run.
/// With OpenMP the setting belongs to the calling thread, so concurrent requests do not
/// disturb each other. No libtorch, or no adaptation, means nothing to set.
fn apply_request_threads(threads: Option<usize>) {
    #[cfg(feature = "torchscript")]
    if let Some(count) = threads {
        tch::set_num_threads(i32::try_from(count).unwrap_or(i32::MAX));
    }
    #[cfg(not(feature = "torchscript"))]
    let _ = threads;
}

impl Admission {
    /// Intra-op threads this request was given, when the pool adapts them.
    #[must_use]
    pub fn threads(&self) -> Option<usize> {
        self.threads
    }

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
        let threads = self.threads;
        tokio::task::spawn_blocking(move || {
            apply_request_threads(threads);
            work().map(|value| (self, value))
        })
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
            threads,
        } = self;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            apply_request_threads(threads);
            let started = Instant::now();
            let result = work();
            crate::observability::permit_hold(route, admitted.elapsed());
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

#[cfg(test)]
#[path = "pool_tests.rs"]
mod tests;
