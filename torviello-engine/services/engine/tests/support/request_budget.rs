// Copyright (c) 2026 Torviello.
//! Frozen per-request allocation numbers for the metrics and authentication
//! path (ticket 0060, Task 7). Never edit these values.
#![allow(dead_code)]

/// Measured once on the original code (HEAD 1c624e21, 2026-11-26), per call on
/// the request thread after one warm-up, identical in three rounds:
/// `(allocations, bytes)`.
pub const BASELINE_REQUEST_FINISHED: (u64, u64) = (1, 3);
pub const BASELINE_AUTHENTICATE: (u64, u64) = (15, 461);
pub const BASELINE_HEALTH_LIVE: (u64, u64) = (363, 27_048);
pub const BASELINE_MODELS_AUTHENTICATED: (u64, u64) = (530, 48_796);

/// Budgets frozen with the baseline, before the change: recording a request
/// allocates nothing; a local token check no longer reads the environment,
/// copies the secret, or builds the validation rules (5 allocations); the
/// middleware no longer copies the method, the matched path twice, or the
/// status label (4 allocations).
pub const BUDGET_REQUEST_FINISHED: u64 = 0;
pub const BUDGET_AUTHENTICATE: u64 = 10;
pub const BUDGET_HEALTH_LIVE: u64 = 359;
pub const BUDGET_MODELS_AUTHENTICATED: u64 = 521;
