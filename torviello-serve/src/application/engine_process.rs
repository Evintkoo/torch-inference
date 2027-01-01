// Copyright (c) 2026 Torviello.
//! Runs the engine as a child and watches it (FR-4, FR-5). The child holds the
//! reading end of a pipe on its standard input and ends when the pipe closes,
//! which the system does however Serve ends.

use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::process::{Child, ChildStdin};
use tokio::sync::{Notify, watch};
use tokio::time::{MissedTickBehavior, interval, sleep};

use super::engine_child::{self, Spawned};
use super::engine_state::Shared;
pub use super::engine_state::{EngineStatus, Phase, Upstream};
use super::{engine_probe, engine_setup};
use crate::domain::engine_log::{DownloadFailure, Level, Line, download_failure, load_failure};
use crate::domain::health::{HealthRule, PROBE_LIMIT};
use crate::domain::history::History;
use crate::domain::outcomes::Outcomes;
use crate::domain::restart::{Restarts, give_up};
use crate::infrastructure::instance::{self, ModelFolder, NoModels};
use crate::infrastructure::log::{Log, now_ms};
use crate::infrastructure::settings::Store;
use crate::infrastructure::{inventory, memory};

pub struct Settings {
    /// The engine's program.
    pub program: PathBuf,
    /// Serve's data folder.
    pub data: PathBuf,
    /// The settings the engine starts with.
    pub kept: Arc<Store>,
    pub debug: bool,
    /// How long a start may take before it counts as failed.
    pub start_limit: Duration,
    pub health: HealthRule,
    /// The registry file the engine reads.
    pub registry: String,
    pub log: Arc<Log>,
    pub history: Arc<History>,
}

#[derive(Clone, Copy)]
enum Order {
    Restart,
    Stop,
}

pub struct EngineProcess {
    client: reqwest::Client,
    shared: Arc<Shared>,
    kept: Arc<Store>,
    /// Holds one wake-up at most, so that waiting restarts are one.
    restart: Arc<Notify>,
    stop: watch::Sender<bool>,
}

impl EngineProcess {
    /// Writes the engine's files and starts it. Must be called inside the
    /// runtime; a program that cannot be run is told by [`Self::status`].
    pub fn start(settings: Settings) -> io::Result<Self> {
        let folder = engine_setup::write_files(&settings.data, &settings.registry)?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(io::Error::other)?;
        let shared = Arc::new(Shared::default());
        let asking = client.clone();
        let present = settings.program.is_file();
        if present {
            shared.set(Phase::Starting, None);
        } else {
            settings.log.engine_start_failed("not_found");
            shared.set(
                Phase::Stopped,
                Some("The engine program is missing.".into()),
            );
        }
        let kept = Arc::clone(&settings.kept);
        let restart = Arc::new(Notify::new());
        let (stop, stopping) = watch::channel(false);
        let supervisor = Supervisor {
            settings,
            folder,
            client,
            shared: Arc::clone(&shared),
            restart: Arc::clone(&restart),
            stop: stopping,
            models: None,
        };
        tokio::spawn(supervisor.run(present));
        Ok(Self {
            client: asking,
            shared,
            kept,
            restart,
            stop,
        })
    }

    #[must_use]
    pub fn status(&self) -> EngineStatus {
        self.shared.state().status.clone()
    }

    /// The largest request body the running engine is told to take.
    #[must_use]
    pub fn max_body_bytes(&self) -> usize {
        engine_setup::max_body_bytes(&self.kept.active())
    }

    #[must_use]
    pub fn upstream(&self) -> Option<Upstream> {
        self.shared.state().upstream.clone()
    }

    #[must_use]
    pub fn lines(&self, after: u64, level: Level, model: Option<&str>) -> (Vec<Line>, u64) {
        self.shared.lines().query(after, level, model)
    }

