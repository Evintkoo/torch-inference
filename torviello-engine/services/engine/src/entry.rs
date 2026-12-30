// Copyright (c) 2026 Torviello.
//! Process entry for ENG-003 and ENG-021: start logging, load and validate the
//! configuration, plan the device, serve until a shutdown signal. `main.rs`
//! only calls [`run`], so every branch here is testable: the logging start is
//! injected, and the configuration and device exits are driven by the real
//! binary in the integration tests.
use std::future::Future;
use std::process::ExitCode;
use std::time::Duration;

use crate::config::{Config, exit_on_stdin_close};
use crate::runtime::{log_refusal, plan_device};

/// Exit status for a configuration the engine refuses to start with, including
/// an accelerator refused under `accelerator_fallback = fail`.
pub const EXIT_CONFIG: u8 = 2;

/// The longest graceful stop when a parent may be gone: with the second that
/// `main` gives the runtime, the process ends within 5 s (FR-4).
const PARENT_STOP_MS: u64 = 3_000;

/// When the process is ended whatever its runtime is doing: the ordinary stop
/// takes at most 4 s, but cannot start while every worker is busy (FR-4).
const FORCED_STOP: Duration = Duration::from_millis(4_500);

/// Run the engine process to completion and return its exit status.
pub async fn run<E: std::fmt::Display>(
    start_logging: impl FnOnce() -> Result<(), E>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> ExitCode {
    if let Err(error) = start_logging() {
        // Logging is not up, so stderr is the only place to say why.
        let _ = std::io::Write::write_all(
            &mut std::io::stderr(),
            format!("logging could not start: {error}\n").as_bytes(),
        );
        return ExitCode::FAILURE;
    }
    let loaded = Config::load()
        .and_then(|config| config.validate().map(|()| config))
        .and_then(|config| exit_on_stdin_close().map(|watched| (config, watched)));
    let (mut config, watched) = match loaded {
        Ok(loaded) => loaded,
        Err(error) => {
            tracing::error!(event = "config_rejected", %error, "configuration rejected");
            return ExitCode::from(EXIT_CONFIG);
        }
    };
    if watched {
        config.shutdown_timeout_ms = config.shutdown_timeout_ms.min(PARENT_STOP_MS);
    }
    let shutdown = first_of(shutdown, watched.then(stdin_closed));
    if let Err(refusal) = plan_device(&config) {
        log_refusal(refusal);
        return ExitCode::from(EXIT_CONFIG);
    }
    match crate::server::run(config, shutdown).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(event = "startup_failed", %error, "engine stopped with an error");
            ExitCode::FAILURE
        }
    }
}

/// Resolves when standard input ends; what arrives on it is ignored. The read
/// blocks a thread of its own, which does not keep the process alive, and which
/// ends the process when the stop it asked for takes too long.
fn stdin_closed() -> impl Future<Output = ()> + Send {
    let (closed, wait) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        // A read error ends the wait as the end of input does.
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        let _ = closed.send(());
        std::thread::sleep(FORCED_STOP);
        // Still running. The log has its own thread: a full pipe must not
        // hold the exit.
        std::thread::spawn(|| {
            tracing::error!(event = "forced_stop", "the stop took too long, ending now");
        });
        std::thread::sleep(Duration::from_millis(100));
        std::process::exit(1);
    });
    async move {
        let _ = wait.await;
        tracing::info!(event = "stdin_closed", "standard input ended, stopping");
    }
}

/// Resolves with `signal`, or with `other` when there is one.
async fn first_of(signal: impl Future<Output = ()>, other: Option<impl Future<Output = ()>>) {
    let other = async {
        match other {
            Some(other) => other.await,
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        () = signal => {},
        () = other => {},
    }
}

/// Resolves on SIGINT or, on Unix, SIGTERM.
pub async fn shutdown_signal() {
    let ctrl_c = forever_on_error(tokio::signal::ctrl_c());

    #[cfg(unix)]
    let terminate = forever_on_error(async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?
            .recv()
            .await;
        Ok::<(), std::io::Error>(())
    });

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

/// Await `signal`. If it could not be registered, never resolve, so the other
/// signal still stops the engine and a failed registration never stops it.
pub async fn forever_on_error<E>(signal: impl Future<Output = Result<(), E>>) {
    if signal.await.is_err() {
        std::future::pending::<()>().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_logging_start_failure_exits_with_failure_before_reading_config() {
        let code = run(|| Err("subscriber already set"), async {}).await;
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    }

    #[tokio::test]
    async fn a_registered_signal_resolves_when_it_fires() {
        let done = tokio::time::timeout(
            Duration::from_secs(1),
            forever_on_error(async { Ok::<(), ()>(()) }),
        )
        .await;
        assert!(done.is_ok());
    }

    #[tokio::test]
    async fn a_signal_that_failed_to_register_never_resolves() {
        let done = tokio::time::timeout(
            Duration::from_millis(50),
            forever_on_error(async { Err::<(), _>("no signal") }),
        )
        .await;
        assert!(
            done.is_err(),
            "a failed registration must not stop the engine"
        );
    }

    const CHILD: &str = "TORVIELLO_TEST_BLOCKED_CHILD";

    /// FR-4 when no worker can run the ordinary stop: this test runs itself as a
    /// process whose only worker is blocked, and closes its input.
    #[test]
    fn a_closed_input_ends_a_process_whose_workers_are_all_blocked() {
        if std::env::var_os(CHILD).is_some() {
            tracing_subscriber::fmt().init();
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(async {
                let closed = stdin_closed();
                tokio::spawn(async move {
                    std::thread::sleep(Duration::from_secs(20));
                    closed.await;
                })
                .await
                .expect("worker");
            });
            return;
        }
        let name = "entry::tests::a_closed_input_ends_a_process_whose_workers_are_all_blocked";
        let mut child = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args(["--exact", name])
            .env(CHILD, "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("child");
        std::thread::sleep(Duration::from_millis(500));
        drop(child.stdin.take());
        let asked = std::time::Instant::now();
        while child.try_wait().expect("wait").is_none() && asked.elapsed().as_secs() < 5 {
            std::thread::sleep(Duration::from_millis(20));
        }
        let status = child.try_wait().expect("wait");
        let _ = child.kill();
        let _ = child.wait();
        let status = status.expect("the process ends within 5 s");
        assert_eq!(status.code(), Some(1), "forced, not an ordinary stop");
        let mut log = String::new();
        std::io::Read::read_to_string(&mut child.stdout.take().expect("log"), &mut log)
            .expect("read");
        assert!(log.contains("forced_stop"), "{log}");
    }
}
