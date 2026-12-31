// Copyright (c) 2026 Torviello.
//! What is known about the engine, shared between whoever watches it and
//! whoever asks.

use std::borrow::Cow;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;

use crate::domain::engine_log::EngineLog;
use crate::domain::outcomes::Outcomes;
use crate::infrastructure::log::now_ms;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Running,
    Restarting,
    #[default]
    Stopped,
}

impl Phase {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Restarting => "restarting",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EngineStatus {
    pub state: Phase,
    pub version: Option<String>,
    pub device: Option<String>,
    pub memory_bytes: Option<u64>,
    pub started_at: Option<u64>,
    /// Why it is stopped, in plain words.
    pub reason: Option<Cow<'static, str>>,
}

/// Where the running engine answers, and the token it takes.
#[derive(Clone)]
pub struct Upstream {
    pub port: u16,
    pub token: String,
    /// Changes, by closing, when the engine is no longer to be called there.
    pub gone: watch::Receiver<()>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) status: EngineStatus,
    pub(super) upstream: Option<Upstream>,
    /// Dropped with the address, which tells the calls under way.
    pub(super) there: Option<watch::Sender<()>>,
}

#[derive(Default)]
pub(super) struct Shared {
    state: Mutex<State>,
    lines: Mutex<EngineLog>,
    outcomes: Mutex<Outcomes>,
}

impl Shared {
    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn lines(&self) -> MutexGuard<'_, EngineLog> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn outcomes(&self) -> MutexGuard<'_, Outcomes> {
        self.outcomes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn set(&self, state: Phase, reason: Option<Cow<'static, str>>) {
        let mut shared = self.state();
        shared.upstream = None;
        shared.there = None;
        shared.status = EngineStatus {
            state,
            reason,
            ..EngineStatus::default()
        };
    }

    /// The engine answered: from now on it can be called at `upstream`.
    pub(super) fn running(
        &self,
        (version, device): (Option<String>, Option<String>),
        memory_bytes: Option<u64>,
        upstream: Upstream,
        there: watch::Sender<()>,
    ) {
        let mut shared = self.state();
        shared.status = EngineStatus {
            state: Phase::Running,
            version,
            device,
            memory_bytes,
            started_at: Some(now_ms()),
            reason: None,
        };
        shared.upstream = Some(upstream);
        shared.there = Some(there);
    }
}
