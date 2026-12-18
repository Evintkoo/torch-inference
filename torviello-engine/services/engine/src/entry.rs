// Copyright (c) 2026 Torviello.
//! Process entry for ENG-003 and ENG-021: start logging, load and validate the
//! configuration, plan the device, serve until a shutdown signal. `main.rs`
//! only calls [`run`], so every branch here is testable: the logging start is
//! injected, and the configuration and device exits are driven by the real
//! binary in the integration tests.
use std::future::Future;
use std::process::ExitCode;

use crate::config::Config;
use crate::runtime::{log_refusal, plan_device};

/// Exit status for a configuration the engine refuses to start with, including
/// an accelerator refused under `accelerator_fallback = fail`.
pub const EXIT_CONFIG: u8 = 2;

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
    let config = match Config::load().and_then(|config| config.validate().map(|()| config)) {
        Ok(config) => config,
        Err(error) => {
            tracing::error!(event = "config_rejected", %error, "configuration rejected");
            return ExitCode::from(EXIT_CONFIG);
        }
    };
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
    use std::time::Duration;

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
}
