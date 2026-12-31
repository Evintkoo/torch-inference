// Copyright (c) 2026 Torviello.
//! Runs the engine as a child and watches it (FR-4, FR-5). The child holds the
//! reading end of a pipe on its standard input and ends when the pipe closes,
//! which the system does however Serve ends.

use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{interval, sleep, timeout};

use super::engine_setup;
use crate::domain::engine_log::{EngineLog, Level, Line};
use crate::domain::history::History;
use crate::domain::restart::Restarts;
use crate::infrastructure::log::{Log, now_ms};
use crate::infrastructure::memory;

/// How long a start may take before it counts as failed.
const START_LIMIT: Duration = Duration::from_mins(1);
/// The engine ends itself within 4.5 s of its input closing.
const STOP_LIMIT: Duration = Duration::from_millis(4_800);
const SAMPLE_EVERY: Duration = Duration::from_secs(2);
/// A longer line of the engine is cut while it is read.
const LINE_LIMIT: usize = 64 * 1024;

pub struct Settings {
    /// The engine's program.
    pub program: PathBuf,
    /// Serve's data folder.
    pub data: PathBuf,
    /// The largest request body the engine takes.
    pub max_upload_mb: u64,
    pub debug: bool,
    pub log: Arc<Log>,
    pub history: Arc<History>,
}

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
    pub reason: Option<&'static str>,
}

/// Where the running engine answers, and the token it takes.
#[derive(Clone)]
pub struct Upstream {
    pub port: u16,
    pub token: String,
}

#[derive(Default)]
struct State {
    status: EngineStatus,
    upstream: Option<Upstream>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    lines: Mutex<EngineLog>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lines(&self) -> MutexGuard<'_, EngineLog> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, state: Phase, reason: Option<&'static str>) {
        let mut shared = self.state();
        shared.upstream = None;
        shared.status = EngineStatus {
            state,
            reason,
            ..EngineStatus::default()
        };
    }
}

enum Order {
    Restart,
    Stop(oneshot::Sender<()>),
}

pub struct EngineProcess {
    shared: Arc<Shared>,
    max_body_bytes: usize,
    commands: mpsc::UnboundedSender<Order>,
}

impl EngineProcess {
    /// Writes the engine's files and starts it. Must be called inside the
    /// runtime; a program that cannot be run is told by [`Self::status`].
    pub fn start(settings: Settings) -> io::Result<Self> {
        let folder = engine_setup::write_files(&settings.data)?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(io::Error::other)?;
        let shared = Arc::new(Shared::default());
        let present = settings.program.is_file();
        if present {
            shared.set(Phase::Starting, None);
        } else {
            settings.log.engine_start_failed("not_found");
            shared.set(Phase::Stopped, Some("The engine program is missing."));
        }
        let max_body_bytes = engine_setup::max_body_bytes(&settings);
        let (commands, receiver) = mpsc::unbounded_channel();
        let supervisor = Supervisor {
            settings,
            folder,
            client,
            shared: Arc::clone(&shared),
            commands: receiver,
        };
        tokio::spawn(supervisor.run(present));
        Ok(Self {
            shared,
            max_body_bytes,
            commands,
        })
    }

    #[must_use]
    pub fn status(&self) -> EngineStatus {
        self.shared.state().status.clone()
    }

    /// The largest request body the engine is told to take.
    #[must_use]
    pub fn max_body_bytes(&self) -> usize {
        self.max_body_bytes
    }

    #[must_use]
    pub fn upstream(&self) -> Option<Upstream> {
        self.shared.state().upstream.clone()
    }

    #[must_use]
    pub fn lines(&self, after: u64, level: Level, model: Option<&str>) -> (Vec<Line>, u64) {
        self.shared.lines().query(after, level, model)
    }

    /// Starts the engine anew, whether it runs or not.
    pub fn restart(&self) {
        let _ = self.commands.send(Order::Restart);
    }