    /// What became of downloads and loads; not to be held across a wait.
    pub fn outcomes(&self) -> MutexGuard<'_, Outcomes> {
        self.shared.outcomes()
    }

    /// What the running engine answers to `GET path`; `None` when it cannot be
    /// asked.
    pub async fn ask(&self, path: &str) -> Option<Value> {
        let upstream = self.upstream()?;
        engine_probe::read(&self.client, &upstream, path).await
    }

    /// Starts the engine anew, whether it runs or not.
    pub fn restart(&self) {
        self.restart.notify_one();
    }

    /// Ends the engine and waits until it has gone.
    pub async fn stop(&self) {
        let _ = self.stop.send(true);
        // The supervisor holds the only receiver, until it has ended the engine.
        self.stop.closed().await;
    }
}

struct Supervisor {
    settings: Settings,
    folder: PathBuf,
    client: reqwest::Client,
    shared: Arc<Shared>,
    restart: Arc<Notify>,
    stop: watch::Receiver<bool>,
    /// The model folder, held against another Serve.
    models: Option<ModelFolder>,
}

/// How one run of the engine ended.
enum End {
    Exited {
        code: Option<i32>,
        uptime_ms: u64,
        /// It had answered.
        ready: bool,
        /// Serve ended it, because it no longer answered.
        hung: bool,
    },
    CannotRun,
    /// Not the engine Serve needs: the log's word and the person's reason.
    Refused(&'static str, Cow<'static, str>),
    Asked(Order),
}

/// Why a running engine is no longer watched.
enum Watched {
    Exited(io::Result<ExitStatus>),
    Hung,
    Asked(Order),
}

/// Keeps one line of the engine, and notes what it says of a failed load or
/// download.
fn heard(shared: &Shared, log: &Log, line: &str) {
    shared.lines().push(now_ms(), line);
    if let Some(failure) = load_failure(line) {
        log.engine_load_failed(&failure);
        if failure.source == "model_load_failed"
            && let (Some(model), Some(code)) = (&failure.model, &failure.error_code)
        {
            shared.outcomes().load_failed(model, code);
        }
    }
    if let Some(failure) = download_failure(line) {
        log.download_failed(&failure);
        shared.outcomes().download_over(&failure.model);
    }
}

/// Resolves when Serve asks for the end, or is gone.
async fn stopped(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|stop| *stop).await;
}

impl Supervisor {
    /// The next thing asked for; the end comes first.
    async fn order(&mut self) -> Order {
        tokio::select! {
            biased;
            () = stopped(&mut self.stop) => Order::Stop,
            () = self.restart.notified() => Order::Restart,
        }
    }

    /// Says which downloads went with the engine that just ended.
    fn lost_downloads(&self) {
        let installed = |folder: &Path, id: &str| inventory::installed(folder, id, None);
        let lost = self.shared.outcomes().engine_gone(installed);
        for model in lost {
            let reason = "engine_exited".to_owned();
            let failure = DownloadFailure { model, reason };
            self.settings.log.download_failed(&failure);
        }
    }

