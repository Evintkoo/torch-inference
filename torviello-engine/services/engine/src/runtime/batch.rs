// Copyright (c) 2026 Torviello.
//! Opt-in micro-batching for classify (ticket 0065, L6, FR-6.1, FR-6.2).
//!
//! Prepared tensors of requests for the same model queue here; one flusher
//! task takes an inference permit, gathers up to `max` rows (waiting at most
//! `wait` for company, and not at all when nothing else is queued or running),
//! runs ONE forward on a blocking thread and answers every request with its
//! own rows, ranked with its own `top_k`.
//!
//! The permit, the model references and the reply channels all move into the
//! blocking closure (the 0060 rule), so a panicking forward drops every reply
//! sender (each request answers 500) and releases the permit and the
//! references, and a client that disconnected only loses its own row.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{Notify, oneshot};

use super::pool::InferencePool;
use super::{ModelGuard, TensorInput, TensorOutput};
use crate::api::classify::{Classification, Prepared, rank_rows};
use crate::error::{AppError, AppResult};

const ROUTE: &str = "classify";
const RETRY_AFTER_SECONDS: u64 = 1;
/// At most one `batch_shed` log record per this interval.
const SHED_LOG_INTERVAL: Duration = Duration::from_secs(1);
const MAX_ROWS: usize = 64;

