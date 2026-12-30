// Copyright (c) 2026 Torviello.
//! The inference performance settings: their ceilings, env overlay and defaults.
use super::envvars::{default_permits, env_bool, env_parse};
use super::{Config, FileConfig};
use crate::error::AppResult;

/// Hard ceilings for the inference pool settings.
const MAX_INFERENCE_PERMITS: usize = 1_024;
const MAX_QUEUE_WAIT_MS: u64 = 10_000;
const MAX_INTRA_THREADS: usize = 1_024;
const MAX_ONNX_SESSIONS: usize = 16;
const MAX_BATCH_ROWS: usize = 64;
const MAX_BATCH_WAIT_US: u64 = 50_000;
const MAX_BATCH_QUEUE: usize = 4_096;

/// The file layer of the performance keys (`inference_*` in the TOML file).
#[derive(Debug, Default)]
pub(super) struct FilePerf {
    pub(super) permits: Option<usize>,
    pub(super) queue_wait_ms: Option<u64>,
    pub(super) prepare_slots: Option<usize>,
    pub(super) batch_max: Option<usize>,
    pub(super) batch_wait_us: Option<u64>,
    pub(super) batch_queue: Option<usize>,
    pub(super) intra_threads: Option<usize>,
    pub(super) adaptive_threads: Option<bool>,
    pub(super) onnx_sessions: Option<usize>,
}

impl From<&FileConfig> for FilePerf {
    fn from(file: &FileConfig) -> Self {
        Self {
            permits: file.inference_permits,
            queue_wait_ms: file.inference_queue_wait_ms,
            prepare_slots: file.inference_prepare_slots,
            batch_max: file.inference_batch_max,
            batch_wait_us: file.inference_batch_wait_us,
            batch_queue: file.inference_batch_queue,
            intra_threads: file.inference_intra_threads,
            adaptive_threads: file.inference_adaptive_threads,
            onnx_sessions: file.inference_onnx_sessions,
        }
    }
}

/// The resolved performance settings; `Config` exposes them as `inference_*`.
#[derive(Debug, Clone, Copy)]
pub struct PerfConfig {
    pub permits: usize,
    pub queue_wait_ms: u64,
    pub prepare_slots: usize,
    pub batch_max: usize,
    pub batch_wait_us: u64,
    pub batch_queue: usize,
    pub intra_threads: usize,
    pub adaptive_threads: bool,
    pub onnx_sessions: usize,
}

/// ONNX Runtime sessions one model gets, by the backend it ends up on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnnxSessions {
    pub cpu: usize,
    pub coreml: usize,
}

impl PerfConfig {
    /// Every setting inside its ceiling, and the cross-key rules (batching and
    /// adaptive threads each need their companion setting).
    pub(super) fn is_valid(&self) -> bool {
        (1..=MAX_INFERENCE_PERMITS).contains(&self.permits)
            && self.queue_wait_ms <= MAX_QUEUE_WAIT_MS
            && self.prepare_slots <= self.permits.saturating_mul(4)
            && (1..=MAX_BATCH_ROWS).contains(&self.batch_max)
            && self.batch_wait_us <= MAX_BATCH_WAIT_US
            && (1..=MAX_BATCH_QUEUE).contains(&self.batch_queue)
            && (self.batch_max <= 1 || self.prepare_slots > 0)
            && self.intra_threads <= MAX_INTRA_THREADS
            && (!self.adaptive_threads || self.intra_threads > 0)
            && self.onnx_sessions <= MAX_ONNX_SESSIONS
    }
}

impl Config {
    /// `inference_onnx_sessions`; 0 means two on `CoreML` and one on the CPU, where a
    /// second one costs memory and gains nothing at the default thread count. Never
    /// more than the permits, because the rest could never run.
    #[must_use]
    pub fn onnx_sessions(&self) -> OnnxSessions {
        let count = |default| {
            let asked = match self.inference_onnx_sessions {
                0 => default,
                asked => asked,
            };
            asked.min(self.inference_permits).max(1)
        };
        OnnxSessions {
            cpu: count(1),
            coreml: count(2),
        }
    }

    pub(super) fn perf(&self) -> PerfConfig {
        PerfConfig {
            permits: self.inference_permits,
            queue_wait_ms: self.inference_queue_wait_ms,
            prepare_slots: self.inference_prepare_slots,
            batch_max: self.inference_batch_max,
            batch_wait_us: self.inference_batch_wait_us,
            batch_queue: self.inference_batch_queue,
            intra_threads: self.inference_intra_threads,
            adaptive_threads: self.inference_adaptive_threads,
            onnx_sessions: self.inference_onnx_sessions,
        }
    }
}

/// Overlay the environment on the file values, then apply the defaults.
pub(super) fn load(file: &FilePerf) -> AppResult<PerfConfig> {
    let permits = env_parse("TORCH_INFERENCE_PERMITS")?
        .or(file.permits)
        .unwrap_or_else(default_permits);
    let batch_max = env_parse("TORCH_BATCH_MAX")?
        .or(file.batch_max)
        .unwrap_or(1);
    Ok(PerfConfig {
        permits,
        queue_wait_ms: env_parse("TORCH_INFERENCE_QUEUE_WAIT_MS")?
            .or(file.queue_wait_ms)
            .unwrap_or(0),
        prepare_slots: env_parse("TORCH_PREPARE_SLOTS")?
            .or(file.prepare_slots)
            .unwrap_or(0),
        batch_max,
        batch_wait_us: env_parse("TORCH_BATCH_WAIT_US")?
            .or(file.batch_wait_us)
            .unwrap_or(0),
        batch_queue: env_parse("TORCH_BATCH_QUEUE")?
            .or(file.batch_queue)
            .unwrap_or_else(|| batch_max.saturating_mul(permits)),
        intra_threads: env_parse("TORCH_INTRA_THREADS")?
            .or(file.intra_threads)
            .unwrap_or(0),
        adaptive_threads: env_bool("TORCH_ADAPTIVE_THREADS")?
            .or(file.adaptive_threads)
            .unwrap_or(false),
        onnx_sessions: env_parse("TORCH_ONNX_SESSIONS")?
            .or(file.onnx_sessions)
            .unwrap_or(0),
    })
}

#[cfg(test)]
#[path = "perf_tests.rs"]
mod tests;
