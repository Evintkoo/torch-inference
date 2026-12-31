// Copyright (c) 2026 Torviello.
//! When a running engine counts as hung.

use std::time::Duration;

/// How long one question may take while the engine starts.
pub const PROBE_LIMIT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug)]
pub struct HealthRule {
    /// The time between two checks of a running engine.
    pub every: Duration,
    /// How long one check may take.
    pub limit: Duration,
    /// So many checks in a row without any answer, and the engine hangs.
    pub misses: u32,
}

/// About half a minute of silence: a busy computer is not taken for a hang.
impl Default for HealthRule {
    fn default() -> Self {
        Self {
            every: Duration::from_secs(2),
            limit: Duration::from_secs(5),
            misses: 6,
        }
    }
}
