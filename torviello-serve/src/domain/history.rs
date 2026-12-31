// Copyright (c) 2026 Torviello.
//! The last hour of answered requests, in memory. Never the content of one.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How far back points go.
const KEPT_MS: u64 = 3_600_000;
const SAMPLE_LIMIT: usize = 100_000;
const REQUEST_LIMIT: usize = 1_000;
/// An hour of one every 2 s, with room. Also the bound when the clock is set
/// back and nothing looks old.
const GAUGE_LIMIT: usize = 2_000;
/// How long a gauge stands for the points after it that have none.
const GAUGE_HOLD_MS: u64 = 5_000;
const POINTS: u64 = 60;
const REASON_CHARS: usize = 200;

/// A reason as it is kept: one line, of bounded length.
#[must_use]
pub fn reason(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(REASON_CHARS)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Classification,
    Detection,
}

/// One answered `classify` or `detect`.
#[derive(Clone, Debug)]
pub struct Sample {
    /// When it was answered, ms since 1970.
    pub at: u64,
    pub model: Option<String>,
    pub route: Task,
    pub millis: f64,
    pub status: u16,
    pub request_id: Option<String>,
    /// The plain reason of a refusal, from [`reason`].
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub seq: u64,
    pub sample: Sample,
}

#[derive(Debug, Default)]
pub struct Point {
    /// The end of the span the point covers.
    pub at: u64,
    pub rps: f64,
    pub p50_ms: Option<f64>,
    pub p99_ms: Option<f64>,
    pub errors: u64,
    pub memory_bytes: Option<u64>,
    pub queue: Option<u64>,
}

#[derive(Debug)]
pub struct ModelTotals {
    pub id: String,
    pub requests: u64,
    pub errors: u64,
    pub p50_ms: Option<f64>,
    pub p99_ms: Option<f64>,
}

struct Gauge {
    at: u64,
    memory: Option<u64>,
    queue: u64,
}

#[derive(Default)]
struct Kept {
    samples: VecDeque<Sample>,
    requests: VecDeque<Request>,
    gauges: VecDeque<Gauge>,
    seq: u64,
}

#[derive(Default)]
pub struct History {
    kept: Mutex<Kept>,
    open: Arc<AtomicU64>,
}

