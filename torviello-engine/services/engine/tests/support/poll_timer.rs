// Copyright (c) 2026 Torviello.
//! Reactor-blocking detector (AC-ENG-28). Every poll of the wrapped future is
//! timed in per-thread CPU time (so preemption by other processes does not
//! count) and the longest is kept. A handler that does CPU-bound work inside
//! `poll` shows up as one long poll; work moved to `spawn_blocking` does not.
#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use cpu_time::ThreadTime;

/// Longest single poll seen since the last [`reset`], in microseconds.
static MAX_POLL_US: AtomicU64 = AtomicU64::new(0);
/// `T_POLL`: no poll of a request future may use more than this much CPU.
pub const T_POLL: Duration = Duration::from_millis(10);

pub fn reset() {
    MAX_POLL_US.store(0, Ordering::SeqCst);
}

#[must_use]
pub fn max_poll() -> Duration {
    Duration::from_micros(MAX_POLL_US.load(Ordering::SeqCst))
}

struct Timed<F>(Pin<Box<F>>);

impl<F: Future> Future for Timed<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let started = ThreadTime::now();
        let result = self.0.as_mut().poll(cx);
        let used = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        MAX_POLL_US.fetch_max(used, Ordering::SeqCst);
        result
    }
}

/// `axum::middleware::from_fn` layer that times every poll of the handler.
pub async fn time_polls(request: Request, next: Next) -> Response {
    Timed(Box::pin(next.run(request))).await
}
