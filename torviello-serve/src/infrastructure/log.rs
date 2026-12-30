// Copyright (c) 2026 Torviello.
//! One JSON line per event, to standard error and to `serve.log`. Only fixed
//! words and numbers are written: no path, name or text somebody sent.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::domain::origin::Refused;

/// The largest one of the three files grows.
pub const FILE_LIMIT: u64 = 10 * 1024 * 1024;
const OLDER_FILES: [&str; 2] = ["serve.log.1", "serve.log.2"];

pub struct Log {
    debug: bool,
    state: Mutex<State>,
}

struct State {
    file: Option<LogFile>,
    last_refusal: Option<Instant>,
}

struct LogFile {
    folder: PathBuf,
    limit: u64,
    written: u64,
    file: File,
}

/// Milliseconds since 1970.
#[must_use]
pub fn now_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

impl Log {
    /// Appends to `serve.log` in `folder`, starting a new file at `limit` bytes.
    pub fn open(folder: &Path, limit: u64, debug: bool) -> io::Result<Self> {
        let file = append(&folder.join("serve.log"))?;
        let written = file.metadata()?.len();
        let folder = folder.to_path_buf();
        Ok(Self::with(
            Some(LogFile {
                folder,
                limit,
                written,
                file,
            }),
            debug,
        ))
    }

    /// For when the data folder takes no file.
    #[must_use]
    pub fn stderr_only(debug: bool) -> Self {
        Self::with(None, debug)
    }

    fn with(file: Option<LogFile>, debug: bool) -> Self {
        Self {
            debug,
            state: Mutex::new(State {
                file,
                last_refusal: None,
            }),
        }
    }

    pub fn serve_started(&self, port: u16, data_dir_ok: bool) {
        self.write(
            "info",
            "serve_started",
            &json!({
                "version": env!("CARGO_PKG_VERSION"),
                "port": port,
                "engine_version": null,
                "data_dir_ok": data_dir_ok,
            }),
        );
    }

    /// At most one line a second, however many requests are refused.
    pub fn request_refused(&self, reason: Refused) {
        {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state
                .last_refusal
                .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
            {
                return;
            }
            state.last_refusal = Some(Instant::now());
        }
        let reason = match reason {
            Refused::Host => "host",
            Refused::Origin => "origin",
        };
        self.write("warn", "request_refused", &json!({ "reason": reason }));
    }

    /// A step, named as in the code, for debugging.
    pub fn step(&self, step: &'static str) {
        if self.debug {
            self.write("debug", "step", &json!({ "step": step }));
        }
    }

    fn write(&self, level: &str, event: &str, fields: &Value) {
        let mut line = json!({ "at": now_ms(), "level": level, "event": event });
        if let (Some(line), Some(fields)) = (line.as_object_mut(), fields.as_object()) {
            line.extend(fields.clone());
        }
        let line = format!("{line}\n");
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // A log that cannot be written must not stop Serve.
        let _ = io::stderr().write_all(line.as_bytes());
        if let Some(file) = state.file.as_mut() {
            let _ = file.add(line.as_bytes());
        }
    }
}

impl LogFile {
    fn add(&mut self, line: &[u8]) -> io::Result<()> {
        let length = line.len() as u64;
        if self.written > 0 && self.written + length > self.limit {
            self.rotate()?;
        }
        self.file.write_all(line)?;
        self.written += length;
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        let current = self.folder.join("serve.log");
        let [first, second] = OLDER_FILES.map(|name| self.folder.join(name));
        if first.exists() {
            fs::rename(&first, second)?;
        }
        fs::rename(&current, first)?;
        self.file = append(&current)?;
        self.written = 0;
        Ok(())
    }
}

fn append(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