    /// Ends the engine and waits until it has gone.
    pub async fn stop(&self) {
        let (done, wait) = oneshot::channel();
        if self.commands.send(Order::Stop(done)).is_ok() {
            let _ = wait.await;
        }
    }
}

struct Supervisor {
    settings: Settings,
    folder: PathBuf,
    client: reqwest::Client,
    shared: Arc<Shared>,
    commands: mpsc::UnboundedReceiver<Order>,
}

/// How one run of the engine ended.
enum End {
    Exited { code: Option<i32>, uptime_ms: u64 },
    CannotRun,
    Asked(Order),
}

impl Supervisor {
    async fn run(mut self, mut go: bool) {
        let mut restarts = Restarts::default();
        let mut phase = Phase::Starting;
        loop {
            if !go {
                match self.commands.recv().await {
                    Some(Order::Restart) => {
                        restarts.reset();
                        (go, phase) = (true, Phase::Starting);
                    }
                    Some(Order::Stop(done)) => {
                        let _ = done.send(());
                        return;
                    }
                    None => return,
                }
            }
            match self.once(phase).await {
                End::Exited { code, uptime_ms } => {
                    let again = restarts.allow(Instant::now());
                    self.settings.log.engine_exited(code, uptime_ms, again);
                    if again {
                        phase = Phase::Restarting;
                        self.shared.set(phase, None);
                    } else {
                        go = false;
                        self.settings.log.engine_gave_up(2);
                        let reason = "The engine stopped twice within a minute.";
                        self.shared.set(Phase::Stopped, Some(reason));
                    }
                }
                End::CannotRun => {
                    go = false;
                    self.settings.log.engine_start_failed("cannot_run");
                    self.shared
                        .set(Phase::Stopped, Some("The engine could not be started."));
                }
                End::Asked(Order::Restart) => {
                    restarts.reset();
                    phase = Phase::Restarting;
                }
                End::Asked(Order::Stop(done)) => {
                    self.shared.set(Phase::Stopped, Some("Serve is closing."));
                    let _ = done.send(());
                    return;
                }
            }
        }
    }

    /// Starts the engine and stays with it until it ends or is to be ended.
    async fn once(&mut self, phase: Phase) -> End {
        self.shared.set(phase, None);
        let begun = Instant::now();
        let millis = |from: Instant| u64::try_from(from.elapsed().as_millis()).unwrap_or(u64::MAX);
        let Ok((mut child, input, upstream)) = self.spawn() else {
            return End::CannotRun;
        };
        let pid = child.id().unwrap_or_default();
        self.settings.log.engine_started(pid, millis(begun));
        let exited = |status: io::Result<std::process::ExitStatus>| End::Exited {
            code: status.ok().and_then(|status| status.code()),
            uptime_ms: millis(begun),
        };
        loop {
            tokio::select! {
                status = child.wait() => return exited(status),
                Some(command) = self.commands.recv() => return end(child, input, command).await,
                () = sleep(Duration::from_millis(50)) => {}
            }
            if self.healthy(upstream.port).await {
                break;
            }
            if begun.elapsed() > START_LIMIT {
                let _ = child.kill().await;
                return exited(child.wait().await);
            }
        }
        let described = self.describe(&upstream).await;
        let memory = memory::resident_bytes(pid).await;
        {
            let mut state = self.shared.state();
            state.status = EngineStatus {
                state: Phase::Running,
                version: described.0,
                device: described.1,
                memory_bytes: memory,
                started_at: Some(now_ms()),
                reason: None,
            };
            state.upstream = Some(upstream.clone());
        }
        self.settings.log.engine_ready(pid, millis(begun));
        let mut ticks = interval(SAMPLE_EVERY);
        loop {
            tokio::select! {
                status = child.wait() => {
                    self.shared.set(Phase::Restarting, None);
                    return exited(status);
                }
                Some(command) = self.commands.recv() => {
                    self.shared.set(Phase::Restarting, None);
                    return end(child, input, command).await;
                }
                _ = ticks.tick() => self.sample(pid, &upstream).await,
            }
        }
    }