/// The forward pass of a batch; the model's own by default.
pub type Forward = fn(&ModelGuard, TensorInput<'_>) -> AppResult<TensorOutput>;

fn model_forward(guard: &ModelGuard, input: TensorInput<'_>) -> AppResult<TensorOutput> {
    guard.infer(input)
}

struct Row {
    guard: ModelGuard,
    prepared: Prepared,
    top_k: u32,
    reply: oneshot::Sender<AppResult<Vec<Classification>>>,
}

#[derive(Default)]
struct Queue {
    rows: VecDeque<Row>,
    /// A flusher task is running; it clears this under the lock when it finds nothing to do.
    flushing: bool,
}

#[derive(Default)]
struct State {
    queue: Mutex<Queue>,
    arrived: Notify,
    largest: AtomicUsize,
    last_shed_log: Mutex<Option<Instant>>,
}

impl State {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Batcher {
    max: usize,
    wait: Duration,
    capacity: usize,
    pool: Option<Arc<InferencePool>>,
    forward: Forward,
    state: Arc<State>,
}

impl Batcher {
    /// # Errors
    /// `InvalidInput` when `max` is not 1 to 64 or `queue` is zero.
    pub fn new(max: usize, wait: Duration, queue: usize) -> AppResult<Self> {
        if !(1..=MAX_ROWS).contains(&max) || queue == 0 {
            return Err(AppError::InvalidInput);
        }
        Ok(Self {
            max,
            wait,
            capacity: queue,
            pool: None,
            forward: model_forward,
            state: Arc::default(),
        })
    }

    /// The batcher the configuration asks for; `None` when `inference_batch_max` is 1.
    ///
    /// # Errors
    /// `InvalidInput` for settings [`Batcher::new`] refuses.
    pub fn from_config(
        config: &crate::config::Config,
        pool: &Arc<InferencePool>,
    ) -> AppResult<Option<Self>> {
        if config.inference_batch_max <= 1 {
            return Ok(None);
        }
        let wait = Duration::from_micros(config.inference_batch_wait_us);
        let batcher = Self::new(
            config.inference_batch_max,
            wait,
            config.inference_batch_queue,
        )?;
        Ok(Some(batcher.with_pool(Arc::clone(pool))))
    }

    /// The pool whose permits the batches run under (required before `submit`).
    #[must_use]
    pub fn with_pool(mut self, pool: Arc<InferencePool>) -> Self {
        self.pool = Some(pool);
        self
    }

    /// Replace the forward pass; for fault injection in tests.
    #[must_use]
    pub fn with_forward(mut self, forward: Forward) -> Self {
        self.forward = forward;
        self
    }

    /// Requests waiting for a batch.
    #[must_use]
    pub fn queued(&self) -> usize {
        self.state.queue().rows.len()
    }

    /// Most rows any forward has carried.
    #[must_use]
    pub fn largest_batch(&self) -> usize {
        self.state.largest.load(Ordering::Relaxed)
    }

    /// Queue `prepared` for a batch and wait for this request's rows.
    ///
    /// # Errors
    /// `TooManyRequests` when the queue is full, `Internal` when the forward
    /// panicked or no pool is attached, otherwise the forward's error.
    pub async fn submit(
        &self,
        guard: ModelGuard,
        prepared: Prepared,
        top_k: u32,
    ) -> AppResult<Vec<Classification>> {
        let pool = Arc::clone(self.pool.as_ref().ok_or(AppError::Internal)?);
        let (reply, answer) = oneshot::channel();
        {
            let mut queue = self.state.queue();
            if queue.rows.len() >= self.capacity {
                let length = queue.rows.len();
                drop(queue);
                return Err(self.shed(length));
            }
            queue.rows.push_back(Row {
                guard,
                prepared,
                top_k,
                reply,
            });
            if !queue.flushing {
                queue.flushing = true;
                tokio::spawn(flush(
                    Arc::clone(&self.state),
                    pool,
                    self.max,
                    self.wait,
                    self.forward,
                ));
            }
        }
        self.state.arrived.notify_one();
        answer.await.unwrap_or(Err(AppError::Internal))
    }

    fn shed(&self, queue_len: usize) -> AppError {
        crate::observability::inference_shed(ROUTE);
        let now = Instant::now();
        let mut last = self
            .state
            .last_shed_log
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if last.is_none_or(|at| now.duration_since(at) >= SHED_LOG_INTERVAL) {
            *last = Some(now);
            tracing::warn!(
                event = "batch_shed",
                queue_len,
                "batch shed: the batch queue is full"
            );
        }
        AppError::TooManyRequests {
            retry_after_seconds: RETRY_AFTER_SECONDS,
        }
    }
}

/// Log the stage settings once at startup.
pub fn log_stage_config(config: &crate::config::Config) {
    tracing::info!(
        event = "stage_config",
        prepare_slots = config.inference_prepare_slots,
        batch_max = config.inference_batch_max,
        batch_wait_us = config.inference_batch_wait_us,
        "inference stages configured"
    );
}

/// Indices of the queued rows the next batch takes: the head, then every later
/// row of the same model that still fits under `max` rows. A request is never
/// split, so one larger than `max` runs alone.
fn select(rows: &VecDeque<Row>, max: usize) -> (Vec<usize>, usize) {
    let (mut picked, mut total) = (Vec::new(), 0);
    for (index, row) in rows.iter().enumerate() {
        let same = picked
            .first()
            .is_none_or(|&head: &usize| Arc::ptr_eq(&rows[head].guard.runtime, &row.guard.runtime));
        if same && (picked.is_empty() || total + row.prepared.rows <= max) {
            picked.push(index);
            total += row.prepared.rows;
        }
    }
    (picked, total)
}

struct Gathered {
    rows: Vec<Row>,
    total: usize,
    waited: Duration,
}

/// Wait for a batch worth running: full, out of company, or out of time.
/// `None` when the queue is empty (the flusher then stops, under the lock).
async fn gather(
    state: &State,
    pool: &InferencePool,
    max: usize,
    wait: Duration,
) -> Option<Gathered> {
    let started = Instant::now();
    let deadline = tokio::time::Instant::from_std(started + wait);
    loop {
        let mut arrived = std::pin::pin!(state.arrived.notified());
        arrived.as_mut().enable();
        {
            let mut queue = state.queue();
            queue.rows.retain(|row| !row.reply.is_closed());
            if queue.rows.is_empty() {
                queue.flushing = false;
                return None;
            }
            let (picked, total) = select(&queue.rows, max);
            // Adaptive: waiting only pays when another request is queued or another batch runs.
            let company = queue.rows.len() > 1 || pool.in_flight() > 1;
            if total >= max || !company || tokio::time::Instant::now() >= deadline {
                let mut rows: Vec<Row> = picked
                    .iter()
                    .rev()
                    .filter_map(|&index| queue.rows.remove(index))
                    .collect();
                rows.reverse();
                return Some(Gathered {
                    rows,
                    total,
                    waited: started.elapsed(),
                });
            }
        }
        let _ = tokio::time::timeout_at(deadline, arrived).await;
    }
}

/// The flusher: one permit and one forward per batch, until the queue is empty.
async fn flush(
    state: Arc<State>,
    pool: Arc<InferencePool>,
    max: usize,
    wait: Duration,
    forward: Forward,
) {
    loop {
        let Ok(admission) = pool.admit_patient(ROUTE).await else {
            let mut queue = state.queue();
            queue.rows.clear();
            queue.flushing = false;
            return;
        };
        let Some(batch) = gather(&state, &pool, max, wait).await else {
            return;
        };
        state.largest.fetch_max(batch.total, Ordering::Relaxed);
        crate::observability::batch_size(batch.total);
        tracing::debug!(
            event = "batch_formed",
            size = batch.total,
            wait_us = u64::try_from(batch.waited.as_micros()).unwrap_or(u64::MAX),
            reason = if batch.total >= max {
                "full"
            } else {
                "timeout"
            },
            "batch formed"
        );
        tokio::spawn(async move {
            let ran = admission
                .run(move || Ok(run_batch(batch.rows, batch.total, forward)))
                .await;
            // Reply only after the permit and the model references are back.
            for (reply, answer) in ran.unwrap_or_default() {
                let _ = reply.send(answer);
            }
        });
    }
}

type Reply = oneshot::Sender<AppResult<Vec<Classification>>>;

/// One forward over every row, then each request's rows ranked with its own
/// `top_k`. Returns the answers with their reply channels; the model references
/// and tensors are gone by then. Owns the rows, so a panic here drops every
/// reply sender and each request answers 500.
fn run_batch(
    rows: Vec<Row>,
    total: usize,
    forward: Forward,
) -> Vec<(Reply, AppResult<Vec<Classification>>)> {
    let answers = forward_rows(&rows, total, forward);
    let replies = rows.into_iter().map(|row| row.reply);
    match answers {
        Ok(per_request) => replies
            .zip(per_request)
            .map(|(reply, ranked)| (reply, Ok(ranked)))
            .collect(),
        Err(error) => replies.map(|reply| (reply, Err(error.clone()))).collect(),
    }
}

fn forward_rows(
    rows: &[Row],
    total: usize,
    forward: Forward,
) -> AppResult<Vec<Vec<Classification>>> {
    let head = rows.first().ok_or(AppError::Internal)?;
    let mut shape = head.prepared.shape;
    shape[0] = i64::try_from(total).map_err(|_| AppError::PayloadTooLarge)?;
    let joined: Vec<f32>;
    let data: &[f32] = if let [only] = rows {
        &only.prepared.data
    } else {
        joined = rows
            .iter()
            .flat_map(|row| row.prepared.data.iter().copied())
            .collect();
        &joined
    };
    let output = forward(
        &head.guard,
        TensorInput {
            data,
            shape: &shape,
        },
    )?;
    let labels = head.guard.labels();
    let columns = labels.len();
    if columns == 0 || output.data.len() != total * columns {
        return Err(AppError::Internal);
    }
    let mut offset = 0;
    rows.iter()
        .map(|row| {
            let scores = &output.data[offset * columns..(offset + row.prepared.rows) * columns];
            offset += row.prepared.rows;
            rank_rows(labels, scores, row.prepared.rows, row.top_k)
        })
        .collect()
}

#[cfg(test)]
#[path = "batch_tests.rs"]
mod tests;
