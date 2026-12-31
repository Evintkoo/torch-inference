// Copyright (c) 2026 Torviello.
//! The engine as a child process: starting it and ending it.

use std::io;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::engine_process::Settings;
use super::{engine_output, engine_setup};
use crate::domain::engine_log::listening_port;

/// The engine ends itself within 4.5 s of its input closing. The log takes 0.2 s
/// more at most, so Serve ends within 5 s (FR-4).
const STOP_LIMIT: Duration = Duration::from_millis(4_600);

pub(super) struct Spawned {
    pub(super) child: Child,
    /// Held by whoever runs the engine: it ends when this closes.
    pub(super) input: Option<ChildStdin>,
    /// The port the engine names.
    pub(super) announced: oneshot::Receiver<u16>,
    /// The token it takes.
    pub(super) token: String,
}

/// Starts the engine in `folder`; every line it writes is handed to `keep`.
pub(super) fn spawn(
    settings: &Settings,
    folder: &Path,
    keep: impl Fn(&str) + Clone + Send + 'static,
) -> io::Result<Spawned> {
    let secret = engine_setup::new_secret()?;
    let token = engine_setup::token(&secret)?;
    let mut command = Command::new(std::path::absolute(&settings.program)?);
    engine_setup::environment(&mut command, folder, settings, &secret)?;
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
    let (announce, announced) = oneshot::channel();
    if let Some(out) = child.stdout.take() {
        let keep = keep.clone();
        let mut announce = Some(announce);
        // Only here: the engine reports on standard output, its first line of
        // this kind, before it has taken any request.
        tokio::spawn(engine_output::lines(out, move |line| {
            keep(line);
            if let Some(port) = listening_port(line)
                && let Some(announce) = announce.take()
            {
                let _ = announce.send(port);
            }
        }));
    }
    if let Some(err) = child.stderr.take() {
        tokio::spawn(engine_output::lines(err, move |line| keep(line)));
    }
    // Held here: `Child::wait` would close it, and the engine would end.
    let input = child.stdin.take();
    Ok(Spawned {
        child,
        input,
        announced,
        token,
    })
}

/// Ends a running engine by closing its input, and by force if that takes long.
pub(super) async fn end(mut child: Child, input: Option<ChildStdin>) {
    drop(input);
    if timeout(STOP_LIMIT, child.wait()).await.is_err() {
        let _ = child.kill().await;
    }
}