/// Counts a request as running until it is dropped.
pub struct Running(Arc<AtomicU64>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl History {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[must_use]
    pub fn begin(&self) -> Running {
        self.open.fetch_add(1, Ordering::Relaxed);
        Running(Arc::clone(&self.open))
    }

    /// How many requests are running now.
    #[must_use]
    pub fn queue(&self) -> u64 {
        self.open.load(Ordering::Relaxed)
    }

    pub fn record(&self, sample: Sample) {
        let mut kept = self.kept();
        let oldest = sample.at.saturating_sub(KEPT_MS);
        while kept.samples.len() >= SAMPLE_LIMIT
            || kept.samples.front().is_some_and(|first| first.at < oldest)
        {
            kept.samples.pop_front();
        }
        kept.seq += 1;
        let seq = kept.seq;
        if kept.requests.len() >= REQUEST_LIMIT {
            kept.requests.pop_front();
        }
        kept.requests.push_back(Request {
            seq,
            sample: sample.clone(),
        });
        kept.samples.push_back(sample);
    }

    /// What the engine uses and how many requests run, as seen at `at`.
    pub fn gauge(&self, at: u64, memory: Option<u64>, queue: u64) {
        let mut kept = self.kept();
        let oldest = at.saturating_sub(KEPT_MS);
        while kept.gauges.len() >= GAUGE_LIMIT
            || kept.gauges.front().is_some_and(|first| first.at < oldest)
        {
            kept.gauges.pop_front();
        }
        kept.gauges.push_back(Gauge { at, memory, queue });
    }

    /// Sixty points over the `minutes` (1 to 60) that end at `now`.
    #[must_use]
    pub fn series(&self, now: u64, minutes: u64, model: Option<&str>) -> Vec<Point> {
        let minutes = minutes.clamp(1, KEPT_MS / 60_000);
        let width = minutes * 60_000 / POINTS;
        let start = now.saturating_sub(width * POINTS);
        let index = |at: u64| {
            (at > start && at <= now)
                .then(|| usize::try_from((at - start - 1) / width).unwrap_or(0))
        };
        let mut points: Vec<Point> = (1..=POINTS)
            .map(|n| Point {
                at: start + n * width,
                ..Point::default()
            })
            .collect();
        let mut times = vec![Vec::new(); points.len()];
        // Sorted after the lock is let go: recording a request waits for it.
        let kept = self.kept();
        for sample in &kept.samples {
            if model.is_some_and(|model| sample.model.as_deref() != Some(model)) {
                continue;
            }
            if let Some(i) = index(sample.at) {
                times[i].push(sample.millis);
                points[i].errors += u64::from(sample.status >= 400);
            }
        }
        for gauge in &kept.gauges {
            if let Some(i) = index(gauge.at) {
                points[i].memory_bytes = gauge.memory.or(points[i].memory_bytes);
                points[i].queue = points[i].queue.max(Some(gauge.queue));
            }
        }
        for point in points.iter_mut().filter(|point| point.queue.is_none()) {
            let held = kept
                .gauges
                .iter()
                .rev()
                .find(|gauge| gauge.at <= point.at && point.at - gauge.at < GAUGE_HOLD_MS);
            if let Some(gauge) = held {
                (point.memory_bytes, point.queue) = (gauge.memory, Some(gauge.queue));
            }
        }
        drop(kept);
        for (point, mut times) in points.iter_mut().zip(times) {
            times.sort_by(f64::total_cmp);
            #[allow(clippy::cast_precision_loss)]
            {
                point.rps = times.len() as f64 * 1000.0 / width as f64;
            }
            point.p50_ms = percentile(&times, 50);
            point.p99_ms = percentile(&times, 99);
        }
        points
    }

    /// Each model's part of the last `minutes`, by name.
    #[must_use]
    pub fn models(&self, now: u64, minutes: u64) -> Vec<ModelTotals> {
        let start = now.saturating_sub(minutes.clamp(1, KEPT_MS / 60_000) * 60_000);
        let mut found: BTreeMap<String, (Vec<f64>, u64)> = BTreeMap::new();
        let kept = self.kept();
        for sample in kept.samples.iter().filter(|s| s.at > start && s.at <= now) {
            if let Some(model) = &sample.model {
                if !found.contains_key(model) {
                    found.insert(model.clone(), Default::default());
                }
                let Some((times, errors)) = found.get_mut(model) else {
                    continue;
                };
                times.push(sample.millis);
                *errors += u64::from(sample.status >= 400);
            }
        }
        drop(kept);
        found
            .into_iter()
            .map(|(id, (mut times, errors))| {
                times.sort_by(f64::total_cmp);
                ModelTotals {
                    id,
                    requests: times.len() as u64,
                    errors,
                    p50_ms: percentile(&times, 50),
                    p99_ms: percentile(&times, 99),
                }
            })
            .collect()
    }

    /// Requests after `after`, oldest first, or the newest ones; and the number
    /// to ask with next.
    #[must_use]
    pub fn requests(&self, after: Option<u64>, limit: usize) -> (Vec<Request>, u64) {
        let limit = limit.min(REQUEST_LIMIT);
        let kept = self.kept();
        // A number never given is from before Serve started again.
        let after = after.filter(|after| *after <= kept.seq);
        let skip = match after {
            Some(after) => kept
                .requests
                .partition_point(|request| request.seq <= after),
            None => kept.requests.len().saturating_sub(limit),
        };
        let found: Vec<Request> = kept
            .requests
            .iter()
            .skip(skip)
            .take(limit)
            .cloned()
            .collect();
        let next = found
            .last()
            .map_or(after.unwrap_or(kept.seq), |last| last.seq);
        (found, next)
    }
}

/// The smallest value that `percent` of the sorted ones do not exceed.
fn percentile(sorted: &[f64], percent: usize) -> Option<f64> {
    let rank = (sorted.len() * percent).div_ceil(100);
    sorted.get(rank.checked_sub(1)?).copied()
}
