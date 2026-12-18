// Copyright (c) 2026 Torviello.
//! Frozen per-request allocation numbers for the metrics and authentication
//! path (ticket 0060, Task 7). Never edit these values.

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

/// The same measurement with the `telemetry` feature on (`--all-features`),
/// where the metrics middleware also clones the request id for the telemetry
/// record (one allocation per request, on the original code and after the
/// change alike). Measured once on the original code (df1faf04 sources,
/// 2026-11-26, three identical rounds); budgets follow the rule above (4 and 9
/// allocations removed), stated before this measurement in the Task 7 log.
pub const BASELINE_HEALTH_LIVE_TELEMETRY: (u64, u64) = (364, 27_868);
pub const BASELINE_MODELS_AUTHENTICATED_TELEMETRY: (u64, u64) = (531, 49_760);
pub const BUDGET_HEALTH_LIVE_TELEMETRY: u64 = 360;
pub const BUDGET_MODELS_AUTHENTICATED_TELEMETRY: u64 = 522;

/// `(budget, baseline)` for the health request in this build.
#[must_use]
pub fn health_live() -> (u64, (u64, u64)) {
    if cfg!(feature = "telemetry") {
        (BUDGET_HEALTH_LIVE_TELEMETRY, BASELINE_HEALTH_LIVE_TELEMETRY)
    } else {
        (BUDGET_HEALTH_LIVE, BASELINE_HEALTH_LIVE)
    }
}

/// `(budget, baseline)` for the authenticated `/models` request in this build.
#[must_use]
pub fn models_authenticated() -> (u64, (u64, u64)) {
    if cfg!(feature = "telemetry") {
        (
            BUDGET_MODELS_AUTHENTICATED_TELEMETRY,
            BASELINE_MODELS_AUTHENTICATED_TELEMETRY,
        )
    } else {
        (BUDGET_MODELS_AUTHENTICATED, BASELINE_MODELS_AUTHENTICATED)
    }
}

/// Iteration 3 (ticket 0079): cloning the shared state, which axum does for every extractor and middleware layer of
/// a request, was a deep copy of `Config`. Budget frozen before the change: a clone allocates nothing.
pub const BUDGET_STATE_CLONE: u64 = 0;