    async fn run(mut self, mut go: bool) {
        let mut restarts = Restarts::default();
        // Whether the end before this one was for silence.
        let mut before_hung = false;
        let mut phase = Phase::Starting;
        loop {
            if !go {
                match self.order().await {
                    Order::Restart => {
                        restarts.reset();
                        (go, phase) = (true, Phase::Starting);
                    }
                    Order::Stop => break,
                }
            }
            if *self.stop.borrow() {
                break;
            }
            let end = self.once(phase).await;
            // Serve closing its own engine loses nothing that would be shown.
            if !matches!(end, End::Asked(Order::Stop)) {
                self.lost_downloads();
            }
            match end {
                End::Exited {
                    code,
                    uptime_ms,
                    ready,
                    hung,
                } => {
                    let now = Instant::now();
                    let exits = if restarts.recent(now) { 2 } else { 1 };
                    let again = restarts.allow(now, ready);
                    self.settings.log.engine_exited(code, uptime_ms, again);
                    let first_hung = std::mem::replace(&mut before_hung, hung);
                    if again {
                        phase = Phase::Restarting;
                        self.shared.set(phase, None);
                    } else {
                        go = false;
                        let (word, reason) = give_up(first_hung, hung, ready);
                        self.settings.log.engine_gave_up(exits, word);
                        self.shared.set(Phase::Stopped, Some(reason.into()));
                    }
                }
                End::CannotRun => {
                    go = false;
                    self.settings.log.engine_start_failed("cannot_run");
                    self.shared.set(
                        Phase::Stopped,
                        Some("The engine could not be started.".into()),
                    );
                }
                End::Refused(word, reason) => {
                    go = false;
                    self.settings.log.engine_start_failed(word);
                    self.shared.set(Phase::Stopped, Some(reason));
                }
                End::Asked(Order::Restart) => {
                    restarts.reset();
                    phase = Phase::Restarting;
                }
                End::Asked(Order::Stop) => break,
            }
        }
        self.shared
            .set(Phase::Stopped, Some("Serve is closing.".into()));
    }

    /// Before an engine is started: its model folder can be reached, and no
    /// other Serve uses it.
    fn hold_models(&mut self) -> Option<End> {
        let folder = PathBuf::from(self.settings.kept.saved().model_dir);
        let held = self.models.as_ref();
        if held.is_some_and(|held| held.path == folder && folder.is_dir()) {
            return None;
        }
        self.models = None;
        let shown = folder.display();
        let (word, what) = match instance::hold_models(&folder) {
            Ok(held) => {
                self.models = Some(held);
                return None;
            }
            Err(NoModels::Unwritable) => (
                "model_folder_unreachable",
                format!(
                    "The model folder {shown} cannot be written to. Give yourself the right to \
                     write there"
                ),
            ),
            Err(NoModels::Unreachable) => (
                "model_folder_unreachable",
                format!("The model folder {shown} cannot be reached. Connect its drive"),
            ),
            Err(NoModels::Taken) => (
                "model_folder_taken",
                format!("Another Torviello Serve uses the model folder {shown}. Stop it"),
            ),
        };
        let reason = format!(
            "{what}, or choose another \"Model folder\" in Settings, then restart the engine."
        );
        Some(End::Refused(word, reason.into()))
    }

