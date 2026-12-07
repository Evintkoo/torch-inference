// Copyright (c) 2026 Torviello.
//! Bounded blocking stage for work that must not hold an inference permit
//! (ticket 0065, FR-8.1): classify decodes and normalizes here, then takes the
//! permit only for the forward pass.
//!
//! A slot is taken without waiting or after the same bounded wait as the
//! permit (`inference_queue_wait_ms`); the excess is shed with the existing
//! 429. The slot moves into the blocking closure with whatever the closure
//! owns (the `ModelGuard`), so a disconnected client cannot release it early:
//! decode memory is bounded by the slots, not by the clients.
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::error::{AppError, AppResult};

const RETRY_AFTER_SECONDS: u64 = 1;
/// At most one `prepare_shed` log record per this interval.
const SHED_LOG_INTERVAL: Duration = Duration::from_secs(1);

pub struct PrepareStage {
    slots: Arc<Semaphore>,
    limit: usize,
    wait: Duration,
    last_shed_log: Mutex<Option<Instant>>,
}

impl PrepareStage {
    /// # Errors
    /// `InvalidInput` when `slots` is zero (a stage that admits nothing).
    pub fn new(slots: usize, wait: Duration) -> AppResult<Self> {
        if slots == 0 || slots > Semaphore::MAX_PERMITS {
            return Err(AppError::InvalidInput);
        }
        Ok(Self {
            slots: Arc::new(Semaphore::new(slots)),
            limit: slots,
            wait,
            last_shed_log: Mutex::new(None),
        })
    }

    /// The stage the configuration asks for; `None` when `inference_prepare_slots` is 0.
    ///
    /// # Errors
    /// `InvalidInput` for a slot count the semaphore cannot hold.
    pub fn from_config(config: &crate::config::Config) -> AppResult<Option<Self>> {
        if config.inference_prepare_slots == 0 {
            return Ok(None);
        }
        Self::new(
            config.inference_prepare_slots,
            Duration::from_millis(config.inference_queue_wait_ms),
        )
        .map(Some)
    }

    /// Requests currently holding a slot.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.limit - self.slots.available_permits()
    }

    /// Take a slot (waiting at most the configured time) and run `work` on a
    /// blocking thread; the slot is released when `work` ends.
    ///
    /// # Errors
    /// `TooManyRequests` when no slot frees in time, `Internal` when `work`
    /// panicked, otherwise whatever `work` returns.
    pub async fn run<T, F>(&self, route: &'static str, work: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: FnOnce() -> AppResult<T> + Send + 'static,
    {
        let started = Instant::now();
        let slot = self.acquire(route).await;
        crate::observability::prepare_wait(route, started.elapsed());
        let slot = slot?;
        tokio::task::spawn_blocking(move || {
            let _slot = slot;
            work()
        })
        .await
        .map_err(|_| AppError::Internal)?
    }

    async fn acquire(&self, route: &'static str) -> AppResult<OwnedSemaphorePermit> {
        if let Ok(slot) = Arc::clone(&self.slots).try_acquire_owned() {
            return Ok(slot);
        }
        if !self.wait.is_zero()
            && let Ok(Ok(slot)) =
                tokio::time::timeout(self.wait, Arc::clone(&self.slots).acquire_owned()).await
        {
            return Ok(slot);
        }
        crate::observability::inference_shed(route);
        self.log_shed(route);
        Err(AppError::TooManyRequests {
            retry_after_seconds: RETRY_AFTER_SECONDS,
        })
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
        tracing::warn!(
            event = "prepare_shed",
            route,
            slots = self.limit,
            "prepare shed: every decode slot is busy"
        );
    }
}
