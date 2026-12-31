// Copyright (c) 2026 Torviello.
//! One JSON line per event, to standard error and to `serve.log`. Only fixed
//! words and numbers are written: no path, name or text somebody sent.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::domain::engine_log::{DownloadFailure, LoadFailure};
use crate::domain::origin::Refused;

/// The largest one of the three files grows.
pub const FILE_LIMIT: u64 = 10 * 1024 * 1024;
const OLDER_FILES: [&str; 2] = ["serve.log.1", "serve.log.2"];
/// Lines that may wait for standard error before the next ones are left out.
const WAITING: usize = 1024;
/// How long the end waits for standard error to take what is left. It comes
/// after the wait for the engine, and both fit in the five seconds of FR-4.
const FLUSH_LIMIT: Duration = Duration::from_millis(200);

pub struct Log {
    debug: bool,
    state: Mutex<State>,
    /// To the thread that writes standard error: a reader that stopped reading
    /// holds up that thread and nobody else.
    echo: SyncSender<Echo>,
    dropped: AtomicU64,
}

enum Echo {
    Line(String),
    /// Answered once everything before it is written.
    Written(SyncSender<()>),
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
        Self::with_echo(folder, limit, debug, Box::new(io::stderr()))
    }

    /// As [`Self::open`], with `echo` in place of standard error.
    pub fn with_echo(
        folder: &Path,
        limit: u64,
        debug: bool,
        echo: Box<dyn Write + Send>,
    ) -> io::Result<Self> {
        let file = append(&folder.join("serve.log"))?;
        let written = file.metadata()?.len();
        let folder = folder.to_path_buf();
        let file = LogFile {
            folder,
            limit,
            written,
            file,
        };
        Ok(Self::with(Some(file), debug, echo))
    }

    /// Lines standard error did not get.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// For when the data folder takes no file.
    #[must_use]
    pub fn stderr_only(debug: bool) -> Self {
        Self::with(None, debug, Box::new(io::stderr()))
    }

    fn with(file: Option<LogFile>, debug: bool, mut to: Box<dyn Write + Send>) -> Self {
        let (echo, lines) = sync_channel(WAITING);
        std::thread::spawn(move || {
            for next in lines {
                match next {
                    Echo::Line(line) => drop(to.write_all(line.as_bytes())),
                    Echo::Written(done) => drop(done.send(())),
                }
            }
        });
        Self {
            debug,
            echo,
            dropped: AtomicU64::new(0),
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
        self.refused(match reason {
            Refused::Host => "host",
            Refused::Origin => "origin",
        });
    }

    fn refused(&self, reason: &'static str) {
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state
                .last_refusal
                .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
            {
                return;
            }
            state.last_refusal = Some(Instant::now());
        }
        self.write("warn", "request_refused", &json!({ "reason": reason }));
    }

    /// A call for the engine that is not on the list; limited with the others.
    pub fn route_refused(&self) {
        self.refused("route");
    }

    pub fn engine_started(&self, pid: u32, start_ms: u64) {
        let fields = json!({ "pid": pid, "start_ms": start_ms });
        self.write("info", "engine_started", &fields);
    }

    pub fn engine_ready(&self, pid: u32, start_ms: u64) {
        let fields = json!({ "pid": pid, "start_ms": start_ms });
        self.write("info", "engine_ready", &fields);
    }

    /// `code` is `None` when a signal ended it.
    pub fn engine_exited(&self, code: Option<i32>, uptime_ms: u64, restarting: bool) {
        let fields = json!({ "code": code, "uptime_ms": uptime_ms, "restarting": restarting });
        self.write("warn", "engine_exited", &fields);
    }

    /// `reason` is a fixed word.
    pub fn engine_gave_up(&self, exits_in_minute: u32, reason: &'static str) {
        let fields = json!({ "exits_in_minute": exits_in_minute, "reason": reason });
        self.write("error", "engine_gave_up", &fields);
    }

    /// The engine runs and gave no answer to `checks` health checks in a row.
    pub fn engine_unresponsive(&self, checks: u32) {
        self.write("warn", "engine_unresponsive", &json!({ "checks": checks }));
    }

    /// A call Serve had to answer itself; both are fixed words.
    pub fn engine_call_failed(&self, route: &'static str, reason: &'static str) {
        let fields = json!({ "route": route, "reason": reason });
        self.write("warn", "engine_call_failed", &fields);
    }

    /// The program is missing or cannot be run; `reason` is a fixed word.
    pub fn engine_start_failed(&self, reason: &'static str) {
        self.write("error", "engine_start_failed", &json!({ "reason": reason }));
    }

    pub fn model_imported(&self, bytes: u64, ms: u64) {
        let fields = json!({ "bytes": bytes, "ms": ms });
        self.write("info", "model_imported", &fields);
    }

    /// `reason` is a fixed word.
    pub fn import_refused(&self, reason: &'static str) {
        self.write("warn", "model_import_refused", &json!({ "reason": reason }));
    }

    /// The engine's refusal of an import. `code` is the engine's fixed word;
    /// anything that does not look like one is left out.
    pub fn import_failed(&self, step: &'static str, status: u16, code: &str) {
        let word = |c: char| c.is_ascii_lowercase() || c == '.' || c == '_';
        let code = Some(code).filter(|code| code.len() <= 64 && code.chars().all(word));
        let fields = json!({ "step": step, "status": status, "code": code });
        self.write("warn", "model_import_failed", &fields);
    }

    /// The engine's own lines are kept in memory only; why it could not load a
    /// model is kept here too.
    pub fn engine_load_failed(&self, failure: &LoadFailure) {
        let fields = json!({
            "source": failure.source,
            "stage": failure.stage,
            "ort_code": failure.ort_code,
            "error_code": failure.error_code,
        });
        self.write("warn", "engine_load_failed", &fields);
    }

    pub fn download_failed(&self, failure: &DownloadFailure) {
        let fields = json!({ "model": failure.model, "reason": failure.reason });
        self.write("warn", "download_failed", &fields);
    }

    /// A refused model that could not be removed; the next start removes it.
    pub fn import_left_over(&self) {
        self.write("error", "model_import_left_over", &json!({}));
    }

    pub fn settings_saved(&self) {
        self.write("info", "settings_saved", &json!({}));
    }

    /// Settings of the file that are not used: `refused` holds names Serve
    /// itself knows, `unknown` counts the others.
    pub fn settings_partly_used(&self, refused: &[String], unknown: usize) {
        let fields = json!({ "refused": refused, "unknown": unknown });
        self.write("warn", "settings_partly_used", &fields);
    }

    /// The file was set aside and the first values are used.
    pub fn settings_unreadable(&self) {
        self.write("warn", "settings_unreadable", &json!({}));
    }

    /// A step, named as in the code, for debugging.
    pub fn step(&self, step: &'static str) {
        if self.debug {
            self.write("debug", "step", &json!({ "step": step }));
        }
    }

    /// That Serve could not start; `reason` is a fixed word.
    pub fn serve_start_failed(&self, reason: &'static str) {
        self.write("error", "serve_start_failed", &json!({ "reason": reason }));
    }

    fn write(&self, level: &str, event: &str, fields: &Value) {
        let line = line(level, event, fields);
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        // A log that cannot be written must not stop Serve.
        if let Some(file) = state.file.as_mut() {
            let _ = file.add(line.as_bytes());
        }
        if self.echo.try_send(Echo::Line(line)).is_err()
            && self.dropped.fetch_add(1, Ordering::Relaxed) == 0
        {
            // Said once, in the file, which gets every line.
            if let Some(file) = state.file.as_mut() {
                let line = self::line("warn", "stderr_lines_dropped", &json!({}));
                let _ = file.add(line.as_bytes());
            }
        }
    }
}

fn line(level: &str, event: &str, fields: &Value) -> String {
    let mut line = json!({ "at": now_ms(), "level": level, "event": event });
    if let (Some(line), Some(fields)) = (line.as_object_mut(), fields.as_object()) {
        line.extend(fields.clone());
    }
    format!("{line}\n")
}

/// Lines still on their way to standard error get a short time.
impl Drop for Log {
    fn drop(&mut self) {
        let (done, written) = sync_channel(1);
        let until = Instant::now() + FLUSH_LIMIT;
        let mut marker = Echo::Written(done);
        while let Err(TrySendError::Full(back)) = self.echo.try_send(marker) {
            if Instant::now() >= until {
                return;
            }
            marker = back;
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = written.recv_timeout(until.saturating_duration_since(Instant::now()));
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