    /// Starts the engine and stays with it until it ends or is to be ended.
    async fn once(&mut self, phase: Phase) -> End {
        self.shared.set(phase, None);
        if let Some(refused) = self.hold_models() {
            return refused;
        }
        let begun = Instant::now();
        let millis = |from: Instant| u64::try_from(from.elapsed().as_millis()).unwrap_or(u64::MAX);
        let (shared, log) = (Arc::clone(&self.shared), Arc::clone(&self.settings.log));
        let spawned = engine_child::spawn(&self.settings, &self.folder, move |line| {
            heard(&shared, &log, line);
        });
        let Ok(Spawned {
            mut child,
            input,
            mut announced,
            token,
        }) = spawned
        else {
            return End::CannotRun;
        };
        let pid = child.id().unwrap_or_default();
        self.settings.log.engine_started(pid, millis(begun));
        let exited = |status: io::Result<ExitStatus>, ready| End::Exited {
            code: status.ok().and_then(|status| status.code()),
            uptime_ms: millis(begun),
            ready,
            hung: false,
        };
        let mut port = None;
        let (port, token) = loop {
            tokio::select! {
                status = child.wait() => return exited(status, false),
                order = self.order() => return ended(child, input, order).await,
                () = sleep(Duration::from_millis(50)) => {}
            }
            // Nothing is sent anywhere before the engine has named its port.
            port = port.or_else(|| announced.try_recv().ok());
            if let Some(port) = port
                && engine_probe::health(&self.client, port, PROBE_LIMIT)
                    .await
                    .is_some_and(|status| status.is_success())
            {
                break (port, token);
            }
            if begun.elapsed() > self.settings.start_limit {
                let _ = child.kill().await;
                return exited(child.wait().await, false);
            }
        };
        let (there, gone) = watch::channel(());
        let upstream = Upstream { port, token, gone };
        // The end of the child is watched while it is asked what it is, and
        // nobody is told the address of one that is gone.
        let (client, limit) = (self.client.clone(), self.settings.start_limit);
        let asked = async {
            let described = engine_probe::describe_at_start(&client, &upstream, begun, limit).await;
            (described, memory::resident_bytes(pid).await)
        };
        let (described, memory) = tokio::select! {
            biased;
            status = child.wait() => return exited(status, false),
            order = self.order() => return ended(child, input, order).await,
            found = asked => found,
        };
        if let Ok(Some(status)) = child.try_wait() {
            return exited(Ok(status), false);
        }
        // One that could not be asked did not get ready.
        let Some(described) = described else {
            let _ = child.kill().await;
            return exited(child.wait().await, false);
        };
        if let Some((word, reason)) = engine_probe::refusal(described.0.as_deref()) {
            ended(child, input, Order::Stop).await;
            return End::Refused(word, reason.into());
        }
        // Before anyone can call it: its settings are the ones in use.
        self.settings.kept.in_use();
        self.shared
            .running(described, memory, upstream.clone(), there);
        self.settings.log.engine_ready(pid, millis(begun));
        match self.watch(&mut child, pid, &upstream).await {
            Watched::Exited(status) => {
                self.shared.set(Phase::Restarting, None);
                exited(status, true)
            }
            Watched::Hung => {
                self.shared.set(Phase::Restarting, None);
                let _ = child.kill().await;
                let mut end = exited(child.wait().await, true);
                if let End::Exited { hung, .. } = &mut end {
                    *hung = true;
                }
                end
            }
            Watched::Asked(order) => {
                self.shared.set(Phase::Restarting, None);
                ended(child, input, order).await
            }
        }
    }

    /// Stays with a running engine. Its end comes first, also while it is being
    /// asked something: nothing more may go to a port it no longer holds.
    async fn watch(&mut self, child: &mut Child, pid: u32, upstream: &Upstream) -> Watched {
        let rule = self.settings.health;
        let mut ticks = interval(rule.every);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut misses = 0;
        let mut stop = self.stop.clone();
        loop {
            let check = async {
                ticks.tick().await;
                self.sample(pid, upstream).await
            };
            let answered = tokio::select! {
                biased;
                status = child.wait() => return Watched::Exited(status),
                () = stopped(&mut stop) => return Watched::Asked(Order::Stop),
                () = self.restart.notified() => return Watched::Asked(Order::Restart),
                answered = check => answered,
            };
            misses = if answered { 0 } else { misses + 1 };
            if misses >= rule.misses {
                self.settings.log.engine_unresponsive(misses);
                return Watched::Hung;
            }
        }
    }

    async fn sample(&self, pid: u32, upstream: &Upstream) -> bool {
        let limit = self.settings.health.limit;
        // Any answer shows that it is alive, a refusal included.
        let answered = engine_probe::health(&self.client, upstream.port, limit)
            .await
            .is_some();
        let described = if answered {
            engine_probe::describe(&self.client, upstream, limit).await
        } else {
            None
        };
        let (version, device) = described.unwrap_or_default();
        let memory = memory::resident_bytes(pid).await;
        let history = &self.settings.history;
        history.gauge(now_ms(), memory, history.queue());
        let mut state = self.shared.state();
        let status = &mut state.status;
        status.memory_bytes = memory;
        status.version = version.or(status.version.take());
        status.device = device.or(status.device.take());
        answered
    }
}

/// Ends a running engine that was asked to end.
async fn ended(child: Child, input: Option<ChildStdin>, order: Order) -> End {
    engine_child::end(child, input).await;
    End::Asked(order)
}
