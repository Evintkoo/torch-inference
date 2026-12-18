// Copyright (c) 2026 Torviello.
//! Capture of the `log`-crate fallback that `tracing` takes when no tracing
//! subscriber exists in the process. A test binary that uses this must never
//! install a tracing subscriber (not even a scoped one on another thread).
use std::sync::Mutex;

use tracing::log::{self, Log, Metadata, Record};

struct Capture(Mutex<Vec<String>>);

static CAPTURE: Capture = Capture(Mutex::new(Vec::new()));

impl Log for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        self.0
            .lock()
            .expect("lines")
            .push(format!("{}", record.args()));
    }

    fn flush(&self) {}
}

/// Route every `tracing` event of the process into [`lines`].
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        log::set_logger(&CAPTURE).expect("one logger per test binary");
        log::set_max_level(log::LevelFilter::Trace);
    });
}

/// Every record so far that contains `needle`.
pub fn lines(needle: &str) -> Vec<String> {
    CAPTURE
        .0
        .lock()
        .expect("lines")
        .iter()
        .filter(|line| line.contains(needle))
        .cloned()
        .collect()
}
