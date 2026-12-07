// Copyright (c) 2026 Torviello.
//! Process entry point for ENG-003 and ENG-021.
use std::process::ExitCode;

use torviello_engine::config::Config;
use torviello_engine::observability::init_logging;
use torviello_engine::runtime::{log_refusal, plan_device};

/// Optional allocator experiment (ticket 0065, L5): off by default, local only.
/// The static is a dependency's type, so this crate needs no keyword exception.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Exit status for a configuration the engine refuses to start with, including
/// an accelerator refused under `accelerator_fallback = fail`.
const EXIT_CONFIG: u8 = 2;

#[tokio::main]
async fn main() -> ExitCode {
    if let Err(error) = init_logging() {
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
    match torviello_engine::server::run(config, shutdown_signal()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(event = "startup_failed", %error, "engine stopped with an error");
            ExitCode::FAILURE
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
