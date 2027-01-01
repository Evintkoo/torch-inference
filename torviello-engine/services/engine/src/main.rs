// Copyright (c) 2026 Torviello.
//! Process entry point for ENG-003 and ENG-021.
use std::process::ExitCode;
use std::time::Duration;

use torviello_engine::entry::{run, shutdown_signal};
use torviello_engine::observability::init_logging;

/// Optional allocator experiment (ticket 0065, L5): off by default, local only.
/// The static is a dependency's type, so this crate needs no keyword exception.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build();
    let runtime = match runtime {
        Ok(runtime) => runtime,
        Err(error) => {
            // Logging is not up, so stderr is the only place to say why.
            let _ = std::io::Write::write_all(
                &mut std::io::stderr(),
                format!("the runtime could not start: {error}\n").as_bytes(),
            );
            return ExitCode::FAILURE;
        }
    };
    let code = runtime.block_on(run(init_logging, shutdown_signal()));
    // Blocking work that outlived the graceful stop (an inference, the hash of
    // a large file) must not hold the process.
    runtime.shutdown_timeout(Duration::from_secs(1));
    code
}