    fn spawn(&self) -> io::Result<(Child, Option<ChildStdin>, Upstream)> {
        // Taken and let go at once: the engine takes it next. A port that is
        // lost in between ends the start, and the next one picks another.
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
            .local_addr()?
            .port();
        let secret = engine_setup::new_secret()?;
        let token = engine_setup::token(&secret)?;
        let mut command = Command::new(std::path::absolute(&self.settings.program)?);
        engine_setup::environment(&mut command, &self.folder, &self.settings, port, &secret);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        // A Ctrl-C at the terminal reaches Serve alone, which then ends the engine.
        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        command.creation_flags(0x0000_0200);
        let mut child = command.spawn()?;
        if let Some(out) = child.stdout.take() {
            tokio::spawn(collect(out, Arc::clone(&self.shared)));
        }
        if let Some(err) = child.stderr.take() {
            tokio::spawn(collect(err, Arc::clone(&self.shared)));
        }
        // Held here: `Child::wait` would close it, and the engine would end.
        let input = child.stdin.take();
        Ok((child, input, Upstream { port, token }))
    }

    async fn healthy(&self, port: u16) -> bool {
        let url = format!("http://127.0.0.1:{port}/health/live");
        let asked = self
            .client
            .get(url)
            .timeout(Duration::from_secs(1))
            .send()
            .await;
        asked.is_ok_and(|answer| answer.status().is_success())
    }

    /// The engine's version and the device it computes on.
    async fn describe(&self, upstream: &Upstream) -> (Option<String>, Option<String>) {
        let url = format!("http://127.0.0.1:{}/system", upstream.port);
        let asked = self
            .client
            .get(url)
            .bearer_auth(&upstream.token)
            .timeout(Duration::from_secs(1))
            .send()
            .await;
        let Ok(answer) = asked else {
            return (None, None);
        };
        let Ok(body) = answer.bytes().await else {
            return (None, None);
        };
        let system: Value = serde_json::from_slice(&body).unwrap_or(json!(null));
        let word = |name: &str| system[name].as_str().map(str::to_owned);
        (word("version"), word("device"))
    }

    async fn sample(&self, pid: u32, upstream: &Upstream) {
        let (version, device) = self.describe(upstream).await;
        let memory = memory::resident_bytes(pid).await;
        let history = &self.settings.history;
        history.gauge(now_ms(), memory, history.queue());
        let mut state = self.shared.state();
        let status = &mut state.status;
        status.memory_bytes = memory;
        status.version = version.or(status.version.take());
        status.device = device.or(status.device.take());
    }
}

/// Ends a running engine by closing its input, and by force if that takes long.
async fn end(mut child: Child, input: Option<ChildStdin>, command: Order) -> End {
    drop(input);
    if timeout(STOP_LIMIT, child.wait()).await.is_err() {
        let _ = child.kill().await;
    }
    End::Asked(command)
}

/// Keeps the engine's lines until it closes the stream.
async fn collect(from: impl AsyncRead + Unpin, shared: Arc<Shared>) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        let Ok(chunk) = from.fill_buf().await else {
            return;
        };
        let (ended, used) = match chunk.iter().position(|byte| *byte == b'\n') {
            Some(at) => (true, at + 1),
            None => (chunk.is_empty(), chunk.len()),
        };
        let text = &chunk[..used - usize::from(ended && used > 0 && chunk[used - 1] == b'\n')];
        let room = LINE_LIMIT.saturating_sub(line.len()).min(text.len());
        line.extend_from_slice(&text[..room]);
        let closed = chunk.is_empty();
        from.consume(used);
        if ended {
            if !line.is_empty() {
                let text = String::from_utf8_lossy(&line);
                shared.lines().push(now_ms(), text.trim_end_matches('\r'));
                line.clear();
            }
            if closed {
                return;
            }
        }
    }
}
